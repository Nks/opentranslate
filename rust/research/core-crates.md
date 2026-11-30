# Core crates - what the Rust core uses, matched to the TypeScript today

Research run 2026-11-30, worktree at `c37fa58` (port baseline `a791236` per ADR-004, `rust/DECISIONS.md`).
Method: every "today" claim is a `path:line` read from this repo. Every crate claim is from a source
opened during this run: crates.io API (version + release date, checked 2026-11-30), docs.rs, crate
repositories, Electron docs, Google docs. Nothing was built or run here.

## (a) HTTP client

### Findings (today's behavior)

| # | Behavior | Source |
|---|----------|--------|
| 1 | Transport is undici `fetch` injected or default, with an optional `dispatcher`; google passes `new Agent()` (plain), libre passes a dispatcher only for self-signed opt-in | `electron/services/http/provider-http.ts:116-123`, `electron/providers/google/http-client.ts:38,77`, `electron/providers/libretranslate/http-client.ts:66-72,80-84` |
| 2 | No proxy at all: no `ProxyAgent`, no env proxy anywhere; repo-wide search for `proxy` finds only comments in `app/composables/useApi.ts:24-25` | grep over `electron shared app scripts` |
| 3 | Every request sends `redirect: 'manual'` | `provider-http.ts:160` (execute path), `provider-http.ts:232` (download path) |
| 4 | Redirects are refused as an error: `response.type === 'opaqueredirect' || (response.status >= 300 && response.status < 400)` becomes `EndpointUnreachable` with `` `${config.providerId}: endpoint answered with a redirect (HTTP ${response.status}) - Redirects are not followed; use the final URL as the endpoint in Settings.` `` | `provider-http.ts:111-113`, `provider-http.ts:137-145` |
| 5 | Timeout: `AbortSignal.timeout(timeoutMs)` combined with the (never-wired) external signal via `AbortSignal.any`; per-request override `req.timeoutMs ?? config.timeoutMs`; settings default `requestTimeoutMs: 15_000` | `provider-http.ts:70-90,161,233`, `shared/schemas/settings.ts:99`, `shared/schemas/provider-settings.ts:44,52` |
| 6 | Document requests raise the budget: `Math.max(input.settings.requestTimeoutMs, DOCUMENT_REQUEST_TIMEOUT_MS)` where `DOCUMENT_REQUEST_TIMEOUT_MS: number = 5 * 60 * 1000` | `electron/providers/libretranslate/http-client.ts:97-100,181,187`, `shared/documents/limits.ts:10` |
| 7 | Response caps, enforced post-decompression because the stream reader counts decoded chunks: `` `const total += chunk.value.byteLength` ... `if (total > maxBytes)` `` | `electron/services/http/bounded-body.ts:30-38` (read loop) |
| 8 | Cap constants: `MAX_ERROR_BODY_BYTES: number = 64 * 1024`, `MAX_JSON_BODY_BYTES: number = 1024 * 1024`; too-large message `` `${providerId}: response body exceeds ${MAX_JSON_BODY_BYTES} bytes` `` with category `InvalidProviderResponse`; invalid JSON message `` `${providerId}: response body is not valid JSON` `` | `electron/services/http/response-body.ts:8-9,46-60` |
| 9 | Download caps: upload `50 * MEBIBYTE`, translated file download `100 * MEBIBYTE`; declared `content-length` pre-check then stream cap, message `` `${config.providerId}: downloaded file exceeds ${maxBytes} bytes` `` | `shared/documents/limits.ts:4,7`, `provider-http.ts:240-255`, `provider-http.ts:200-205` |
| 10 | Downloads only same-origin as the provider `baseUrl`, never carry the auth header | `provider-http.ts:52-61,98-109,219-234` |
| 11 | Bodies: form via `URLSearchParams` with `Content-Type: 'application/x-www-form-urlencoded'`; multipart via undici `FormData` with a `Blob` file part for `/translate_file` | `provider-http.ts:164-169`, `electron/providers/libretranslate/http-client.ts:170-182` |
| 12 | `executeOrNull` resolves `null` on 404 (used for `/frontend/settings`) | `provider-http.ts:184-198`, `electron/providers/libretranslate/http-client.ts:151-158` |
| 13 | All transport throws (DNS, refused, TLS included) are wrapped as `EndpointUnreachable` with `` `${config.providerId}: network error - ${...}` `` | `provider-http.ts:125-135` |
| 14 | TLS-vs-network code table exists (`TLS_CODES` with `CERT_HAS_EXPIRED`, `DEPTH_ZERO_SELF_SIGNED_CERT`, ...) but `toErrorCategory` has no main-process call site; only `tests/unit/shared/error-mapper.test.ts` uses it. The `allowSelfSignedTls` path does not classify, it disables verification: `connect: { rejectUnauthorized: false }` | `shared/errors/mapper.ts:22-30,60-102`, `electron/providers/libretranslate/http-client.ts:66-72` |
| 15 | Status-to-category mapping: 401/403 auth, 402 quota, 429 rate, 400 invalid, 404 and 5xx unreachable, else invalid; provider detail truncated at `MAX_PROVIDER_DETAIL_CHARS: number = 200` with `…` suffix | `shared/errors/http-mapper.ts:5,12-14,23-49` |

### reqwest facts (checked today)

