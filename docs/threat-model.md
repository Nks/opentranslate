# Threat Model - OpenTranslate Desktop (native stack)

_Stride classification per Microsoft SDL, redrawn for the native stack: the
Rust core with the Swift and GTK apps._

Scope: the two native desktop apps only. No server, no telemetry, no sync, no
web content. Active adversaries considered: (a) malicious or broken provider
response, (b) network attacker on the path to a provider, (c) local tampering
with the user's data files by another program of the same user or by a future
bug, (d) the arbitrary LibreTranslate operator the user points the app at,
(e) supply-chain compromise of a dependency or an installer.

Out of scope: kernel or OS compromise, hardware attacks, physical access with
admin, attacks on Google Cloud itself, and any code already running as the
user - both apps are single-process: the UI and the core share one address
space and one user identity, so the old split between a privileged process and
a sandboxed page no longer exists to defend (section 2 preamble).

---

## 1. Assets

| ID | Asset | Confidentiality | Integrity | Availability |
|----|-------|-----------------|-----------|--------------|
| A-1 | Google service-account JSON file (path in settings, file on disk; core reads it bounded and validates shape, contents never persisted) | High | High | Medium |
| A-2 | Provider API keys: keystore entries under service `opentranslate-desktop` only; no inline settings key exists anymore (gap G-9 closed); `secrets.json` holds `lastUpdated` only | High | High | Low |
| A-3 | Provider settings: LibreTranslate endpoint URL, `allowSelfSignedTls` flag, edition/project fields | Medium | High | Low |
| A-4 | Translation content: editor text, in-flight bodies, quick-translate clipboard text (transient, in-process) | Medium (user-defined) | Low | Low |
| A-5 | Translation history (`history.db` plus WAL sidecars) | Medium | Medium | Low |
| A-6 | Settings JSON (`settings.json`); it carries no key material - the provider settings records have no key field and a legacy inline `apiKey` is removed from the file at startup (gap G-9 closed) - and it still names credential file paths and endpoints, so its confidentiality is High | High | High | Medium |
| A-7 | The app binaries: executable plus the embedded core static library | High | High | Medium |
| A-8 | User's filesystem outside the data directory (picked document, written `*.translated.*`, picked credentials file) | High | High | Low |
| A-9 | The global key-observation channel (macOS Accessibility monitor; Linux X11 RECORD client) | Medium | Medium | Low |
| A-10 | OAuth2 bearer access tokens (transient, in-memory in the core) | High | High | Low |
| A-11 | Clipboard contents at the moment of the quick-translate gesture | High | Low | Low |

---

## 2. Trust Boundaries

The renderer/preload/IPC boundaries of the old model are gone with their
subjects: there is no web renderer, no preload bridge, no channel registry, no
key observer library of the old app, and no CSP. They are not "covered by
something stronger"; the attack surface they guarded simply no longer exists.
The boundaries that remain:

| # | Boundary | Direction | Mechanism | Trust delta |
|---|----------|-----------|-----------|-------------|
| TB-1 | User ↔ UI | input | keyboard, drag-drop, toolbar, recorder, native dialogs | human → UI code (same process) |
| TB-2 | UI ↔ core | calls | macOS: UniFFI records/enums over the C ABI (`rust/ffi`); Linux: direct typed Rust calls; every value validated at the boundary or inside the core | UI code → core code, shape-checked, keystore secrets never flow out, and the `settings_get` snapshot carries no key field at all (gap G-9 closed) |
| TB-3 | Core ↔ OS keystore | syscalls/API | keyring crate v1 (`rust/app/src/secrets/keyring_store.rs`) → Keychain / Secret Service | core → OS user secrets |
| TB-4 | Core ↔ data directory | I/O | `write_private` 0600 atomic writes, quarantine renames (`rust/app/src/data_file.rs`), rusqlite for `history.db` | core → OS user filesystem |
| TB-5 | Core ↔ user-chosen paths | I/O | screening before open (`rust/app/src/documents/screening.rs`), bounded credentials read (`rust/app/src/settings/pick_file.rs`), symlink-replacing atomic output write | core → arbitrary path in the user's home |
| TB-6 | Core ↔ network | HTTPS | reqwest/rustls to the fixed Google host or the validated LibreTranslate endpoint (`rust/app/src/http/provider.rs`) | core → public/private network |
| TB-7 | App ↔ OS desktop services | API | `Clipboard` trait on chord only, key monitors (NSEvent / X11 RECORD), StatusNotifier tray over D-Bus, reveal via Finder / file manager | apps → OS desktop services |
| TB-8 | Provider operator ↔ core | data | response bodies from Google (semi-trusted) or any LibreTranslate deployment the user configured (untrusted) | provider → core parsing |

