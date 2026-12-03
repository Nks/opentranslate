# OpenTranslate Desktop - Architecture

_Living document. The reference for the native stack as its code stands
today._

OpenTranslate Desktop is a two-pane desktop translator with a Rust core and two
native apps: Swift on macOS, GTK 4 + libadwaita on Linux. Providers: Google
Cloud Translation and LibreTranslate. No server, no telemetry, no sync.

Owner statements: `docs/rust-next/MEMORY.md` (standing rules R5, R10, R12, R13,
R21, R24, R25). Live status: `docs/rust-next/STATE.md`. Decisions:
`rust/DECISIONS.md`. The core public-API contract lives in `rust/CONTRACT.md`.
Parts of `rust/CONTRACT.md`, `rust/DECISIONS.md`, `rust/MAP.md` and every file
in `rust/research/` were written while the old app and the parity harness still
existed; where they cite the old stack or the deleted comparison machinery, the
code at HEAD governs.

---

## 1. High-level shape

```
┌───────────────────────────────┐      ┌───────────────────────────────┐
│  macOS app (macos/)           │      │  Linux app (rust/linux)       │
│  SwiftUI scenes + AppKit      │      │  gtk4-rs + libadwaita         │
│  ViewModels hold view state   │      │  model/ state + render/ +     │
│  Bridge/ wraps the FFI object │      │  controller orchestration     │
└──────────────┬────────────────┘      └──────────────┬────────────────┘
               │ UniFFI static lib                    │ direct Rust calls
               │ (opentranslate-ffi, rust/ffi)        │ (same Core type)
               ▼                                      ▼
┌─────────────────────────────────────────────────────────────────────┐
│  opentranslate-core (rust/app)                                      │
│  settings · secrets · history · providers (google, libretranslate) │
│  translation · language catalog · documents · quick translate       │
│  http kernel · error categories · data-file writer                  │
└───────┬──────────────────┬──────────────────┬──────────────────────┘
        │ HTTPS (rustls)   │ OS keystore      │ data directory files
        ▼                  ▼                  ▼
  Google / LibreTranslate  keyring crate      settings.json
  (translation.googleapis  (macOS Keychain,   secrets.json (metadata)
   .com fixed; LibreTrans-  freedesktop       history.db (+ WAL)
   late user endpoint)      Secret Service)
```

### Layer ownership

| Layer | Folder | Owns | Does NOT own |
|---|---|---|---|
| Core | `rust/app` (crate `opentranslate-core`) | all business logic: provider HTTP, credentials use, settings and secrets persistence, sqlite history, documents pipeline, quick-translate orchestration, error categories and formatter, capability reporting | any UI, any process chrome, any logging |
| FFI | `rust/ffi` (crate `opentranslate-ffi`) | the UniFFI `CoreObject`, its records, the core-owned tokio runtime, the foreign callback traits | business rules, UI state |
| Linux app | `rust/linux` (crate `opentranslate-linux`) | GTK 4 / libadwaita UI, in-process key observer (X11 RECORD), StatusNotifier tray, file dialogs, clipboard access on the main thread | provider HTTP, credential storage, business rules |
| macOS app | `macos/` (Swift) | SwiftUI/AppKit UI, NSEvent chord monitors, menu-bar item, panels, Accessibility permission UX | provider HTTP, credential storage, business rules |

Dependencies point inward only: `opentranslate-ffi` depends on
`opentranslate-core`; the Linux app depends on `opentranslate-core` directly
(no FFI in-process); the Swift app depends on the static library produced by
`opentranslate-ffi` and on generated Swift bindings produced by
`macos/Scripts/build-core.sh` into a build folder. The core knows nothing about
any UI: it reaches the apps only through the `CoreEvents`,
`QuickTranslateEvents` and `Clipboard` traits.

Forbidden shortcuts (same product invariants the old app enforced through its
process split):