| # | Fact | Source |
|---|------|--------|
| 1 | reqwest `0.13.5`, released 2026-09-08 | https://crates.io/crates/reqwest (API `max_stable_version` + `updated_at`) |
| 2 | Default features are `default-tls, charset, http2, system-proxy`; `default-tls: rustls`; `rustls: __rustls-aws-lc-rs, dep:rustls-platform-verifier, __rustls`; `system-proxy: hyper-util/client-proxy-system` | https://crates.io/api/v1/crates/reqwest/0.13.5 (features) |
| 3 | Redirect default: "Default will follow redirects up to a maximum of 10." and `Policy::default()` is `Policy::limited(10)`; `Policy::none()` doc: "Create a `Policy` that does not follow any redirect." | https://github.com/seanmonstar/reqwest/blob/master/src/async_impl/client.rs (`redirect` doc) and `src/redirect.rs:157-165` (fetched 2026-11-30) |
| 4 | Timeout doc: "The timeout is applied from when the request starts connecting until the response body has finished. Also considered a total deadline." Default is no timeout; `read_timeout` "applies to each read operation, and resets after a successful read." | https://github.com/seanmonstar/reqwest/blob/master/src/async_impl/client.rs (`timeout`, `read_timeout` docs) |
| 5 | Proxy default is auto: builder field initialized `auto_sys_proxy: true` and `proxies.push(ProxyMatcher::system())` when enabled; `no_proxy()` doc: "This also disables the automatic usage of the \"system\" proxy." | https://github.com/seanmonstar/reqwest/blob/master/src/async_impl/client.rs (`auto_sys_proxy`, `no_proxy` docs) |
| 6 | `gzip` feature doc: response body "is automatically decompressed" and "both `Content-Encoding` and `Content-Length` are removed from the headers' set"; sending sets `Accept-Encoding: gzip` when the caller set neither `Accept-Encoding` nor `Range` | https://github.com/seanmonstar/reqwest/blob/master/src/async_impl/client.rs (`gzip` doc) |
| 7 | Error predicates: `is_timeout()`, `is_connect()` (both walk the source chain); no rustls-specific predicate, no `rustls` mention in `src/error.rs` | https://github.com/seanmonstar/reqwest/blob/master/src/error.rs:118-175 (fetched 2026-11-30) |
| 8 | reqwest 0.13.5 depends on `rustls ^0.23.4`, `hyper-rustls ^0.27.0`, `tokio-rustls ^0.26`, `tower-http ^0.6.8`, `rustls-platform-verifier >=0.6.0, <0.8.0` | https://crates.io/api/v1/crates/reqwest/0.13.5/dependencies |
| 9 | `multipart` feature exists (`dep:mime_guess, dep:futures-util`) | https://crates.io/api/v1/crates/reqwest/0.13.5 (features) |

### Recommendation

- `reqwest = "0.13.5"` with `default-features = false`, `features = ["rustls", "http2", "charset", "gzip", "multipart", "json"]`. This keeps rustls 0.23.x (resolves `^0.23.4`, current stable `0.23.46`, https://crates.io/crates/rustls) with platform verifier, and drops native-tls.
- Match today's refusals: `.redirect(reqwest::redirect::Policy::none())`, `.no_proxy()`, plus omit the `system-proxy` feature entirely (today's undici has no proxy at all).
- Two clients: one with `.timeout(Duration::from_millis(15000))` semantics, one for document upload/download where the budget is `max(requestTimeoutMs, 300000)`; reqwest's timeout covers "until the response body has finished", same as `AbortSignal.timeout` covering the streamed read today.
- Caps after the stream: enforce `64 * 1024` (error bodies), `1024 * 1024` (JSON bodies), `100 * 1024 * 1024` (downloads) by counting bytes from `bytes_stream()` after decompression, mirroring `bounded-body.ts:23-41`. Keep the `content-length` pre-check but re-run the stream cap regardless (with `gzip` reqwest strips `Content-Length` for decompressed bodies, so the pre-check cannot be trusted alone).
- TLS-vs-network: walk the `reqwest::Error` source chain, downcast to `rustls::Error` (add `rustls = "0.23"` as a direct dep so the type matches). For parity, map cert errors to `endpoint_unreachable` exactly like today's `send()` does, but keep the match arm named so the owner can flip to `tls_error` later.

### Traps

1. reqwest default follows 10 redirects; forgetting `Policy::none()` silently accepts redirects the TS refuses.
2. reqwest default proxies (feature + `auto_sys_proxy`) route traffic the TS client sends direct. Feature-off plus `no_proxy()` both needed; a proxy env var in the parity harness host would otherwise change only the Rust side.
3. `Policy::none()` yields the 3xx response itself; the refusal message and body-cancel must be rebuilt in the core, including `opaqueredirect`'s cousin: TS treats it status-agnostically (`response.status` is 0 there), Rust will see the real 3xx code in the message. The harness error-text comparison must allow for that or pin a fake server that only sends real 3xx.
4. reqwest's `gzip` removes `Content-Length` and `Content-Encoding`; today's `download()` pre-check (`provider-http.ts:240`) sees whatever undici exposed. Compare final sizes, not headers.
5. Multipart bytes differ: undici's boundary string and part-header order vs `reqwest::multipart`. ADR-003 compares provider request "body"; multipart must be compared structurally (field names, filename, file bytes) not byte-wise. Open question 4.
6. reqwest sends `Accept-Encoding: gzip` automatically when the `gzip` feature is on; undici fetch also sends gzip today. No parity issue, but fake servers that branch on `Accept-Encoding` will see it.
7. A single client-level timeout cannot reproduce today's per-request override (`req.timeoutMs ?? config.timeoutMs`) and the document `Math.max` rule; either build the document call on a separate client or wrap it in `tokio::time::timeout`.

## (b) Google auth

### Findings (today's behavior)

| # | Behavior | Source |
|---|----------|--------|
| 1 | Both auth modes exist. `api-key` mode: key appended as `?key=`/`&key=` query param, `getAccessToken()` always throws `` `google: api-key mode does not issue bearer tokens - caller must use the ?key= query parameter` `` with category `AuthenticationFailure` | `electron/providers/google/auth.ts:116-134`, `electron/providers/google/http-client.ts:58-67` |
| 2 | `service-account` mode: `new GoogleAuth({ keyFile: input.credentialsJsonPath, scopes: ['https://www.googleapis.com/auth/cloud-translation'] })` (scope is `auth.ts:62`); access token fetched per call from the cached client, failures wrapped as `AuthenticationFailure` `` google: failed to obtain access token - ${message} `` | `electron/providers/google/auth.ts:57-94` |
| 3 | Token used as `Authorization: Bearer ${...}` header only in non-api-key mode | `electron/providers/google/http-client.ts:79-85` |
| 4 | Library version today: `google-auth-library` `^11.3.0` | `package.json:68` |
| 5 | Client + auth object are cached per adapter instance (`cachedClient`) | `electron/providers/google/adapter.ts:66-86` |
| 6 | Service-account JSON is validated at pick time: required string keys `client_email`, `private_key`, `project_id`; messages `File is not valid JSON.`, `JSON root must be an object.`, `` Missing required key${missing.length > 1 ? 's' : ''}: ${missing.join(', ')}. `` | `electron/services/settings/credentials-validator.ts:14-18,40-73` |

