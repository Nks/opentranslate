# Security Model

OpenTranslate Desktop's native stack keeps the old app's product invariants -
keystore credentials never reach a UI, no telemetry, clipboard only on an
explicit gesture, every input validated - and enforces them with different
mechanics: one Rust core owns the sensitive work, the native apps only present
it. There is no open exception: no key value sits in `settings.json` and none
is served to the UI in the settings snapshot (gap G-9 closed,
`docs/threat-model.md`).

---

## 1. Trust picture

```
 UI process (macOS Swift app / Linux GTK app)
   renders, collects input, owns window chrome, OS dialogs, clipboard, keys
        |
        |  typed calls: UniFFI CoreObject (macOS) / direct Rust (Linux)
        |  values: typed records, JSON strings parsed at the boundary,
        |  errors: the closed CoreError category set
        v
 opentranslate-core (in-process)
   settings · secrets · history · providers · documents · quick translate
     |            |             |
     | HTTPS      | keystore    | data directory
     v            v             v
 Google /     keyring crate   settings.json · secrets.json(metadata only)
 LibreTranslate  (macOS        · history.db   (all writes private 0600
 (rustls, fixed  Keychain /    atomic writers)
  Google host;   freedesktop
  user LT        Secret
  endpoint)      Service)
```

The UI and the core run in the same OS process as the signed-in user: there is
no sandbox split to defend anymore (see section 8). What the boundary still
guarantees is data shape and information direction: the FFI surface is typed,
every value is validated at the boundary or inside the core, and no API can
return a keystore secret; `settings_get` returns provider settings with no key
field, so no key value crosses in either direction (gap G-9 closed,
`docs/threat-model.md`). Code that executes with the user's own privileges is
outside the threat model, as it was before.

---

## 2. Credential storage

- Keys saved through `secrets_set` live only in the OS keystore through the
  keyring crate's v1 API, service name `opentranslate-desktop`, one generic
  entry per provider id (`rust/app/src/secrets/keyring_store.rs`): macOS
  Keychain, freedesktop Secret Service on Linux. The only way a key value
  enters the core is `secrets_set`; a settings patch that carries an `apiKey`
  value for a provider is rejected with a message naming the key field
  (`rust/app/src/settings/slices.rs`). The provider settings records hold no
  key field, so no key is ever persisted to `settings.json` or returned in
  the settings snapshot: gap G-9 closed in `docs/threat-model.md`.
- The keystore vault's public trait exposes `set`, `test`, `delete`,
  `is_available` only. Its plaintext read (`read_secret`) is crate-private and
  used solely by the provider adapters at request time. No keystore get-secret
  operation exists on any boundary, FFI included, and there will not be one.
  No path carries a key value to a UI at all: the settings snapshot has no
  key field to serialize (gap G-9 closed in `docs/threat-model.md`).
- `secrets.json` in the data directory holds metadata (`lastUpdated`) only.
  Old encrypted blobs from the previous app's encrypted storage are read as
  absent and never decrypted; the user enters the key once. Corrupt metadata
  is quarantined and rebuilt, which is safe because no key bytes live there.
- Provider ids crossing the boundary must name a registered provider
  (`Unknown provider: <id>` otherwise, `rust/app/src/secrets/service.rs`).
- Saving an empty key deletes the stored entry (owner decision S21).
- No system keystore: the vault is ephemeral (memory for this run only,
  nothing written), `secrets_set` answers `ephemeral: true`, and both settings
  screens show the inline note "The key is kept only until you quit, because
  no system keychain was found." Nothing is silently downgraded.
- Debug output cannot print a secret: every type that can carry one prints the
  `<redacted>` placeholder (`rust/app/src/types/secrets.rs`,
  `rust/ffi/src/records.rs`, `rust/app/src/secrets/vault.rs`), and keyring
  errors whose display would embed raw bytes are reduced to a fixed base
  sentence (`keyring_store.rs`).
- A macOS Keychain lookup for presence reads the item's password because the
  keystore backend in use has no attribute-only query; the read is not logged
  anywhere (a recorded limitation, not a leak path).

---

## 3. Data files and permissions

All in `$XDG_CONFIG_HOME/opentranslate-desktop` on Linux (falling back to
`~/.config/opentranslate-desktop`) and `~/Library/Application
Support/opentranslate-desktop` on macOS.