- no HTTP request to a translation provider outside `rust/app`;
- no keystore secret value crosses the FFI or a core trait toward a UI, and
  no key value crosses through settings either: the provider settings records
  have no key field and a patch carrying `apiKey` is rejected toward the key
  field (gap G-9 closed, `docs/threat-model.md`);
- no JavaScript, no WebView, no web assets in the shipped apps or their tests
  (owner rules R24, R25);
- no fake capabilities: document translation renders disabled with the real
  reason when the provider probe does not report support.

---

## 2. Cargo workspace and build discipline

`rust/Cargo.toml` is the workspace root. Members: `app` (core), `ffi`
(UniFFI library and `uniffi-bindgen` binary), `linux` (GTK app),
`fake-provider` (test translation server) and `scenario-linux` (Linux
end-to-end scenario runner). `macos/` is not a cargo member; its build calls
into the workspace.

- Rust floor: `rust-version = "1.100"` in `rust/Cargo.toml`; the toolchain is
  pinned in `rust/rust-toolchain.toml` (1.100.1 with `rustfmt` and `clippy`).
- Workspace lints in `rust/Cargo.toml`: `unsafe_code = "forbid"`, clippy `all`
  plus `pedantic`. No crate in the workspace uses `unsafe`.
- Formatting and clippy run in CI: `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` (see
  `.github/workflows/ci.yml`).
- Release artifacts are built per package (`cargo build --release -p ...`) so a
  test-only feature can never be unified into a shipped binary (the macOS UITest
  variant is built as its own package configuration by
  `macos/Scripts/build-core.sh`).

---

## 3. The core crate (`rust/app/src`)

`rust/app/src/lib.rs` is the public surface: the `Core` facade plus the types
each UI needs (`CoreDeps`, `SecretsVault`, `SecretStore`, `HistoryService`,
`SettingsStore`, `CoreError`, `ErrorCategory`, the shortcut functions, the
`Clipboard` / `CoreEvents` / `QuickTranslateEvents` traits, the `types`
records).

| Module | Responsibility |
|---|---|
| `types/` | plain serde records for settings, providers, languages, translation, history, documents, secrets; camelCase on the JSON surface |
| `settings/` | `settings.json` load/patch/reset, field validation, endpoint URL shape checks (`url.rs`), picked-credentials validation (`pick_file.rs`), the write-block note (`write_block.rs`) |
| `secrets/` | the vault: keyring backend (`keyring_store.rs`), in-memory and ephemeral backends, `secrets.json` metadata file (`metadata.rs`), presence-only public surface (`service.rs`, `vault.rs`) |
| `history/` | sqlite history through rusqlite (`store.rs`), retention, the enabled gate (`channels.rs`) |
| `http/` | the shared provider HTTP kernel: reqwest client policy (`provider.rs`), bounded JSON/error bodies (`body.rs`), origin-locked bounded downloads (`download.rs`), error-code mapping (`transport.rs`) |
| `providers/` | shared contract (`contract.rs`), descriptors (`descriptor.rs`), the built-in registry (`registry.rs`), `normalize_language.rs`, one adapter module per provider (`google/`, `libretranslate/`) each owning its client, mapper and settings slice |
| `documents/` | source screening (`screening.rs`), output naming (`output_name.rs`), atomic output write (`output_write.rs`) |
| `quick_translate/` | accelerator parse/validate/format (`accelerator.rs`, `chord.rs`, `display.rs`) and the registrar's constraint check (`registrar.rs`) |
| `error/` | the closed `ErrorCategory` set, `CoreError` (one `message` per variant, plain typed errors), the friendly-text formatter (`format.rs`), provider detail truncation (`http.rs`) |
| `deps.rs` | the injected seams: `Clock`, `IdSource`, `Sleeper`, `DataDir`, and the callback traits |
| `data_file.rs` | the one atomic private writer: `write_private` (create-new temp at 0600, fsync, rename) and `set_aside` (collision-free quarantine name) |
| `core/` | the `Core` object: state plus one domain file per concern (`settings.rs`, `secrets.rs`, `history.rs`, `providers.rs`, `catalog.rs`, `translation.rs`, `documents.rs`, `document_service.rs`, `document_payload.rs`, `quick_translate.rs`, `window_close.rs`, `events.rs`, `blocking.rs`, `deps.rs`) |