### Rust options (checked today)

| Option | Version | Notes (opened sources) |
|--------|---------|------------------------|
| `gcp_auth` | 0.13.0, released 2026-11-23 | https://crates.io/crates/gcp_auth. Docs: `CustomServiceAccount::from_file` + `service_account.token(scopes)`; "A TokenProvider handles caching tokens for their lifetime; it will not make a request if an appropriate token is already cached." Also `provider()` ambient discovery chain (env var, gcloud file, metadata server, CLI) which today's app never uses. https://docs.rs/gcp_auth/latest/gcp_auth/ . Default crypto feature `ring`; it pulls its own `hyper-rustls` stack. |
| `yup-oauth2` | 12.1.2, released 2026-01-07 | https://crates.io/crates/yup-oauth2. Docs: "Service account flow ... no user interaction is required"; "This crate implements OAuth for Service Accounts based on the Google APIs; it may or may not work with other providers." https://docs.rs/yup-oauth2/latest/yup_oauth2/ |
| Small JWT-bearer flow with `jsonwebtoken` | 12.0.0, released 2026-11-13 | https://crates.io/crates/jsonwebtoken. README: `Algorithm` incl. `RS256`, default feature `use_pem` for PEM keys (`EncodingKey::from_rsa_pem` usage shown). https://github.com/Keats/jsonwebtoken (README fetched 2026-11-30). Protocol per Google docs https://developers.google.com/identity/protocols/oauth2/service-account : POST to `https://oauth2.googleapis.com/token`, `grant_type` value `urn:ietf:params:oauth:grant-type:jwt-bearer`, `assertion` = signed JWT; the doc's JWT has `scope`, `aud` `https://oauth2.googleapis.com/token`, `exp`, `iat`. |

### Recommendation