| File | Contents | How it is written |
|---|---|---|
| `settings.json` | app + provider settings; the provider settings records carry no key field: a patch carrying `apiKey` is rejected, and a legacy inline `apiKey` left by the earlier app is ignored on load and removed from the file at startup (gap G-9 closed in `docs/threat-model.md`); a sweep that cannot write leaves the file as it is and the store writable, and the next save drops the key; keystore secrets never live here | `write_private` in `rust/app/src/data_file.rs`: temp file created `O_CREAT|O_EXCL` with mode 0600, data written, `fsync`, rename over the target; unreadable file => read-only mode with a visible reason and the user's file untouched; unparseable file => quarantine rename `settings.json.corrupted-<stamp>` (collision-free suffix loop) then defaults |
| `secrets.json` | per-provider `lastUpdated` metadata only | same atomic private writer (`rust/app/src/secrets/metadata.rs`) |
| `history.db` (+ `-wal`, `-shm`) | successful translations while history is enabled | `HistoryStore::open` makes the data folder owner-only and `ensure_private_file` in `rust/app/src/data_file.rs` pre-creates the file 0600 before rusqlite opens it: an existing file is tightened only while it carries group or other bits, and a symlink or non-regular file at the path is refused with a reported error; SQLite then creates `-wal` and `-shm` with the main file's exact permissions, ignoring the umask (`robust_open` and `findCreateFileMode` in the bundled SQLite); every path where the core creates the data folder goes through `ensure_private_dir` (settings save, secrets metadata save, history database open): created 0700, an existing folder tightened only while it carries group or other bits; a failed permission change is a typed error, never a silent ignore (gap G-6 closed) |

Translation content therefore rests in exactly two places: transiently
in-process, and in `history.db` while the user keeps history enabled. The
settings write-block mode refuses to save (never overwrites) when the file on
disk cannot be read or belongs to a newer version (owner decision S21).

---

## 4. Network boundary

- Outbound translation traffic is HTTPS through one reqwest kernel per
  adapter (`rust/app/src/http/provider.rs`): rustls with normal strict
  validation, `redirect::Policy::none()` (any redirect is an error, so a
  request body carrying an API key is never replayed to another host), and
  `no_proxy()` (proxy environment variables cannot silently insert a middleman;
  the Google service-account token request takes no proxy either).
- Google's API host and OAuth token host are production constants
  (`https://translation.googleapis.com/language/translate/v2`,
  `https://oauth2.googleapis.com/token`); no setting, patch field or exported
  function can point Google traffic elsewhere. The service-account private key
  signs a JWT assertion used only against that token host; the bearer token is
  in-memory and short-lived.
- The LibreTranslate endpoint is a user setting and is validated on write: it
  must parse, use http or https, carry no userinfo, no query, no fragment
  (`rust/app/src/settings/url.rs`). The optional API key is sent as a
  form-body field (never in a URL), appended last (`http_client.rs`).
- The self-signed TLS option, when the user turns it on, calls
  `danger_accept_invalid_certs` for that adapter's client: a deliberate,
  visible weakening for private LAN deployments. Without it, a certificate
  failure fails the request, and every transport failure, cert problems
  included, is reported as `endpoint_unreachable`: the `network_unavailable`
  and `tls_error` categories exist on the shared error surface but no provider
  path emits them today (a carried-over recorded difference).
- Downloads of a provider-returned `translatedFileUrl` are origin-locked to
  the configured endpoint (same scheme, host, port), sent with no API key and
  no auth header, and refused for any other protocol.
- There is no other egress: no telemetry, no update pings, no crash reporting,
  no font or asset downloads in the apps.

---

## 5. Input checked at the FFI boundary

The UI is not an adversary the core defends against with a sandbox, but it is
a boundary that must not smuggle malformed data into files, keystores,
filesystem calls or the network:

- Records are typed on both sides; free-form JSON crosses only as explicit
  strings (settings patch, provider slices) and is parsed by serde at the
  boundary (`rust/ffi/src/convert/mod.rs`), rejecting malformed text with a
  labeled error.
- Settings values are validated field by field before merge: whole-number
  milliseconds, bounded enums, platform-aware accelerator grammar, endpoint
  shape, per-provider slices checked against the provider's own field rules;
  a patch for an unregistered provider is refused.
- History paging numbers must be whole `u32` values at the boundary
  (`rust/ffi/src/convert/history.rs`); SQL is statement-parameter bound
  throughout, and the search pattern escapes LIKE wildcards
  (`rust/app/src/history/store.rs`).
- Document payloads are checked before use: path non-empty, bounded in UTF-16
  units, no NUL; language codes must match the tag shape, so an output name
  can never carry a separator (`rust/app/src/core/document_payload.rs`).
  A translate may reference only the path registered by the last pick, bound
  to the adapter instance that validated it.
- Filesystem screening of any picked path happens in the core, not the UI:
  network-shaped paths (`//`) rejected before any filesystem call, absolute
  required, `canonicalize`, open `O_NOFOLLOW | O_NONBLOCK`, opened-handle
  dev+inode must equal an `lstat` of the real path and that path must not be a
  symlink, regular non-empty file, 50 MiB cap read through the same handle
  (`rust/app/src/documents/screening.rs`).
- Secrets requests are validated as provider id plus string, and the id must
  name a registered provider.

---

## 6. Clipboard and global key observation

- The clipboard is read only after an explicit quick-translate gesture: the
  double-press chord (or the tray menu entry). Never at startup, never on a
  timer, never on a single copy. The read goes through the foreign `Clipboard`
  trait, the text is trimmed, and if it is empty nothing is emitted; the text
  is never stored by the core and never logged.
- macOS: the chord needs the Accessibility permission (`NSEvent` global
  monitor). The permission alert appears at most once; afterwards the state
  and the System Settings action live in Settings (owner rule R20). Key
  auto-repeat is filtered before the core sees a press.