`Core` (in `rust/app/src/core/mod.rs`) holds all shared state behind `std`
mutexes: the settings store, the history service, the vault, the active
provider adapter, the language cache, the current selection, the translate
sequence and controller, the document selection and last output, the chord
state, the clipboard and event sinks. A poisoned lock is reported as an
internal error or recovered explicitly; nothing panics across the boundary
(`rust/app/src/core/mod.rs`, `rust/app/src/secrets/vault.rs`).

Everything time- or id-dependent comes from injected dependencies
(`CoreDeps`): history `createdAt`, secret `lastUpdated`, quarantine stamps,
retention cutoffs, the chord window and the document output `.partial` name.
Both apps supply wall-clock and `/dev/urandom`-backed implementations
(`rust/ffi/src/deps.rs`, `rust/linux/src/deps.rs`).

### Inherited data directory

The native apps read and write the data directory the old app used, so user
data carries over with no migration (ADR-005 in `rust/DECISIONS.md`;
`rust/CONTRACT.md` section 8):

- macOS: `~/Library/Application Support/opentranslate-desktop`
  (`macos/OpenTranslate/Bridge/DataDirectoryPolicy.swift`);
- Linux: `$XDG_CONFIG_HOME/opentranslate-desktop`, falling back to
  `~/.config/opentranslate-desktop` (`resolve_data_dir` in
  `rust/linux/src/deps.rs`).

`settings.json` and `history.db` keep their old names and shapes, parsed with
plain native rules: a missing or wrong field gets its default. Secrets are the
one break: an inherited encrypted blob from the old encrypted storage is never
decrypted; it loads as absent and the user enters the key once into the OS
keystore.

---

## 4. Core domain behavior

### 4.1 Settings (`rust/app/src/settings/`)

- Load: absent file means defaults; a file that cannot be parsed is quarantined
  via `set_aside` to `settings.json.corrupted-<stamp>` and defaults apply; a
  file that cannot be read at all leaves the store in the read-only mode of
  owner decision S21: values are served from defaults, every save is refused
  with the `SettingsWriteBlock` note (`write_block.rs`), and the file is never
  overwritten. A `schemaVersion` newer than this build is read but never
  written back, with its own block reason.
- Save: patches are validated field by field (`fields.rs`, `patch.rs`) before
  merging: whole-number millisecond checks, enum values, accelerators checked
  against the running platform, endpoints parsed by `url.rs` (http/https only,
  no userinfo, no query, no fragment). Provider slices are validated against
  the registered provider's own checks.
- Write: one serialized write chain (`data_file.rs`): temp file created
  owner-only (0600), fsynced, then renamed over the target.
- `pick_file.rs` reads a picked credentials file with a hard 1 000 000 byte cap
  and reports validation as small fixed labels; the bytes are never persisted.

### 4.2 Secrets (`rust/app/src/secrets/`)

`SecretsVault` wraps a `Vault` over one backend: the keyring crate (`v1` API,
service name `opentranslate-desktop`, `keyring_store.rs`), an in-memory
backend, or the ephemeral backend chosen once at construction when the OS
store reports unavailable (`rust/ffi/src/deps.rs` and `build_core` in
`rust/linux/src/deps.rs`). The public trait exposes `set`, `test` (presence and
`lastUpdated` only), `delete` and `is_available`; the plaintext read
`read_secret` is crate-private and exists only for the provider adapters. An
empty secret saved through `secrets_set` removes the stored entry (owner
decision S21). `secrets.json` holds metadata (`lastUpdated`) only, written with
the same 0600 atomic writer; corrupt metadata is quarantined and rebuilt, which
is safe precisely because no key bytes live in it. `Debug` for every type that
can hold a secret prints the placeholder `<redacted>`
(`rust/app/src/types/secrets.rs`,
`rust/ffi/src/records.rs`), and keyring errors that would print secret-bearing
blobs are reduced to a fixed base sentence (`keyring_failure` in
`keyring_store.rs`).