- Hand-rolled JWT-bearer: `jsonwebtoken = "12.0.0"` (features default, `use_pem` for PKCS#8 `private_key`) signing with `RS256`, plus the core's reqwest client POSTing `grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer` and the assertion to `https://oauth2.googleapis.com/token`. One HTTP stack, exact match to what `google-auth-library` does, and the error text stays under core control (must reproduce `google: failed to obtain access token - <message>` as `AuthenticationFailure`).
- Token cache to match: one `tokio::sync::Mutex` per auth provider holding `{ access_token, expires_at }`; refresh only when expired (today the library refreshes on demand). Keep a small safety margin (google-auth-library/gtoken behavior margin was not verified today; open question).
- Scope string exactly `https://www.googleapis.com/auth/cloud-translation` (auth.ts:62). API-key mode must never build a token client (auth.ts:116-134).
- If the owner prefers a crate: `gcp_auth 0.13.0` via `CustomServiceAccount` only (never `provider()`), accepting a second TLS/HTTP stack in the tree.

### Traps

1. Ambient-credential surprise: `gcp_auth::provider()` reads `GOOGLE_APPLICATION_CREDENTIALS`, gcloud config, metadata server, CLI - none of that exists today; use the explicit file path from settings only.
2. The api-key path appends `key=` with `encodeURIComponent` (google/http-client.ts:63-64); Rust must URL-encode the same set (form_urlencoded handles the value; compare against the TS output in the harness).
3. google-auth-library's token endpoint errors surface today through `auth.ts:88-92` as `AuthenticationFailure`; a raw reqwest token-POST failure needs the same wrapping or parity breaks on bad-key tests.
4. Today the adapter caches the client for its lifetime; a Rust cache must not outlive provider switch (handlers build a new adapter per `provider:switch`, `electron/services/translation/handlers.ts:92-103`).
5. Service-account JSON is read by file path from settings (`credentialsJsonPath`); the contents never go through IPC today (credentials-validator.ts header comment) - keep the same rule at the FFI boundary.

## (c) SQLite

### Findings (today's behavior)

| # | Behavior | Source |
|---|----------|--------|
| 1 | Driver: `better-sqlite3` `^13.0.3`; file `join(userDataDir, 'history.db')` | `package.json:85`, `electron/main/ipc-setup.ts:210` |
| 2 | One pragma at open: `db.pragma('journal_mode = WAL')` | `electron/services/history/store.ts:66` |
| 3 | No schema version anywhere (no `user_version`, no migrations table); the schema marker is `CREATE TABLE IF NOT EXISTS history (...)` plus `CREATE INDEX IF NOT EXISTS idx_history_created ON history (created_at DESC);` | `electron/services/history/store.ts:39-50,67` |
| 4 | Columns: `id TEXT PRIMARY KEY, source_text TEXT NOT NULL, translated_text TEXT NOT NULL, source_lang TEXT NOT NULL, target_lang TEXT NOT NULL, provider TEXT NOT NULL, created_at TEXT NOT NULL` | `electron/services/history/store.ts:40-48` |
| 5 | Row ids `randomUUID()` (v4), timestamps `new Date().toISOString()` | `electron/services/history/store.ts:2,107,113` |
| 6 | List: `SELECT * FROM history ORDER BY created_at DESC LIMIT @limit OFFSET @offset`, defaults `50`/`0` | `electron/services/history/store.ts:73-74,132-135` |
| 7 | Search: `SELECT * FROM history WHERE source_text LIKE @pattern OR translated_text LIKE @pattern ORDER BY created_at DESC LIMIT @limit`, pattern built as `` `%${input.query}%` ``, no `ESCAPE` clause, default limit `50` | `electron/services/history/store.ts:76-77,140-145` |
| 8 | Retention after each add: `last-30-days` prunes `created_at < ISO cutoff` (30 days), `last-100-entries` keeps newest 100; `forever` no-op | `electron/services/history/store.ts:81-95` |
| 9 | Prune-by-count SQL: `DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY created_at DESC LIMIT @keep)` | `electron/services/history/store.ts:84-86` |

### Crate facts (checked today)

- `rusqlite` 0.43.0 released 2026-11-15; default features are `cache, ffi-sqlite-wasm-rs`; `bundled` = `libsqlite3-sys?/bundled, modern_sqlite` (https://crates.io/crates/rusqlite and /api/v1/crates/rusqlite/0.43.0 features).
- `libsqlite3-sys` 0.40.0 bundles SQLite `#define SQLITE_VERSION        "3.54.1"` (https://github.com/rusqlite/rusqlite/blob/master/libsqlite3-sys/sqlite3/sqlite3.h, fetched 2026-11-30).
- better-sqlite3 shipped the same SQLite generation: v13.0.2 "Update SQLite to version 3.53.4", v13.1.1 "Update SQLite to version 3.54.1" (https://github.com/WiseLibs/better-sqlite3 releases, fetched 2026-11-30). SQLite's file + WAL formats are version-independent forward/backward compatible within the same format generation.

### Recommendation

- `rusqlite = { version = "0.43.0", default-features = false, features = ["bundled"] }`. Open the existing file, run `PRAGMA journal_mode = WAL;`, then the two `CREATE ... IF NOT EXISTS` statements copied verbatim from `SCHEMA_SQL`.
- Copy the five prepared statements character-for-character (list/search/delete/clear/prune-old/prune-excess) so search semantics are identical, including bare `LIKE` with the raw user query wrapped in `%`.
- `uuid = { version = "1.29.3", features = ["v4"] }` (https://crates.io/crates/uuid) for `id`, lowercase hyphenated form matches `randomUUID()`.
- Timestamps: a fixed `YYYY-MM-DDTHH:MM:SS.mmm` + `Z` format (three fractional digits, always) for `created_at` and the settings quarantine stamp, matching `toISOString()` (chrono 0.4.45, https://crates.io/crates/chrono, can format it).

### Traps

1. `LIKE` today is unescaped: user `%` and `_` act as wildcards (store.ts:140-141 has no ESCAPE). "Fixing" this in Rust diverges from the oracle.
2. `created_at` ordering is plain text comparison of ISO strings; any Rust format drift (missing `.mmm`, `+00:00` instead of `Z`) breaks ordering and the 30-day cutoff comparison (store.ts:90 compares strings).
3. rusqlite default features pull `ffi-sqlite-wasm-rs`; keep `default-features = false`.
4. Do not add `user_version` or a migration table "for hygiene": today's file has none, and ADR-005 requires reading the existing file as-is.
5. The `-wal` file: while an Electron process is mid-write the Rust reader on the same machine is fine (WAL is multi-connection), but do not copy `history.db` alone in parity fixtures; copy the trio or checkpoint first.
6. better-sqlite3 runs synchronous statements; rusqlite from async code should sit on `spawn_blocking` or a single dedicated thread to keep today's "add is synchronous inside the handler" behavior (store.ts add is sync).

## (d) Settings file I/O

### Findings (today's behavior)

| # | Behavior | Source |
|---|----------|--------|
| 1 | File `settings.json` in userData; atomic write = `writeFile(targetPath + '.tmp')` then `rename` to target, same directory | `electron/services/settings/store.ts:20,218-222,235` |
| 2 | Byte shape: `` JSON.stringify(merged, null, 2) `` - 2-space pretty JSON, no trailing newline | `store.ts:327` |
| 3 | Top-level key order fixed by the merge object: `schemaVersion`, `app`, `providers` | `store.ts:130-137` |
| 4 | `app` key order = default literal order: `launchAtStartup, theme, defaultTargetLanguage, debounceMs, historyEnabled, historyRetentionMode, showTray, closeBehavior, shortcuts{quickTranslate, openMain, quickTranslateEnabled}, advanced{requestTimeoutMs}, activeProvider{providerId, sourceSelection{mode, code}, targetLanguage}, targetHistory` | `shared/schemas/settings.ts:69-109` |
| 5 | Provider slice key order = schema order, e.g. google `enabled, authMode, projectId, credentialsJsonPath, apiKey, edition, location, requestTimeoutMs`; libre `enabled, endpoint, apiKey, requestTimeoutMs, allowSelfSignedTls` | `shared/schemas/provider-settings.ts:12-21,23-34` |
| 6 | One serialized writer: a promise chain (`writeChain`/`enqueueWrite`) serializes all save/reset tasks | `store.ts:242-249,312-344` |
| 7 | Read path: missing file (`ENOENT`) → defaults; unparsable or schema-invalid → quarantine rename `` `${targetPath}.corrupted-${stamp}` `` with `stamp = new Date().toISOString().replace(/[:.]/g, '-')`, then defaults | `store.ts:224-232,251-284` |
| 8 | Unknown keys are stripped by zod on read/save, so the written file is normalized; migrations fill `showTray`, `closeBehavior`, `targetHistory`, `activeProvider` object form | `store.ts:66-107,140-216,286-296` |
| 9 | `secrets.json` (today) same pattern: `.tmp`+rename, 2-space pretty, per-entry object key order `cipher, lastUpdated`, `cipher` = base64 of safeStorage bytes | `electron/services/secrets/vault.ts:65-69,94,111-116` |

### Crate facts (checked today)

- `tempfile` 3.27.0 (https://crates.io/crates/tempfile); `NamedTempFile::persist` renames the temp file to the target ("Persist the named temporary file...", `pub fn persist<P: AsRef<Path>>(self, new_path: P) -> Result<F, PersistError<F>>`), https://github.com/Stebalien/tempfile/blob/master/src/file/mod.rs:749-780 (fetched 2026-11-30).
- `serde_json` 1.0.154 with feature `preserve_order: indexmap, alloc, dep:foldhash` (https://crates.io/api/v1/crates/serde_json/1.0.154).

### Recommendation

- `serde_json = { version = "1.0.154", features = ["preserve_order"] }`; typed structs in declaration order reproduce `app`/provider-slice order; `preserve_order` covers the `providers` map so insertion order (registry order) survives round-trips instead of BTreeMap alphabetical order.
- Write with `serde_json::to_string_pretty` (2-space indent, serde_json's default) and no appended newline; verify the exact output against an Electron-produced fixture in the contract harness before trusting it.
- Atomic write: `tempfile::NamedTempFile` created in the userData directory (same-device rename), fill, `persist(target)`; keep a `tokio::sync::Mutex` around the read-modify-write-save block (the "one serialized writer" role of `writeChain`).
- Quarantine: keep the exact filename recipe `settings.json.corrupted-<ISO with : and . replaced by ->` and the defaults-restore fallback.
- Legacy secret tolerance: a `secrets.json` carrying old safeStorage base64 blobs must load and report "no key" (ADR-005 in `rust/DECISIONS.md`), so the loader treats the old file shape as "entry present but unreadable".

### Traps

1. `.tmp` today is a fixed sibling name, not a random temp: two processes can collide. tempfile's random name is safer but leaves different leftovers if a crash occurs mid-write; if the harness diffs directory contents after a crash it will see a difference.
2. `to_string_pretty` and `JSON.stringify(x, null, 2)` must be checked character-by-character on a fixture: string escaping rules (e.g. lone surrogates, `/`) differ between JS and Rust.
3. serde ignores unknown fields by default = zod strip behavior, good; do not add `deny_unknown_fields` to `app`/provider structs.
4. Key-order parity only holds if Rust field declaration order matches the literal orders cited above; a struct refactor rewrites the file diff.
5. `reset()` today writes defaults, not deletes the file (store.ts:334-344); port that as write-too.

## (e) Validation replacing zod

### Findings (do zod messages reach the user?)

| # | Path | Reaches UI? | Source |
|---|------|-------------|--------|
| 1 | IPC inputs for `document:drop`/`document:translate` are zod-parsed; on failure a fixed `AppError` message `` `${channel}: invalid request payload` `` is thrown (zod text not shown) | fixed text only | `electron/services/documents/handlers.ts:147-163,83-85` |
| 2 | `settings:update`/`secrets:set`/`translation:*`/`language:list` inputs are cast without parsing (`input as ...`) | n/a | `electron/main/ipc-setup.ts:108-129,163-190` |
| 3 | Settings store failures embed zod issue text: `` `Invalid settings patch for provider "${descriptor.id}": ` + `${...error.issues[0]?.message ?? 'unknown'}` `` (two sites) and `` `Invalid settings update at app.${pathLabel}: ${issue?.message}` `` | yes | `electron/services/settings/store.ts:87-90,103-106,315-321` |
| 4 | Renderer formatting: category `unknown` (plain `Error` from store) → `short` = `Something went wrong. See details for the underlying error.` (hint only if the message contains the ` - ` separator), `detail` = the full wrapped message `[unknown] Error: Invalid settings patch for provider "libretranslate": <zod message>` | yes, verbatim in `detail` | `electron/services/ipc/safe-handler.ts:26-41`, `shared/errors/format.ts:24-25,43-47,79-103` |
| 5 | Custom zod messages in schemas: `Invalid quick-translate shortcut accelerator`, `endpoint must use http or https`; zod version is `^4.6.7`; other failures use zod built-in default messages whose exact wording is version-dependent | would flow through #3 | `shared/schemas/settings.ts:17-23`, `shared/schemas/provider-settings.ts:25-34`, `package.json:82` |
| 6 | No test asserts any zod default message string (searched `Invalid settings`, `Expected string`, `received string` in `tests/`: no hits) | - | grep over `tests` |

### Options (checked today)

- `garde` 0.23.0 (2026-05-23), derive-based, message text is its own templates (https://crates.io/crates/garde).
- `validator` 0.21.0 (2026-07-27), same tradeoff (https://crates.io/crates/validator).
- Hand-written: `serde` 1.0.229 derive + validate functions emitting the exact strings (https://crates.io/crates/serde).

### Recommendation

- Hand-written validation. ADR-003 (`rust/DECISIONS.md`) compares "the error category and user-facing message text exactly"; store messages interpolate zod `issues[0].message` verbatim into text the renderer shows. Neither garde nor validator reproduces zod 4 wording, and the two custom strings plus zod defaults must be constants in one Rust module (start with: `Invalid quick-translate shortcut accelerator`, `endpoint must use http or https`, plus the three store templates).
- Shape rules port directly: enums are Rust enums (`theme`, `retention`, `closeBehavior`, `authMode`, `edition`); `discriminatedUnion('mode', auto|explicit)` becomes `#[serde(tag = "mode")]`; `.nullable()` becomes `Option<T>` with explicit `null` handling; `z.number().int().positive()` / `.min(0).max(5000)` become integer range checks; `debounceMs: 350`, `requestTimeoutMs: 15_000` defaults live in one `Default` impl (settings.ts:84-109, provider-settings.ts:36-53); `targetHistory` dedup + `TARGET_HISTORY_MAX` cap becomes a plain function (settings.ts:51-67); `z.string().url()` + http/https refine becomes `url::Url::parse` (url 2.5.9, https://crates.io/crates/url) + scheme check.
- Document-input strictness: `documentTranslateRequestSchema`/`documentDropRequestSchema` are `strictObject` with regex `/^[A-Za-z]{2,8}(?:-[A-Za-z0-9]{1,8}){0,3}$/`, max 35 for codes, max 4096 + no-NUL for `filePath` (messages: `filePath must not contain NUL bytes`); on failure the user sees the fixed `${channel}: invalid request payload`, so here Rust may use serde `deny_unknown_fields` freely - output never leaks zod text.

### Traps

1. zod `issues[0]` ordering is the schema's own traversal order; Rust's validator must check in the same order so "first issue" matches.
2. zod `.min(1)` on nullable strings (e.g. google `apiKey`) means empty string is invalid but null is fine - reproduce, do not coalesce.
3. zod default strip semantics: the written settings file must drop unknown keys exactly like today; serde permissive default + typed rewrite does this.
4. The store throws bare `Error` (category `unknown`) for bad settings patches while the document handler throws `AppError` (category `internal_app_error`); the `[category]` prefix in the renderer differs (`safe-handler.ts:33-36`); keep both.
5. `formatErrorMessage` splits a hint at the em-dash separator ` - ` (format.ts:47); any Rust message that adds or removes ` - ` changes what the UI shows as `short`.

## (f) Secrets

### Findings (today's behavior)

| # | Behavior | Source |
|---|----------|--------|
| 1 | Secrets live in `userData/secrets.json` as `{ cipher: base64(safeStorage bytes), lastUpdated: ISO string }` per provider id; atomic `.tmp`+rename, 2-space pretty | `electron/services/secrets/vault.ts:8,42-47,65-69,94,111-116` |
| 2 | If safeStorage is unavailable, values go to an in-memory map flagged `epheral/ ephemeral: true` (no disk) | `vault.ts:74,97-110` |
| 3 | `secrets:test` returns `{ present, lastUpdated }`; no `secrets:get` ever crosses to the renderer; `getMainOnly` is main-only | `vault.ts:125-183`, `electron/services/settings/handlers.ts:86-90`, `rust/DECISIONS.md` ADR-010 |
| 4 | Target design for Rust: Keychain (macOS) / Secret Service libsecret (Linux); Electron safeStorage blobs are not decrypted; a stale encrypted file must load with "key missing" (ADR-005, ADR-010 in `rust/DECISIONS.md`) | `rust/DECISIONS.md:32-35,53-55` |

### Crate facts (checked today)

- `keyring` 4.2.0, released 2026-08-29; features: `default: v1`, `v1: apple-native-keyring-store/keychain, windows-native-store, zbus-secret-service-keyring-store`; a separate `dbus-secret-service-keyring-store` (sync dbus) exists behind the `cli` preset (https://crates.io/api/v1/crates/keyring/4.2.0).
- README: the v1 feature "gives your application the ability to set, get, and delete both plain-text and binary secrets in the native secure stores on Mac, Windows, and *nix ... using exactly the same API as the original v1"; apps wanting per-platform store control "should take dependencies on the keyring-core crate and the specific credential stores they want to use" (https://github.com/open-source-cooperative/keyring-rs README, fetched 2026-11-30). The brief's macOS feature name `apple-native` does not exist in 4.2.0; the macOS store is `apple-native-keyring-store` pulled in by `v1`.
- `keyring-core` 1.1.0 (2026-11-20, https://crates.io/crates/keyring-core): `Entry::new(service, user)`, `Entry::new_in_store(store, service, user)` (https://docs.rs/keyring-core/latest/keyring_core/struct.Entry.html). The v1 wrapper exposes `Entry::new(service: &str, username: &str) -> Result<Self>`, `Entry::store_status()`, `set_password(&self, password: &str)`, `set_secret`, `get_password(&self) -> Result<String>`, `get_secret`, `delete_credential` (https://docs.rs/keyring/latest/keyring/v1/struct.Entry.html).
- Error enum (keyring-core, `#[non_exhaustive]`): `PlatformFailure(PlatformError)`, `NoStorageAccess(PlatformError)`, `NoEntry`, `BadEncoding(Vec<u8>)`, `BadDataFormat(Vec<u8>, PlatformError)`, `BadStoreFormat(String)`, `TooLong(String, u32)`, `Invalid(String, String)`, `Ambiguous(Vec<Entry>)`, `NoDefaultStore` (https://docs.rs/keyring-core/latest/keyring_core/error/enum.Error.html).
- Secret Service flavor: the `v1` preset uses `zbus-secret-service-keyring-store` (async zbus inside, synchronous API surface on top); `dbus-secret-service-keyring-store` is the sync-transport alternative (features list above).

### Recommendation

- `keyring = { version = "4.2.0", default-features = false, features = ["v1"] }`: one synchronous API, macOS Keychain + Linux Secret Service, no Windows code needed (ADR-002).
- Service/user naming becomes the core's contract (suggested `service = "OpenTranslate"`, `username = providerId`); pick it deliberately, it is what users will see in Keychain Access and `secret-tool`.
- Map `Error::NoEntry` to "present: false" for `secrets:test` and to "key missing" for adapter reads; map every other variant to an `AuthenticationFailure`-adjacent core error with `NoStorageAccess` wording surfaced.
- Legacy `secrets.json`: the loader may read it for the presence/`lastUpdated` report but never decrypt; ADR-005 says the user re-enters once.
- If per-platform store choice or async is wanted later, drop to `keyring-core = "1.1.0"` plus explicit store crates, per the README guidance.

### Traps

1. `Error` is non-exhaustive: match with a wildcard arm; do not exhaustively match and break on a patch bump.
2. Linux headless sessions have no Secret Service daemon; the harness/CI gate (homelab per ADR-007) needs `dbus-daemon` + a secret service or `Entry::store_status()` returns an init error, not `NoEntry`.
3. The v1 sync API over the zbus store blocks internally; if the core ever calls keyring from inside an async fn it should run via `spawn_blocking` to avoid starving the tokio worker.
4. Today's `lastUpdated` is file metadata; keyring itself gives no timestamp. Either store it as a second (non-secret) entry or a metadata file - decision, open question 3.
5. `TooLong` limits differ per backend (macOS Keychain attribute limits vs Secret Service); the `Invalid`/`TooLong` errors must land in a category, not a panic.
6. macOS: unsigned dev builds prompt Keychain access per build identity; packaging identity changes re-prompt (out-of-repo OS behavior; named dependency, not investigated further).

## (g) Runtime and cancellation

### Findings (today's behavior)

| # | Behavior | Source |
|---|----------|--------|
| 1 | `translation:cancel` calls `orchestrator.cancel()`, which aborts the current `AbortController` and nulls it | `electron/main/ipc-setup.ts:122-124`, `electron/services/translation/handlers.ts:141-143`, `electron/services/translation/orchestrator.ts:26-31` |
| 2 | But the signal never reaches the provider HTTP: `createProviderHttp` accepts `abortSignal` (provider-http.ts:40) and both http-clients accept it, yet the orchestrator's controller is not passed anywhere; the adapter is created with only `settings` + `getSecret`; repo-wide, `abortSignal` appears only inside the three http files. Net effect: cancel = discard the result, the provider request still completes | `orchestrator.ts:44-48`, `electron/services/translation/handlers.ts:92-101`, grep `abortSignal` over `electron` |
| 3 | Latest-wins: each translate bumps a sequence counter and cancels the previous controller; stale successes and `AbortError` resolve to `null` | `orchestrator.ts:33-69` |
| 4 | Per-request timeouts are the only real network-cancel path (section (a) #5-6) | `provider-http.ts:70-90` |

### Crate / UniFFI facts (checked today)

- `tokio` 1.54.1 (2026-10-21), `tokio-util` 0.7.20 (2026-10-09) (https://crates.io/crates/tokio, /tokio-util).
- `tokio_util::sync::CancellationToken`: "Cancel the CancellationToken and all child tokens which had been derived from it. This will wake up all tasks which are waiting for cancellation." and `is_cancelled()` (https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html).
- UniFFI 0.33.0 (2026-11-25), feature `tokio: uniffi_core/tokio` (https://crates.io/api/v1/crates/uniffi/0.33.0). Manual, async overview: "Can you integrate with Rust Runtimes like tokio? Yes. This will vary for each runtime, but the typical procedure is: Keep a reference to the runtime / Use a bridge function like tokio::Runtime::spawn to await a future that runs in that runtime." and "There's also the `uniffi::async_runtime` macro attribute to help with this, but it's not clear if we want to continue to support it (#1726)" (https://mozilla.github.io/uniffi-rs/latest/internals/async-overview.html, fetched 2026-11-30). The same page warns "some Rust crates will present async APIs that silently start up runtimes in the background. For example, reqwest will start a tokio runtime."

### Recommendation

- `tokio = { version = "1.54.1", features = ["rt-multi-thread", "time", "sync", "net", "macros"] }`; the core owns one `Runtime` (or takes a handle at init). UniFFI async functions work: declare `async` in the interface and let the executor be either the core-held runtime (bridge via `Runtime::spawn` + handle kept by the bindings, per the overview quote) or the `uniffi` `tokio` feature executor. The Linux GTK app drives it with glib alongside its tokio handle; the Swift app drives UniFFI's foreign executor callbacks from its own thread pool. Do not rely on `uniffi::async_runtime` given the upstream uncertainty (#1726).
- Cancellation port: keep today's exact observable semantics first - a per-core `AtomicU64` sequence + per-call result check; "cancel" only marks the current sequence stale so the FFI callback resolves without a value. The in-flight provider request must keep running (the fake servers in the contract harness will see the request complete today; a true-abort Rust core would show a missing/early-closed request).
- Per-request timeouts via `tokio::time::timeout` or reqwest client timeouts; the document path uses the `max(requestTimeoutMs, 300000)` rule (libre/http-client.ts:97-100).
- Add `tokio-util = "0.7.20"` only when/if true network cancellation is approved (drop the request future / `select` on a `CancellationToken`); then compare the harness delta and update the parity baseline deliberately.

### Traps

1. The big one: "fixing" cancel to actually abort the request is a behavior change, visible per-call in ADR-003's provider-request comparison. Do not bundle it with the port. (Open question 2.)
2. Today's stale results resolve as `null` rather than an error; the FFI result type must be nullable, not `Cancelled`-error, or the UIs will invent a third state.
3. `setAdapter` also calls `cancel()` first (orchestrator.ts:83-86): a provider switch discards an in-flight translate's result too; replicate.
4. UniFFI async fn across a foreign event loop needs care with the `Send`+`'static` bound on returned types; errors crossing back must be plain data (category + message), mirroring the safe-handler boundary rule (safe-handler.ts:26-41).
5. reqwest silently spawning a runtime in background threads (per the uniffi overview note) is a second runtime if the core also owns one; construct all clients inside the core's runtime context.

## (h) Data paths

### Findings (today's behavior)

| # | Fact | Source |
|---|------|--------|
| 1 | All three data files live under `app.getPath('userData')`: `settings.json`, `secrets.json`, `history.db` | `electron/main/ipc-setup.ts:71,210`, `store.ts:235`, `vault.ts:72` |
| 2 | Repo `package.json` has `"name": "opentranslate-desktop"` and no `productName` field | `package.json:2` (whole file read) |
| 3 | `electron-builder.yml` line 2 sets `productName: OpenTranslate Desktop` (line 1 `appId: com.opentranslate.desktop`) | `electron-builder.yml:1-2` |
| 4 | docs claim (not SoT, code-level check pending): packaged macOS `~/Library/Application Support/OpenTranslate Desktop/`, Linux `~/.config/OpenTranslate Desktop/` | `docs/architecture.md:252-256` |

### External rules (checked today)

- Electron, `docs/api/app.md` (https://www.electronjs.org/docs/latest/api/app): `appData` = `%APPDATA%` on Windows, `$XDG_CONFIG_HOME` or `~/.config` on Linux, `~/Library/Application Support` on macOS. `userData` "by default is the `appData` directory appended with your app's name". `app.getName()`: "the name in the application's `package.json` file"; "you should usually also specify a `productName` field ... which will be preferred over `name` by Electron." (https://github.com/electron/electron/blob/main/docs/api/app.md, fetched 2026-11-30.)
- So: dev runs (package.json has no productName) → name `opentranslate-desktop` → macOS `~/Library/Application Support/opentranslate-desktop`, Linux `~/.config/opentranslate-desktop`. Packaged → Electron prefers `productName` only if it is in the packaged app's `package.json`.
- Whether electron-builder injects `productName` into the packaged `package.json` is electron-builder behavior outside this repo; not verified this run (named dependency, digging stopped). The repo's own `files` list copies `package.json` as-is (`electron-builder.yml:12`). If Electron prefers productName and the packaged package.json lacks it, the packaged userData is also `opentranslate-desktop`, contradicting docs/architecture.md.
- `dirs` 7.0.0 (2026-09-05, https://crates.io/crates/dirs): README table - `config_dir` is "Some($XDG_CONFIG_HOME) or Some($HOME/.config)" on Linux and "Some($HOME/Library/Application Support)" on macOS (https://github.com/soc/dirs-rs README, fetched 2026-11-30). `directories` 6.0.0 last released 2025-01-12 (https://crates.io/crates/directories); README calls it the "mid-level sister library" and recommends `ProjectDirs` only for app-scoped dirs.

### Recommendation

- Use `dirs = "7.0.0"`. `dirs::config_dir()` equals Electron's `appData` on macOS and Linux; `userData` = `config_dir().join(app_name)`. `directories`/`ProjectDirs` adds a reverse-DNS identity the Electron app does not have today (ADR-005 requires the same paths), so skip it; also its release line is a year stale.
- Do not put the name rule inside the core: take `data_dir: PathBuf` as a constructor input (the TS services already take `userDataDir`, store.ts:24, vault.ts:17). Each native shell resolves it the way Electron would (owner picks the constant; see open question 1).

### Traps

1. Dev-vs-packaged name split: today's Electron data may exist under two different directory names on the same machine (dev vs packaged). "Read the existing settings" (ADR-005) needs the owner to say which one the Rust app adopts, or to search both.
2. Spaces in the name (`OpenTranslate Desktop`) vs lowercase (`opentranslate-desktop`) are user-visible differences; a migration that renames the directory is a data-risk change, not a rename.
3. macOS sandbox/App Store would move containers entirely - not today's packaging (electron-builder dmg), but named here as an OS dependency if packaging ever changes.

## Proposed `[dependencies]` for the core crate

Versions verified on crates.io 2026-11-30. Feature sets per sections above.

```toml
[dependencies]
tokio = { version = "1.54.1", features = ["rt-multi-thread", "time", "sync", "net", "macros"] }
reqwest = { version = "0.13.5", default-features = false, features = ["rustls", "http2", "charset", "gzip", "multipart", "json"] }
rustls = "0.23"                                  # error downcast for cert-vs-network (reqwest pins ^0.23.4)
serde = { version = "1.0.229", features = ["derive"] }
serde_json = { version = "1.0.154", features = ["preserve_order"] }
rusqlite = { version = "0.43.0", default-features = false, features = ["bundled"] }
keyring = { version = "4.2.0", default-features = false, features = ["v1"] }
jsonwebtoken = "12.0.0"                          # SA JWT-bearer, RS256
tempfile = "3.27.0"                              # atomic writes in the data dir
dirs = "7.0.0"
url = "2.5.9"
form_urlencoded = "1.2.3"                        # ?key= and token-form parity
uuid = { version = "1.29.3", features = ["v4"] }
chrono = "0.4.45"                                # toISOString-shaped stamps, fixed 3-digit fraction
thiserror = "2.0.21"
```

`rust/ffi` (UniFFI wrapper crate, not the core): `uniffi = { version = "0.33.0", features = ["tokio"] }`.
`tokio-util = "0.7.20"` is intentionally absent until true network cancellation is approved (open question 2); `gcp_auth = "0.13.0"` is the fallback if the JWT flow is rejected (open question 6); `garde`/`validator` deliberately unused (section (e)); `persist` crate deliberately unused, `tempfile::NamedTempFile::persist` covers it.

## Brief corrections

1. Brief (c) says "the pragmas and schema version today's code sets": today sets exactly one pragma, `journal_mode = WAL` (`electron/services/history/store.ts:66`), and no schema version at all - no `user_version`, no migration table; the schema is idempotent `CREATE TABLE IF NOT EXISTS` SQL (`store.ts:39-50`).
2. Brief (a) treats TLS-vs-network separation as today's behavior. The category `tls_error` exists (`shared/types/errors.ts:4`) with UI text (`shared/errors/format.ts:10,31`), but no runtime path emits it: every transport throw, cert errors included, becomes `endpoint_unreachable` (`electron/services/http/provider-http.ts:125-135`); the code table `toErrorCategory` (`shared/errors/mapper.ts:60-102`) is referenced only by `tests/unit/shared/error-mapper.test.ts`. The `allowSelfSignedTls` setting skips verification instead of classifying (`electron/providers/libretranslate/http-client.ts:66-72`).
3. Brief (g) assumes `translation:cancel` stops the request. It does not: the `AbortController` signal is never wired into the adapter or HTTP kernel (grep of `abortSignal` across `electron` shows only the three http files; the adapter factory receives no signal, `electron/services/translation/handlers.ts:92-101`). Cancel discards results only (`electron/services/translation/orchestrator.ts:41-66`).
4. Brief (f) names a keyring feature `apple-native`: keyring 4.2.0 has no such feature; macOS support arrives via the `v1` preset pulling `apple-native-keyring-store/keychain` (crates.io feature list). The sync/async Linux choice is `zbus-secret-service-keyring-store` (default in `v1`) vs `dbus-secret-service-keyring-store`, with the same synchronous v1 API over both.
5. Brief (h) is accurate about the repo facts; the missing piece is that Electron prefers `productName` only if it sits in the app's `package.json`, and this repo's package.json has none - see (h) and open question 1.

## Open questions for the owner

1. Which userData directory is canonical for ADR-005: `opentranslate-desktop` (Electron's `name` fallback, both dev and packaged if electron-builder does not inject `productName`) or `OpenTranslate Desktop` (what docs/architecture.md:254-256 claims)? Confirm by inspecting one packaged bundle's `app.asar/package.json`; then hardcode the chosen string per platform shell.
2. Cancellation parity: keep "result discarded, provider request completes" (matches the oracle today), or adopt true network cancellation and re-baseline the provider-request comparison?
3. `secrets:test` must return `lastUpdated` (`electron/services/settings/handlers.ts:86-90`). Store it where: second keyring item, keyring attributes, or a small metadata JSON next to settings?
4. Contract harness: is the provider-request `body` comparison for `/translate_file` multipart done structurally (fields + file bytes) or byte-wise? Byte-wise cannot pass across undici vs reqwest boundaries.
5. `tls_error`: keep the category permanently dead (parity), or schedule a follow-up that classifies cert failures in both stacks?
6. Google auth: confirm the hand-rolled JWT-bearer (jsonwebtoken + reqwest) over `gcp_auth`, accepting that token-refresh edge behavior is then core-owned.
7. Token-refresh margin: google-auth-library's expiry margin was not verified today; pick a Rust refresh-ahead (or none) and pin it in the harness before comparing `Authorization` headers timing-wise.