Invariant: everything a UI wants from a provider crosses TB-2 then TB-6; a UI
holds no HTTP client and no keystore credential handle of its own, and no key
value reaches it through settings at all (gap G-9 closed).

---

## 3. STRIDE Threats

Stable IDs: `T-S-NN` Spoofing, `T-T-NN` Tampering, `T-R-NN` Repudiation,
`T-I-NN` Information disclosure, `T-D-NN` Denial of service,
`T-E-NN` Elevation of privilege.

### 3.1 Spoofing (S)

| ID | Threat | Mitigations | Residual |
|----|--------|-------------|----------|
| T-S-01 | Attacker tricks a user into installing a tampered installer | Release pipeline: tag must equal the workspace version, installers built only by the package workflow, `SHA256SUMS.txt` plus build provenance attestation on the GitHub release (`gh attestation verify`) | macOS builds are ad-hoc signed only: no Developer ID, no hardened runtime, no notarization, so Gatekeeper shows a warning and provenance is the verification path (gap G-1) |
| T-S-02 | DNS/TLS MITM impersonates `translation.googleapis.com` or the token endpoint to steal the bearer token or API key | Strict rustls validation, `no_proxy()` so proxy variables cannot insert a middleman, both Google URLs fixed constants in the core, short-lived bearer | No certificate pinning; a compromised CA or a rogue-but-valid cert still reads traffic (gap G-2) |
| T-S-03 | Attacker-controlled LibreTranslate endpoint harvests the API key and pasted text | Endpoint validated as http(s) with no userinfo/query/fragment before save; key sent in the form body only, to that endpoint; endpoint changes only via the user's own Settings | The endpoint is the user's choice by design; with `allowSelfSignedTls` on, MITM inside that network is trivial - a visible, deliberate weakening |
| T-S-04 | Foreign process registers a second instance or hijacks a URL handoff to drive the app | Both apps are plain single-instance desktop apps without URL schemes; nothing parses argv as commands | A process of the same user can send UI input as if it were the user (out of scope) |
| T-S-05 | Forged gesture: a background tool emits double-press key events to make the app read the clipboard and translate it | The chord must match the configured accelerator including modifiers, within the 500 ms window; the first press is never suppressed | Any app that can synthesize the user's keystrokes already owns the session (out of scope); rapid legitimate double-copies can still fire the chord |
| T-S-06 | Attacker swaps the service-account JSON file on disk so future calls use their identity | The file is read fresh per request path, size-capped and shape-validated (missing keys reported); path only ever set by the user's own picker | Whoever can write the user's file can already swap the identity; integrity rests on OS file permissions (same as the picked path of A-1) |

### 3.2 Tampering (T)