### 4.3 History (`rust/app/src/history/`)

rusqlite (bundled SQLite) opens `history.db` once per run, WAL journal, schema
created if absent, statements parameter-bound (`store.rs`). Retention (forever,
last 30 days, last 100 entries) runs after every insert; the enabled flag comes
from settings on each add. Search escapes the LIKE wildcards (`search_pattern`,
an ADR-016 fix over the old app). If the database could not open at
construction, every call answers the same internal error naming the cause.

### 4.4 Providers (`rust/app/src/providers/`)

Each provider is a descriptor (id, display name, settings fields that drive the
forms, one secret field) plus an adapter over the shared contract
(`contract.rs`, `registry.rs`). Adapters are built lazily on a switch or a
check from the provider's validated settings slice and a secret reader bound to
that provider id.

- Google: fixed base
  `https://translation.googleapis.com/language/translate/v2` and token URL
  `https://oauth2.googleapis.com/token`
  (`rust/app/src/providers/google/mod.rs`,
  `rust/app/src/providers/google/auth/mod.rs` `PRODUCTION_TOKEN_URL`).
  Service-account mode signs an RS256 JWT-bearer assertion
  (`rust/app/src/providers/google/auth/`, jsonwebtoken crate) and caches the token until
  near expiry; API-key mode sends the key as the `?key=` query parameter on the
  same fixed host. Google reports document translation as unsupported.
- LibreTranslate: the user endpoint is a real setting (validated as above);
  the optional API key rides in the form body, last field (`http_client.rs`);
  `GET /frontend/settings` at runtime drives the document capability and the
  format list, so nothing is assumed.
- Language catalogs normalize through each provider's `mapper.rs` and
  `normalize_language.rs` into the shared `Language` record; selection
  revalidation on switch lives in `rust/app/src/core/catalog.rs`.
- Capability truth: `provider:switch`-equivalent probes the adapter;
  `provider_check` runs the same probe without installing anything or touching
  the in-flight translation (`rust/app/src/core/providers.rs`).

### 4.5 Translation (`rust/app/src/core/translation.rs`)

Latest-wins by a monotonic sequence plus an aborted flag: `translate` marks the
previous controller stale, runs the adapter call, and returns `None` when it
was superseded or cancelled. `translate_cancel` is synchronous bookkeeping
only; the provider request still completes server-side. This mirrors the
shipped behavior and is a recorded difference from the spec's expectation of a
true network abort. Detect is deliberately unsequenced. Debounce lives in the
UIs. Writing the history row and pushing the target-language MRU after a
successful translate are UI-side actions (`rust/linux/src/actions.rs`,
`macos/OpenTranslate/ViewModel/MainViewModel+Translation.swift`), as they are
in the shipped apps.

### 4.6 Documents (`rust/app/src/core/documents.rs`, `rust/app/src/documents/`)

The selection is an allowlist: `document_select` (after the app's own native
file dialog) screens the path, and `document_translate` accepts only that last
selected path, bound to the adapter instance that validated it; a provider
switch invalidates the selection and the file must be picked again. Screening
(`screening.rs`): reject network-shaped paths (`//` prefix) and relative paths
before any filesystem call, `canonicalize`, open `O_NOFOLLOW | O_NONBLOCK`,
compare the opened handle's dev+inode against an `lstat` of the real path
(rejecting a symlink swap), require a non-empty regular file of at most
50 MiB with an extension in the provider's live format list, and read through
that same handle under the cap. Output (`output_name.rs`, `output_write.rs`):
`<name>.<target>.translated<ext>` next to the real path, written to a
`create_new` `.partial` file named from the injected `IdSource`, fsynced, then
renamed (a symlink at the target is replaced, never followed); a failed write
removes the partial and reports an errno name with no path in the message. The
payload guard (`rust/app/src/core/document_payload.rs`) bounds the path length in UTF-16
units, forbids NUL and pins the language-code shape before any use in an
output name. Downloads of the provider's `translatedFileUrl` are origin-locked,
unauthenticated and capped (section 4.7). `document_reveal_target` answers only
the last output path the core itself wrote; the app performs the Finder or file
manager reveal.

