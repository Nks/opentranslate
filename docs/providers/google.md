# Google Cloud Translation Provider

OpenTranslate Desktop supports Google Cloud Translation as a built-in
provider. The adapter lives in the core (`rust/app/src/providers/
google`); neither app talks to Google directly.

---

## Authentication modes

Pick one of two authentication modes in **Settings > Providers > Google
Cloud Translation > Authentication**:

| Mode | Identity | API used today | Document translation |
|---|---|---|---|
| **Service account JSON** | Service account key (`client_email`, `private_key`, `project_id`) | Basic (v2), through an OAuth bearer token | No |
| **API key** | A v2-scoped API key string | Basic (v2), through the `?key=` query parameter | No |

Mode-specific fields show or hide from the field dependencies the core
reports (`rust/app/src/providers/google/descriptor.rs`):
`credentialsJsonPath` and the `edition` selector only appear in
service-account mode, and `location` only under Advanced.

---

## Editions: what the native core does today

The settings carry an `edition` (`basic` or `advanced`) and an optional
`location`, and the Settings screens expose both. The adapter as built
today sends **all requests to the Cloud Translation v2 endpoints**: the
production base URL is the v2 host
(`PRODUCTION_BASE_URL`, `rust/app/src/providers/google/mod.rs`), and no
request path uses `edition` or `location`. Advanced (v3) text flow and
the v3 document flow are not implemented; the v3 gap is recorded in the
"Deferred from the old backlog" section of `docs/rust-next/STATE.md`.
Choosing Advanced today changes stored settings, not request routing.

| Edition | API implemented | Text | Detect | Languages | Documents |
|---|---|---|---|---|---|
| **Basic** | v2 | Yes | Yes | Yes | No |
| **Advanced** | (not routed; requests still go to v2) | Yes via v2 | Yes via v2 | Yes via v2 | No |

---

## Configuration

Settings are managed in **Settings > Providers > Google Cloud
Translation**. Fields and defaults come from the core's descriptor and
`rust/app/src/types/settings.rs`.

| Field | Type | Required | Notes |
|---|---|---|---|
| `authMode` | `service-account` or `api-key` | Yes | Default: `service-account` |
| `projectId` | string | Yes | Stored in settings; validated as part of the picked JSON file. The native token and request paths do not read it today |
| `credentialsJsonPath` | file path | Service account only | Picked via the native file dialog; only the path is stored |
| API key | secret string | API-key mode only | Entered in the Settings **key field**, never in the settings file (see below) |
| `edition` | `basic` or `advanced` | Service account only | Default: `basic` |
| `location` | string | Advanced only | GCP region, e.g. `us-central1`; not used by v2 calls |
| `requestTimeoutMs` | number | Yes | HTTP timeout in ms; default 15000 (`rust/app/src/settings/defaults.rs`) |

### Where secrets live

The API key is not a settings field. The apps save it through the
core's `secrets_set` service (`rust/app/src/secrets/service.rs`): the
core writes it to the OS keystore through the `keyring` crate (macOS
Keychain; freedesktop Secret Service on Linux), as one generic entry
per provider under the service name `opentranslate-desktop`
(`rust/app/src/secrets/keyring_store.rs`). A settings patch that
carries an `apiKey` is rejected with "apiKey must be saved through the
key field, not settings" (`rust/app/src/settings/slices.rs`); the
settings file never stores a key, and no API returns a stored key to a
UI (`docs/security.md`). If the system keystore is unavailable the key
is held in memory only until the app quits, and Settings says so.

### Service account JSON