- Linux: the chord observes keys through the X11 RECORD extension and is
  offered only where it can work; on Wayland (and on X servers without
  RECORD) the shortcut is visibly unavailable with its reason, never silently
  half-working.
- Key events are matched against the configured chord and discarded; nothing
  is recorded.

---

## 7. Logs and error hygiene

- The core and the FFI crate contain no logger and write nothing to stdout or
  stderr. The GTK shell's own failure lines are a fixed handful of messages
  that carry an error category id or a startup cause, not payloads
  (`rust/linux/src/app.rs`).
- Provider and OS detail that does reach an error message is controlled: reqwest
  errors are converted with `without_url()` so a URL that could carry a
  `?key=` parameter never enters the text, provider body text in error
  messages is truncated to 200 characters (`truncate_provider_detail`), keyring
  blob-carrying errors collapse to their base sentence, and document errors
  quote fixed sentences naming no path.
- Redaction is pinned by tests: the http key-leak suites in
  `rust/app/src/http/tests_key_leak.rs` and
  `rust/app/src/providers/google/key_leak_tests.rs` would fail if a request
  URL or body text could surface a key; `rust/ffi/tests/secrets_debug_redaction.rs`
  pins the Debug redaction.
- The old main-process logger with its redaction list is gone because there is
  no logger: translation content and secrets have no path to a log line.

---

## 8. What the old boundaries became

The renderer sandbox (`contextIsolation`, `nodeIntegration: false`, OS
sandbox), the preload channel allowlist, the CSP and DevTools lockdown left
with the web frontend, and no equivalent is needed: the shipped apps contain
no HTML, no JavaScript and no remote content, so there is no untrusted page to
isolate (owner rules R10, R25). macOS quarantine stays:
`LSFileQuarantineEnabled` is set in `macos/OpenTranslate/Info.plist`, so files
the app creates, translated documents included, carry the system quarantine
flag. The old Windows-only Mark-of-the-Web stream died with the Windows target.

---

## 9. Supply chain (cargo side)

- One cargo workspace with a committed `rust/Cargo.lock`; every packaging
  entry point (`macos/Scripts/build-core.sh`, the Linux scripts sharing
  `rust/packaging/linux/linux-package-common.sh`) invokes cargo with
  `--locked`, and the notices generators enumerate the graph with
  `cargo tree --locked`, so a shipped tree cannot drift from the lock.
- Dependabot keeps it fresh with a cooldown: weekly cargo updates for
  `rust/` and weekly GitHub Actions updates, each with a 7-day cooldown,
  targeting `develop` (`.github/dependabot.yml`).
- `.github/workflows/security-scan.yml` runs on pushes, PRs and weekly: a
  Trivy filesystem scan (vulnerabilities, misconfigurations, secrets; CRITICAL
  and HIGH, development dependencies included, unfixed advisories ignored)
  with SARIF upload, and gitleaks over the full history with the repo
  allow-list in `.gitleaks.toml`.
- CI compiles the shipped stack on the oldest supported environment
  (ubuntu-22.04, the GTK 4.6 / libadwaita 1.1 floor) and checks that no higher
  library feature enters the dependency graph.
- Workflow hygiene is machine-checked: `.github/scripts/check-workflows.sh`
  requires every action pinned to a full commit SHA, every job to carry a
  timeout, and no expression interpolation inside shell `run:` blocks;
  workflows run with `permissions: contents: read` by default and grant more
  only per job.
- The Rust floor itself: `unsafe_code = "forbid"` and clippy `all` +
  `pedantic` at `-D warnings` across the workspace (`rust/Cargo.toml`).
- Not yet in place, stated honestly: no cargo-advisory or cargo-deny gate runs
  (no such configuration exists in the workspace), so Rust crate advisories are
  caught by Trivy's filesystem scan and Dependabot, not by a dedicated
  `cargo audit` job.
- Releases: installers are produced only by `.github/workflows/package.yml`
  (Linux scripts in `rust/packaging/linux/`, macOS script
  `macos/Scripts/build-dmg.sh`), each shipping a third-party notices file
  generated from the locked graph; the publish job
  (`.github/workflows/release.yml`) requires a `v*` tag matching the workspace
  version, refuses to modify a published release, writes `SHA256SUMS.txt` and
  attests build provenance for every installer, verifiable with
  `gh attestation verify`.

---

## 10. Privacy

| Concern | Policy |
|---|---|
| Translation content | never logged; persisted only in local history while enabled; document bytes are passed to the provider the user selected and written back unchanged beside the source |
| Clipboard | read only after the explicit chord or tray gesture (section 6) |
| Telemetry | none: no analytics, no pings, no crash reporting |
| History | local sqlite, retention modes and clear, can be disabled |
| Credentials | keys saved through `secrets_set` stay in the OS keystore and never cross toward a UI; no inline settings key exists anymore: a patch carrying `apiKey` is rejected, a legacy plain-text value is ignored on load and removed at startup, and Google reads its key only through the keystore reader (gap G-9 closed in `docs/threat-model.md`) |

---

## Reporting Vulnerabilities

Report via [GitHub Issues](https://github.com/Nks/opentranslate/issues) with
the **security** label.