### 4.7 HTTP kernel (`rust/app/src/http/`)

One reqwest client per adapter config: rustls, `redirect::Policy::none()` (any
3xx is an error, so a form body with an API key is never re-POSTed to another
host), `no_proxy()` (proxy variables are ignored), per-request timeouts, and
`danger_accept_invalid_certs` only when the user turned on the self-signed TLS
option in LibreTranslate settings. Bodies are capped after decompression: JSON
success bodies 1 MiB, error bodies 64 KiB (dropped whole, larger), downloads
capped by `Content-Length` and by a streaming counter (documents: 100 MiB),
uploads 50 MiB. Network send failures all map to `endpoint_unreachable`,
certificate problems included (`send_error_category` in `transport.rs`,
applied in `provider.rs`; interrupted body reads map the same way in
`body.rs`): the `tls_error` and `network_unavailable` tables in `transport.rs`
are not used by any provider path, a known difference against the spec's
error categories. Transport errors are always formatted via `without_url()`
so a URL carrying a key cannot enter an error string; provider body text
inside errors is truncated to 200 characters (`truncate_provider_detail`).

### 4.8 Quick translate (`rust/app/src/core/quick_translate.rs`, `rust/app/src/quick_translate/`)

The core owns the grammar, the 500 ms double-press window on the injected
clock, and the gesture semantics; the apps own the OS key path.
`set_shortcut` validates and installs the accelerator; `chord_key_down` answers
whether the chord fired and the FFI then spawns a detached task on the core's
async runtime (`spawn_detached` in `rust/ffi/src/quick_translate.rs`); that
task waits the fixed 100 ms and performs the clipboard read itself on the
blocking pool (`chord_clipboard_read` in `rust/app/src/core/quick_translate.rs`);
the read goes through the foreign `Clipboard` trait only after a chord, or
immediately through `quick_translate_now` for the tray entry. The text is
trimmed, dropped if empty, and delivered to
`on_quick_translate_text`; the apps bring the main window forward with it (the
shipped main-window path; the spec overlay remains later work per owner R11).

### 4.9 Window close (`rust/app/src/core/window_close.rs`)

`window_close_decision(is_quitting, tray_active)` answers Allow, Hide or Ask
from the close behavior last applied through settings. The Linux app consults
it and treats "tray active" as "a StatusNotifier host registered the item", so
a window is never hidden behind a tray that does not exist. The macOS app keeps
the app alive after the last window closes unless close behavior is quit
(`macos/OpenTranslate/Bridge/OpenTranslateAppDelegate.swift`).

---

## 5. The FFI crate (`rust/ffi`)

`rust/ffi/src/object.rs` exports the `CoreObject`. Construction takes the data
directory string and a `CoreEvents` callback implementation; the production
constructor picks keyring or ephemeral vault internally and builds the
`Core` with system clock and `/dev/urandom` ids (`rust/ffi/src/deps.rs`). A
`new_with_test_vault` constructor exists only under the non-shipped
`test-vault` cargo feature and is used by the macOS UI-test build.

Synchronous exports: `providers_list`, `translate_cancel`,
`document_reveal_target`, `settings_write_block`, `window_close_decision`, and
the quick-translate controls `set_clipboard`, `set_quick_translate_events`,
`set_shortcut`, `chord_key_down`, `quick_translate_now`
(`rust/ffi/src/quick_translate.rs`). Free functions: `app_get_version`,
`app_get_platform`, `format_error`, `error_category_label` and the shortcut
parse/validate/format trio (`rust/ffi/src/lib.rs`).