1. Go to [Google Cloud Console > IAM > Service Accounts](https://console.cloud.google.com/iam-admin/serviceaccounts)
2. Create a service account (or pick an existing one).
3. Grant the **Cloud Translation API User** role.
4. Create a JSON key and download it to your machine.
5. In **Settings > Providers > Google Cloud Translation**, choose
   **Authentication: Service account JSON**, then click **Browse…** next
   to **Service account credentials**. The app runs its native open
   dialog and hands the chosen path to the core's picker validation
   (`rust/app/src/settings/pick_file.rs`): the file must be at most
   1,000,000 bytes, parse as a JSON object, and carry non-empty
   `client_email`, `private_key` and `project_id`. Problems come back as
   in-band validation verdicts (`too-large`, `permission-denied`,
   `not-a-file`, `unreadable`, "File is not valid JSON.", "JSON root
   must be an object.", and "Missing required key: ..." or "Missing
   required keys: ..." listing the absent or empty ones) that the app
   shows in place.

Only the **file path** is persisted in settings; the JSON contents stay
on disk and the core reads the file each time it mints an access token
(`rust/app/src/providers/google/auth/service_account.rs`). A missing or
unusable file at token time surfaces as the typed authentication-failure
notice, never as a raw error. The deferred intent **B-052** (section
"Deferred from the old backlog" of `docs/rust-next/STATE.md`) is to keep
the parsed service-account contents in the OS keystore instead of
reading the file on every token.

### API key

1. Go to [Google Cloud Console > APIs & Services > Credentials](https://console.cloud.google.com/apis/credentials)
   and create an API key. Restrict it to the **Cloud Translation API**.
2. In **Settings > Providers > Google Cloud Translation**, choose
   **Authentication: API key (Basic / v2 only)** and paste the key into
   the **Google Cloud API key** field under Credentials. It goes into
   the OS keystore as described above and never travels back to the UI.

API-key mode appends `?key=<APIKEY>` (percent-encoded) to every Cloud
Translation v2 request and sends no Authorization header
(`rust/app/src/providers/google/client.rs`). The key is read from the
keystore once per adapter; when no key is stored the request goes
without the parameter and Google's rejection reaches the user as the
normalized authentication-failure notice. Editions and location
selectors are hidden because v3 does not accept API-key auth and no v3
routing exists yet.

A second deferred intent, **B-053** (same "Deferred from the old
backlog" section of `docs/rust-next/STATE.md`), is a Google OAuth
installed-app flow as a third authentication option.

### Enable the API

The Cloud Translation API must be enabled in your Google Cloud project:

1. Go to [Cloud Translation API](https://console.cloud.google.com/apis/library/translate.googleapis.com)
2. Click **Enable**

---

## Capabilities

The adapter's capability report is honest about the gap: text
translation, language detection and supported-languages discovery are
enabled; document translation reports `false` for every authentication
mode and edition, and a document request fails with the
unsupported-document-type category (`rust/app/src/providers/google/
adapter.rs`). Both apps show the Documents screen disabled with that
reason rather than faking support.

---

## Error Mapping

Google errors are normalized in the core before any UI sees them
(`rust/app/src/providers/google/mapper.rs` and the shared status map in
`rust/app/src/error/http.rs`; provider detail is truncated at 200
characters). The message form is `google: <body error message or http
status>`.

| Condition | Error category |
|---|---|
| HTTP 400, status `INVALID_ARGUMENT` naming a language or "not supported" | `unsupported_language` |
| HTTP 400, other | `invalid_provider_response` |
| HTTP 400, status `PERMISSION_DENIED` or `UNAUTHENTICATED` | `authentication_failure` |
| HTTP 400, status `RESOURCE_EXHAUSTED` | `quota_exceeded` |
| HTTP 401 or 403 | `authentication_failure` |
| HTTP 402 | `quota_exceeded` |
| HTTP 429 | `rate_limited` |
| HTTP 404 or 5xx (including 503 `UNAVAILABLE`) | `endpoint_unreachable` |
| Token mint failure (bad file, rejected assertion) | `authentication_failure` |

---

## Limitations

- The native adapter speaks Cloud Translation **v2 only** today:
  Advanced (v3) routing, its `location` requirement, and the v3
  document endpoint are not implemented.
- Document translation is reported unsupported by the capability model
  for every mode.
- The service-account path is persisted, not the file contents; see
  **B-052**, section "Deferred from the old backlog" of
  `docs/rust-next/STATE.md`.
- OAuth installed-app authentication is not yet supported; see
  **B-053**, same section.
- Billing must be enabled on the Google Cloud project.