| ID | Threat | Mitigations | Residual |
|----|--------|-------------|----------|
| T-T-01 | On-disk tamper of `settings.json` to repoint the LibreTranslate endpoint or flip `allowSelfSignedTls` | Load validates every field natively (endpoint shape, enums, accelerators); unparseable file is quarantined (`settings.json.corrupted-<stamp>`) and defaults served; unreadable file => settings go read-only and the file is never overwritten (owner decision S21); a newer `schemaVersion` is read but never written back | A schema-valid but malicious endpoint passes: the endpoint is a user value by design, and the app shows no warning when the file changed outside it; a same-user process writes whatever it likes (out of scope) |
| T-T-02 | On-disk tamper of `history.db` to inject or alter rows | Parameter-bound statements only; rows are displayed as stored, never re-parsed as commands | History is user data; integrity is OS file permissions (G-6 closed: the core creates `history.db` 0600 before SQLite opens it, tightens an existing file only while it carries group or other bits, refuses a symlink or non-regular file at the path, and SQLite creates `-wal`/`-shm` with the main file's mode) |
| T-T-03 | Malformed patch crossing the FFI (wrong types, huge numbers, unregistered provider) | Typed records; patch JSON parsed by serde; whole-number checks for millisecond fields; `limit`/`offset` bounded to `u32` at the boundary (`rust/ffi/src/convert/history.rs`); unknown provider slice refused; provider ids for secrets checked against the registry | Settings keep unknown app fields verbatim for round-trip fidelity; they are inert data, not behavior |
| T-T-04 | Malicious provider response injects markup or commands | Output is lifted into typed records and shown in native text controls; no HTML engine, no script host exists in either app | None in-app; lone surrogates become U+FFFD (accepted difference) |
| T-T-05 | Document output written outside the intended place via crafted names | Translate accepts only the last allowlisted pick; language codes must match the tag shape before entering the output name; source path is canonicalized and opened `O_NOFOLLOW` with dev+inode identity check; output goes to a `create_new` `.partial` file, fsynced, then renamed - a symlink at the target is replaced, never followed; errors carry fixed sentences, no paths | No allowlist of writable roots: the output lands beside the real path of the picked file and replaces an existing translated file of the same name (gap G-3) |
| T-T-06 | SQL injection via history search box | All statements parameter-bound; the LIKE pattern escapes `%`, `_` and the escape character itself (`search_pattern` in `rust/app/src/history/store.rs`) - a deliberate fix over the old app | None known |
| T-T-07 | Swap of one provider's key into another's slot in the keystore | Entries are keyed by (service `opentranslate-desktop`, provider id); `secrets.json` carries no key bytes to swap | No cryptographic binding of entry to consumer; detection only when a call fails auth (same posture as the old model) |
| T-T-08 | Stale translation result overwriting a newer one | Monotonic sequence plus aborted flag in the core (`rust/app/src/core/translation.rs`); superseded results resolve `None` | `translation:cancel`-equivalent is bookkeeping only; the provider still completes the abandoned request server-side (recorded difference) |

### 3.3 Repudiation (R)

| ID | Threat | Mitigations | Residual |
|----|--------|-------------|----------|
| T-R-01 | User claims they did not send specific text to a provider | History records source, translation, languages, provider, timestamp when enabled | History is opt-out; quick-translate flows with history off leave no record |
| T-R-02 | User claims they did not store a credential | `lastUpdated` timestamp per provider in `secrets.json`; storing an empty key deletes the entry (S21) | No audit log; sets overwrite the previous timestamp |
| T-R-03 | Provider operator denies serving a specific response | None by design: no request/response capture, no durable logs | Acceptable; a durable log would violate the content-logging rule |
| T-R-04 | Translated document with no record of source bytes | Provider bytes are saved unmodified beside the source | Stateless by design |
| T-R-05 | Settings quarantine erasing a tamper trace | Quarantine renames to a collision-free `*.corrupted-<stamp>[-n]` name (`set_aside` in `rust/app/src/data_file.rs`) and the damaged bytes are kept | If the rename itself fails the store reports it and refuses to write; a second copy of the trace is not kept |

### 3.4 Information Disclosure (I)

| ID | Threat | Mitigations | Residual |
|----|--------|-------------|----------|
| T-I-01 | UI (or anything on the FFI) reading a stored secret back | No keystore get-secret operation exists: the plaintext read is crate-private (`read_secret`) and the FFI exposes `secrets_set`/`secrets_test` (presence plus `lastUpdated`) only | No settings-side bypass remains: the provider settings records have no key field (`rust/app/src/types/settings.rs`), a patch carrying `apiKey` is rejected (`rust/app/src/settings/slices.rs`), a legacy plain-text value is ignored on load and removed from the settings file at startup, and Google reads its key only through the keystore reader (`rust/app/src/providers/google/client.rs`) (gap G-9 closed); the keystore path stays an architectural invariant with regression tests (`rust/ffi/tests/secrets_debug_redaction.rs`) |
| T-I-02 | Logs leaking secrets or content | The core and FFI crates contain no logger at all; the GTK shell's stderr lines carry fixed prefixes and category ids; nothing writes translation content anywhere but history | A future logger would need a redaction policy from day one; today the protection is "no writer exists" |
| T-I-03 | Secrets held without OS encryption while the user believes they are stored | Ephemeral mode is announced: `secrets_set` answers `ephemeral: true` and both Settings screens show the key-lasts-until-quit note under the field (S21) | The note appears after the first save attempt in this run, not as a startup badge |
| T-I-04 | Service-account JSON bytes surfacing via an error | Pick validation answers fixed labels (`too-large`, `not-a-file`, `permission-denied`, `unreadable`, JSON-shape messages); auth failures wrap causes as `google: ...` sentences without the file contents | A library error whose own text embedded file contents would propagate its message - mitigated by the app owning every read path |
| T-I-05 | Translation content in logs or crash files | No logging of payloads; panics are contained by the FFI into internal errors whose text is the JoinError summary | A core panic message could name the task, never a payload |
| T-I-06 | API key visible in URLs or proxies | LibreTranslate key goes in the form body, appended last; Google key mode's `?key=` goes only to the fixed Google host; reqwest errors are rebuilt with `without_url()` so URLs never enter message text (`rust/app/src/http/tests_key_leak.rs` pins it); redirects are never followed | An honest intermediary logging request bodies still sees the key - the user's endpoint choice |
| T-I-07 | Bearer token replayed or leaked across providers | Token held only by the Google client, sent only to the fixed API host; other adapters have no path to it | No explicit zeroization; lives until the adapter is replaced |
| T-I-08 | Screen capture of sensitive history | Out of app scope on both platforms | No content-protection toggle exists in either native app yet (gap G-5; the old model carried the same note) |
| T-I-09 | Malicious provider returning a redirect or cross-origin `translatedFileUrl` to exfiltrate the key or reach internal hosts | Redirects are errors (`Policy::none()`), so a multipart upload with key is never replayed; the download is origin-locked to the endpoint origin, unauthenticated, protocol-checked http(s) (`rust/app/src/http/download.rs`); selection is bound to the adapter instance that validated it, so a settings change invalidates a pending pick | A key already sent to a chosen endpoint is disclosed to that endpoint by design |

### 3.5 Denial of Service (D)

| ID | Threat | Mitigations | Residual |
|----|--------|-------------|----------|
| T-D-01 | Translate flood from a buggy or scripted UI | UI debounce before the core is ever asked; latest-wins supersedes in-flight calls; each call occupies one task on the shared core runtime | No rate limit at the boundary: a hostile same-user driver can spin requests (out of scope), and superseded calls still consume provider quota server-side |
| T-D-02 | Provider returns a gigantic response | Caps after decompression: JSON 1 MiB, error bodies 64 KiB (then dropped), downloads by `Content-Length` and streaming counter at 100 MiB, uploads at 50 MiB; timeouts per request, documents floored at 5 minutes | A slow-drip provider occupies a request up to its timeout |
| T-D-03 | Settings file bloated by unknown per-provider fields | Provider slices validated against the registry; unknown providers refused; `targetHistory` merge dedupes and caps at 5 | Save keeps unknown app-level fields verbatim (round-trip rule); they are inert and bounded by parse |
| T-D-04 | History fills the disk | Retention modes (forever / 30 days / 100 entries) pruned on every insert; clear and disable offered | "Forever" is user-chosen worst case; no disk watermark warning |
| T-D-05 | Repeated chords piling up clipboard reads | One spawned read per fired chord with the fixed 100 ms delay; reads are bounded by the 2 s timeout on Linux; empty clipboard emits nothing | Overlapping chords overlap reads (same posture as the old app) |
| T-D-06 | Long document translation blocking the user | Document calls run on the core's tokio runtime (`spawn_core` in `rust/ffi/src/runtime.rs`), never on the UI thread; only their file I/O steps move to the blocking pool (`run_on_blocking` in `rust/app/src/core/blocking.rs`); result is single-shot | No cancel path for documents today (gap G-4) |
| T-D-07 | History table pumped by scripted `add` calls | Add is a no-op while history is disabled; every add prunes; inserts are cheap parameterized rows | When enabled, insert rate is bounded only by sqlite throughput - the same-user driver case again |
| T-D-08 | Keystore unavailable storm | Availability is probed once at construction (keyring `store_status`), then the vault is statically ephemeral; presence checks on macOS perform a fetch (the backend has no attribute-only lookup) and a locked collection surfaces as an internal error text without bytes | A locked Keychain surfaces per-attempt errors in the UI rather than one clear state |

### 3.6 Elevation of Privilege (E)

| ID | Threat | Mitigations | Residual |
|----|--------|-------------|----------|
| T-E-01 | Guest page or script escaping a sandbox to reach the core | Not applicable: no web content, no script host ships in either app (owner rules R10, R25); the old renderer sandbox boundary died with its subject | The remaining escalation is the OS user boundary itself - out of scope |
| T-E-02 | Dependency or build system spawning children / writing outside the lanes during app runs | The core and FFI crates spawn no processes; the scenario runner starts its own Xvfb, private dbus, fake provider and app, each in a supervised process group it stops on teardown; packaging scripts run only at build time | Release macOS/CI runners execute repository scripts by convention - standard supply-chain trust, same as the old model |
| T-E-03 | Whole-session keylogging via the quick-translate key path | macOS needs an explicit Accessibility grant, the alert appears at most once and the state lives in Settings (owner rule R20); Linux uses the X11 RECORD extension only on X11 sessions and the row names the reason elsewhere (Wayland: unavailable); presses are matched and dropped, nothing recorded | While active the observers see all key events, like the old observer did; the capability is narrower on Wayland (absent) than on X11 |
| T-E-04 | Picked symlink silently uploading a different file | `canonicalize` then open `O_NOFOLLOW` then dev+inode match against `lstat`, and the read uses that same handle; network-shaped paths refused before any filesystem call | A symlink the user picked is followed to its target by design (realpath semantics, unchanged from the old model) |
| T-E-05 | A callback from the core deadlocking or re-entering the core from UI code | `CoreEvents` fire while the core holds its settings write-order lock (`rust/app/src/core/settings.rs`); the callback contract forbids re-entering `settings_update`/`settings_reset` from a callback, the macOS sink forwards every event to the main actor asynchronously, and the Linux sink touches only the chord and tray locks that have no path back to the settings lock | A future UI that ignores the contract can deadlock; the rule is documentation plus review, not an enforced type |
| T-E-06 | Shipping test-only capability inside a production app (in-memory vault, override constructors) | The `test-vault` constructor sits behind a cargo feature no shipped artifact enables; the UI-test build is a separate bundle id requiring the `OPENTRANSLATE_DATA_DIR` override (`macos/OpenTranslate/Bridge/CoreHost.swift`); package builds compile single packages, never the whole workspace; CI additionally audits the shipped binaries: the `macos` jobs of `.github/workflows/ci.yml` and `.github/workflows/package.yml` fail when `nm` finds the `uniffi_opentranslate_ffi_fn_constructor_coreobject_new_with_test_vault` symbol in the Release app executable or the production static library (gap G-7 closed) | Build discipline plus a CI symbol check; the audit covers the named symbol, not an exhaustive feature-flag dump |

---

## 4. Residual Gaps & Proposed Backlog

Proposed IDs only - this task edits no tracking file.

| Proposed ID | Gap | Linked threats | Effort |
|-------------|-----|----------------|--------|
| G-1 | macOS releases are ad-hoc signed: pursue Developer ID plus notarization once a signing identity exists; keep provenance as interim proof | T-S-01 | M |
| G-2 | No certificate pinning for the Google endpoints | T-S-02 | M |
| G-3 | Document service: no writable-root allowlist around the picked file's directory | T-T-05 | M |
| G-4 | No cancel path for an in-flight document translation | T-D-06 | M |
| G-5 | No screen-capture protection option for history/quick-translate text | T-I-08 | M |
| G-6 | Closed: every path where the core creates the data folder (settings save, secrets metadata save, history database open) goes through `ensure_private_dir` in `rust/app/src/data_file.rs`: the folder is created 0700 and an existing one is tightened only while it carries group or other bits; `history.db` is pre-created 0600 before SQLite opens it, an existing file is tightened only while wider, and a symlink or non-regular file at that path is refused with a reported error (`ensure_private_file`); SQLite gives `-wal` and `-shm` the main file's exact permissions, ignoring the umask; a failed permission change is a typed error, never a silent ignore; a first run creates the folder, so history works from the start | T-T-02 | S |
| G-7 | Closed: CI asserts the shipped macOS binaries lack the `test-vault` constructor symbol - the `macos` jobs of `.github/workflows/ci.yml` and `.github/workflows/package.yml` run `nm` on the Release app executable and the production `libopentranslate_ffi.a` and fail on a hit or a missing artifact | T-E-06 | S |
| G-8 | Ephemeral-vault note appears only after a save attempt; a startup-visible state for "no keystore" would report it honestly earlier | T-I-03 | S |
| G-9 | Closed: `api_key` is removed from `GoogleSettings` and `LibreSettings` (`rust/app/src/types/settings.rs`); a settings patch carrying `apiKey` is rejected with a message pointing at the key field, which is the secret's real home (`rust/app/src/settings/slices.rs`); a legacy inline value is ignored on load and removed from the file at startup: a readable, writable settings file carrying one is rewritten once without the key through `write_private` (`rust/app/src/settings/legacy_key.rs`); a newer-version file is left untouched; Google's API-key mode builds its key solely from the keystore reader, the `inline_key` fallback is gone (`rust/app/src/providers/google/client.rs`) | T-I-01 | M |

---

## 5. Cross-check vs carried-over security statements

| Rule (source) | Statement | Code anchor | Threats covered | Known residual |
|---------------|-----------|-------------|-----------------|----------------|
| ADR-010 (`rust/DECISIONS.md`) + `rust/CONTRACT.md` section 1 | No keystore secret crosses to a UI on any boundary | `rust/app/src/secrets/store.rs` trait, `rust/ffi/src/object.rs` | T-I-01 | - |
| ADR-010 | Logs redact secrets and content by default | structurally: no logger exists; redaction impls | T-I-02 | policy needed if a logger ever lands |
| ADR-010 | Clipboard only after explicit gesture | `rust/app/src/core/quick_translate.rs` and the apps' clipboard bridges | T-S-05, T-I-* | - |
| ADR-010 | Values crossing validated; paths screened in the core | FFI conversions, `document_payload.rs`, `screening.rs` | T-T-03..05, T-E-04 | G-3 |
| ADR-010 | No telemetry | no analytics code exists; grep-verifiable | (positive invariant) | - |
| Owner R25 | Nothing JavaScript ships in the apps or is needed by their tests | scenario runner, fake provider, UI-test lanes all native | T-T-04, T-E-01 | - |
| Owner R9 / ADR-005 | Old settings and history read from the same paths; keys re-entered once | data-directory resolution, metadata-only `secrets.json` | T-T-01, T-T-07 | inherited file permissions |
| Owner R13 / R12 | Floor GTK 4.6 / libadwaita 1.1, macOS 15 | pinned crate features plus CI floor checks | (compat invariant) | - |
| `docs/security.md` section 4 | Endpoint constants fixed; no setting can retarget Google traffic | `rust/app/src/providers/google/mod.rs`, `rust/app/src/providers/google/auth/mod.rs` constants | T-S-02, T-I-09 | - |

---

## 6. Threat Counts

| Class | Count |
|-------|-------|
| Spoofing (S) | 6 |
| Tampering (T) | 8 |
| Repudiation (R) | 5 |
| Information disclosure (I) | 9 |
| Denial of service (D) | 8 |
| Elevation of privilege (E) | 6 |
| **Total** | **42** |

Residual gaps: 8 open items (G-1 ... G-8); G-9 closed: the inline settings
`apiKey` is gone from the settings types, patches, snapshot and Google's
fallback, and a key left in an old `settings.json` is removed at startup.

---

## 7. Update Protocol

Refresh this model whenever a trust boundary changes: a new FFI export, new
disk persistence, a new network destination, a new OS capability (keystore,
clipboard, key observation), or a packaging/signing change. Each bounded
context in `docs/architecture.md` needs an entry per STRIDE class even when
the answer is "no new threats".

Last updated: the native stack as it stands today; the Electron-era version of
this document lived through phases 1-9 of the old app and was replaced whole,
not amended.