Async exports (`#[uniffi::export(async_runtime = "tokio")]` in
`rust/ffi/src/object.rs`): the settings trio, `pick_credentials_file`,
`secrets_set` / `secrets_test`, all six history calls, `provider_switch`,
`provider_check`, `language_list`, `translate`, `detect`, `document_status`,
`document_select`, `document_drop`, `document_translate`. Threading is the
core's private business, never the caller's: one multi-thread tokio runtime
lives in a process-wide `OnceLock` (`rust/ffi/src/runtime.rs`);
`run_blocking` puts file, vault and sqlite work on `spawn_blocking`;
`spawn_core` runs provider futures on the runtime; `spawn_detached` carries the
delayed clipboard read. UniFFI carries no cancellation, so cancelling a Swift
task does nothing on the Rust side: cancellation is the explicit
`translate_cancel` call, and dropping a future mid-call leaves no half-written
row or half-picked document behind because every write is atomic.

Input crossing the boundary is validated here or one call deeper in the core:
records are typed (no untyped payloads), `FfiSettingsPatch` carries JSON
strings that are parsed at the boundary (`rust/ffi/src/convert/mod.rs`, a
malformed string answers `Invalid settings patch JSON at <label>: <text>`),
history paging numbers must be whole `u32` values
(`rust/ffi/src/convert/history.rs`), and the
`FfiSecretsSetRequest` Debug impl prints `<redacted>` instead of the secret
(`rust/ffi/src/records.rs`).

Events run the other way as foreign traits: `CoreEvents`
(`apply_shortcuts`, `apply_tray`, `apply_close_behavior`),
`QuickTranslateEvents` (`on_quick_translate_text`) and `Clipboard`
(`read_text`), declared in `rust/app/src/deps.rs` with the UniFFI callback
spelling. The core fires `CoreEvents` while it holds the settings write-order
lock (`rust/app/src/core/settings.rs`), so a callback implementation must
never call `settings_update` or `settings_reset` back into the core on the
same thread: that would deadlock. It may touch the unrelated chord and tray
state (`set_shortcut` lives behind its own lock). The macOS sink forwards
every event to the main actor asynchronously
(`macos/OpenTranslate/Bridge/CoreEventsSink.swift`); the Linux sink re-applies
the shortcut inline, starts the tray item on its runtime handle, and posts
user notices through a channel. The ordering of these re-apply events after a
settings write or reset is pinned by the integration tests in
`rust/app/tests/core_event_order.rs`.

---

## 6. The Linux app (`rust/linux`)

A single GTK 4 + libadwaita process that links `opentranslate-core` directly
(no IPC, no serialization): `rust/linux/src/main.rs` starts `app.rs::run`.

- `deps.rs` resolves the data directory and builds the `Core` (keyring or
  ephemeral vault, system clock, urandom ids, Linux platform).
- `bridge.rs` owns the app's tokio runtime and hands results back onto the
  glib main context through a oneshot channel (`AsyncBridge::submit`); UI code
  never blocks the GTK main thread on core calls.
- The `Session` in `app.rs` wires the windows (main translator window plus
  Settings, History and Documents as separate windows), the close coordinator,
  the tray service and the quick-translate runtime.
- The UI model lives in `model/` (state, controls, language rows, target MRU)
  with `render/` painting and `controller.rs` orchestrating; input debounce is
  a glib timeout on the controller.
- `actions.rs` carries the UI-side side effects the core deliberately leaves
  out: history add, `targetHistory` push, persisting the language selection.
- Quick translate (`quick_translate/`): the chord key source is the X11 RECORD
  extension through x11rb (`observer.rs`); `availability.rs` decides up front
  whether the session can support it (X11 with RECORD / X11 without / no X11
  session) and the shortcut row shows the reason when it cannot (Wayland
  included). Clipboard reads happen on the GTK main thread only when the core
  asks after a chord or tray entry, with a 2 s timeout
  (`rust/linux/src/quick_translate/clipboard.rs`). One notice per failure state, no alert
  spam (owner rule R20).
- The tray (`tray/`) is a StatusNotifierItem through the ksni crate over D-Bus;
  menu entries Open, Quick Translate, Quit; the close decision treats "active"
  as "a host registered the item".
- Accessibility names and identifiers are stable because the scenario runner
  drives them (see `a11y/` and the smoke tests under `cfg(test)` throughout
  `rust/linux/src`).
- Floor: Ubuntu 22.04, so only GTK 4.6 / libadwaita 1.1 API is used; the
  `gtk` dependency pins the `v4_6` feature and `libadwaita` the `v1_1` feature,
  and `.github/workflows/ci.yml` fails any higher feature in the graph.

---

## 7. The macOS app (`macos/`)

Swift 6, macOS 15 floor, project generated by xcodegen from
`macos/project.yml` (the `.xcodeproj` is not committed;
`macos/Scripts/bootstrap.sh` regenerates everything).

- Scenes in `macos/OpenTranslate/App/OpenTranslateApp.swift`: the main
  translator `Window`, separate `history` and `documents` windows, the
  standard `Settings` scene, and a `MenuBarExtra` tray item (SF Symbol
  `character.bubble`).
- State lives in `ViewModel/`: `@Observable @MainActor` models
  (`MainViewModel`, `ProviderSessionModel` and its categories, per-tab settings
  models, `HistoryViewModel`, `DocumentsViewModel`, `ShortcutRecorderModel`).
  Views in `Views/` only render and forward intents. The ViewModels talk to a
  `CoreObjectProtocol` wrapper around the FFI object, so unit tests run
  hostless against fakes (`macos/OpenTranslateTests/`).
- `Bridge/` isolates AppKit facts: `CoreHost` resolves the data directory and
  constructs the core (UI-test builds require the `OPENTRANSLATE_DATA_DIR`
  override and get the in-memory vault); `CoreEventsSink` hops every callback
  onto the main actor; `QuickTranslateKeyMonitoring` installs
  `NSEvent.addGlobalMonitorForEvents` plus a local monitor, filters auto-repeat
  and maps key codes through `ChordKeyTable`;
  `QuickTranslateSystemServices` wraps `AXIsProcessTrusted`, the once-per-app
  Accessibility prompt state (`accessibilityPromptShown` in user defaults,
  owner rule R20) and the `NSPasteboard` clipboard reader handed to the core.
- The Accessibility permission is the macOS cost of the global chord; it is
  requested at most once and afterwards changed only from Settings
  (`macos/OpenTranslate/ViewModel/QuickTranslateController.swift`).
- The core is compiled for the Apple target by `macos/Scripts/build-core.sh`
  (release static library plus generated Swift bindings), linked into the app;
  `macos/Scripts/build-dmg.sh` stages the app, signs it ad hoc, adds the
  third-party notices file and produces the dmg. `LSFileQuarantineEnabled` is
  set in `macos/OpenTranslate/Info.plist`, so files the app creates (including
  translated documents) carry the system quarantine flag.

---

## 8. Proof: tests and scenarios

- Core: `cargo test` over the unit suites inside `rust/app/src` and the
  integration files in `rust/app/tests/` (settings write modes and damage
  handling, secrets vault behavior including debug redaction, history fields
  against real sqlite files, provider error catalogs against an in-process fake
  server, event ordering, quick-translate grammar).
- FFI: `rust/ffi/tests/` round-trips every exported record family, proves the
  caller supplies no runtime, and proves debug output cannot print a secret
  (`secrets_debug_redaction.rs`).
- GTK app: unit tests plus `cfg(test)` smokes that boot real windows and read
  them back over AT-SPI (names, states, close behavior). Display-dependent
  smokes run only inside their own harness: key injection demands the
  `OPENTRANSLATE_SMOKE_DISPLAY` marker to equal the session's `DISPLAY`, and
  the bus marker `OPENTRANSLATE_SMOKE_BUS_ADDRESS` names the private session
  bus the harness provides. Nothing in the suite touches a real keychain,
  Secret Service, clipboard or user data directory; all state lives in temp
  lanes.
- Linux end-to-end: `rust/scenario-linux` runs the shared scenario list in
  `tests/parity/scenarios/` against the real app: per scenario it starts its
  own Xvfb and private dbus session (`lane.rs`, `supervise.rs`), gives the app
  a private XDG lane, points it at the Rust fake provider
  (`rust/fake-provider`: binds `127.0.0.1:0`, announces its origin, scripted
  routes through `POST /__routes`, request log through `GET /__log`, `POST
  /__reset` to clear), drives visible widgets purely over AT-SPI (`tree.rs` via
  the atspi crate) and writes per-scenario results into
  `tests/parity/results/`. Scenarios that need OS permissions are tagged
  env-dependent and skipped in CI.
- macOS end-to-end: XCUITest suite `macos/OpenTranslateUITests/`, run only on
  the GitHub macOS runner (owner rule R22). The workflow starts the Rust fake
  provider and hands its origin to the test bundle via
  `TEST_RUNNER_OPENTRANSLATE_FAKE_ORIGIN`; `OPENTRANSLATE_DATA_DIR` plus the
  UI-test in-memory vault keep the runner's own data untouched.

---

## 9. Packaging

- Linux (`rust/packaging/linux/`): `build-deb.sh` builds
  `opentranslate-linux` in release, stages the binary, desktop entry and icons
  with fixed modes, computes `Depends` from the binary's real shared libraries
  (`dpkg-shlibdeps`, nothing bundled), and writes md5sums plus a third-party
  notices file generated from the locked dependency graph; reproducible through
  `SOURCE_DATE_EPOCH`. `build-appimage.sh` (with
  `linux-package-common.sh` and `appimage-libraries.sh`) bundles the libraries
  outside the AppImage excludelist and ships the MPL-2.0 license text beside
  the notices. Both run on Ubuntu 22.04, the floor.
- macOS (`macos/Scripts/build-dmg.sh`): xcodegen project, arm64 release build,
  staged app plus an `/Applications` symlink in a dmg, ad-hoc codesign (no
  hardened runtime, no notarization), notices
  generated from `rust/Cargo.lock`.
- Releases (`.github/workflows/release.yml`): a `v*` tag must equal the
  workspace version; CI and package must pass; the publish job refuses to
  touch a published release, writes `SHA256SUMS.txt` over exactly the three
  installers and attests build provenance for every artifact.

---

## 10. CI

`.github/workflows/ci.yml` runs four jobs: the full Rust workspace on
ubuntu-22.04 (fmt, clippy `-D warnings`, tests, release build, and the GTK 4.6
/ libadwaita 1.1 feature-floor checks), the Linux scenario groups on
ubuntu-24.04 under Xvfb with AT-SPI, the macOS build plus hostless unit tests
on macos-15, and the macOS UI-test job with the fake provider. Every action is
pinned to a full commit SHA and every job carries a timeout;
`.github/scripts/check-workflows.sh` enforces that policy plus a `run:` block
rule (no `${{ }}` expressions in shell blocks) on each CI run.
`.github/workflows/security-scan.yml` (Trivy plus gitleaks) and
`.github/workflows/package.yml` are described in `docs/security.md`.

---

## 11. What left with the old stack

The Electron main process, the preload bridge, the sandboxed web renderer, the
typed IPC channel registry, its CSP, its Chromium crypto vault, the sqlite
native module of the old app and the global key observer of the old app are
gone; their windows in this architecture are filled by the core, the FFI and
the two native apps above. Windows as a target is dropped (the last old release
stays its only build). The old JavaScript comparison machinery (contract
replay, oracle harness, recorded cases) was deleted with the proof switching
to native tests only (owner rule R26); the scenario list in
`tests/parity/scenarios/` survives as the shared cross-platform scenario
source driven purely by the native runners. The quick-translate overlay from
the spec is still future work (owner rule R11): today both native apps
reproduce the shipped main-window path.
