# rust-next map

Goal: OpenTranslate Desktop rewritten as a Rust core + Swift macOS app + GTK4 Linux app, proven to behave as the Electron app does (ADR-001, ADR-003). Live state: `docs/rust-next/STATE.md`. Decisions: `DECISIONS.md`. Terms: `GLOSSARY.md`. Research: `research/`.

States: `open`, `claimed by <session> <date>`, `done (<commit>)`.

## Wave 0 - inventory and research

| Task | Unit | State |
|---|---|---|
| RN-01 | IPC behavior inventory: settings + secrets + history (`research/ipc-storage.md`) | claimed 2026-11-30 |
| RN-01 | IPC behavior inventory: providers, translation, language catalog, errors, http (`research/ipc-translation.md`) | claimed 2026-11-30 |
| RN-01 | IPC behavior inventory: documents (`research/ipc-documents.md`) | claimed 2026-11-30 |
| RN-01 | Behavior inventory: quick-translate, shortcuts, windows, tray, menus (`research/main-process.md`) | claimed 2026-11-30 |
| RN-02 | UI inventory: main window + overlay (`research/ui-main.md`) | claimed 2026-11-30 |
| RN-02 | UI inventory: history, settings, documents screens (`research/ui-screens.md`) | claimed 2026-11-30 |
| RN-03 | macOS app: UniFFI + Swift build + XCUITest (`research/macos-app.md`) | claimed 2026-11-30 |
| RN-03 | Linux app: gtk4-rs/libadwaita, AT-SPI tests, packaging (`research/linux-app.md`) | claimed 2026-11-30 |
| RN-03 | Global shortcut, clipboard, overlay, tray per platform (`research/desktop-integration.md`) | claimed 2026-11-30 |
| RN-03 | Core crates: http, sqlite, keyring, validation, Google auth (`research/core-crates.md`) | claimed 2026-11-30 |
| RN-03 | Parity harness: headless oracle + rust-anything app cases (`research/parity-harness.md`) | claimed 2026-11-30 |
| RN-04 | Test host image: rust, GTK4/libadwaita dev, node 24, pnpm 10.34.7, rust-anything 5.1.0, Xvfb + AT-SPI; baseline TS gates | done (c4da117) |
| RN-05 | Cargo workspace skeleton | done (57c5291) |
| RN-05b | CI jobs for the workspace: gate the GTK crate to Linux (`default-members` or target-gated deps; a plain `cargo build` on macOS fails at pkg-config today), pin Apple targets in rust-toolchain.toml with RN-21 | open |

## Wave 1 - proof infrastructure

| Task | Unit | State |
|---|---|---|
| RN-06 | Node oracle harness + fake providers | open |
| RN-07 | Contract case corpus per channel, recorded twice | open |
| RN-08 | rust-anything bridges + recordings for pure units: errors (done, 349736f), shortcuts (done, 5212a4d), documents formats (running). Not bridgeable (JS-shaped or types outside the unit): shared/providers, shared/translation, shared/schemas, most electron/services: proven by the contract replay instead. shared/capability-gate.ts has no production caller (CONTRACT correction 7): not ported. Bridgeable but depending on other units: electron/services/http (3), electron/providers/libretranslate (2), electron/services/documents (2), electron/main (5) | in progress |

## Wave 2 - Rust core (`rust/app`)

| Task | Unit | State |
|---|---|---|
| RN-10 | shared types, error categories, schemas | T1 types in review; errors-rs (layer 1) in review; JS-only exports of shared/errors (formatErrorMessage, formatErrorCategory, isKnownCategory, AppError, toErrorCategory, mapHttpStatusToCategory) to port by hand in rust/app error module |
| RN-11 | settings store | open |
| RN-12 | secrets vault | open |
| RN-13 | history store | done (rust/app/src/history). For the replay: ties at one pinned millisecond order by the query plan, and the bundled SQLite differs (better-sqlite3 13.0.3 ships 3.53.4, libsqlite3-sys 0.40 ships 3.54.1): add a tie case to the corpus and compare; a null history:add payload with history off answers null, list/search/delete answer a TypeError in today's app, while the core answers a null payload as an empty request (CONTRACT section 9 conventions, ADR-016; known differences in rust/app-cases/known-differences.json); statements prepare per call (Electron prepares at open), visible only with a tampered database |
| RN-14 | http client + LibreTranslate adapter | open |
| RN-15 | Google adapter | open |
| RN-16 | provider registry, switching, capability gate, language catalog; language pair rules (shared/translation/language-pair.ts: not bridgeable, its types sit in shared/types/, so hand-ported into rust/app with its unit tests ported and the UI scenarios as proof) | open |
| RN-17 | translation service: translate, cancel, detect | open |
| RN-18 | documents workflow: the limits.ts constants (MEBIBYTE, MAX_DOCUMENT_UPLOAD_BYTES, MAX_DOCUMENT_DOWNLOAD_BYTES, DOCUMENT_REQUEST_TIMEOUT_MS) and MAX_DOCUMENT_FORMATS become core constants with the same values; the request's string checks live in the service (filePath 1-4096 chars without NUL; language code regex, max 35, on code and targetLanguage) and answer `document:translate: invalid request payload` like the zod schema (shared/schemas/document-request.ts, handlers.ts:157-162); serde rejects duplicate JSON keys where JSON.parse keeps the last (unreachable from the UIs) | open |
| RN-19 | quick-translate controller + shortcut parsing: parseQuickTranslateShortcut, validateQuickTranslateShortcut, formatShortcutForDisplay stay in TypeScript under rust-anything (NodeJS type, instanceof): hand-port into rust/app; formatQuickTranslateShortcut and resolveUiohookKeycode ported in rust/shortcuts-rs | open |
| RN-20 | `rust/harness` binary, contract replay 100% | open |

## Wave 3 - macOS app (`macos/`)

| Task | Unit | State |
|---|---|---|
| RN-21 | UniFFI surface + Swift package build | open |
| RN-22 | main window: two panes, provider + language controls | open |
| RN-23 | history, settings, documents screens | open |
| RN-24 | quick-translate (shipped main-window path, owner S13), global shortcut, menu bar, app menu; macOS 15 floor (owner S14); project generated by xcodegen (owner S16) | open |
| RN-25 | XCUITest parity scenarios | open |

## Wave 4 - Linux app (`rust/linux`)

| Task | Unit | State |
|---|---|---|
| RN-26 | main window | open |
| RN-27 | history, settings, documents screens | open |
| RN-28 | quick-translate (shipped main-window path), global shortcut, tray; floor Ubuntu 22.04 = GTK 4.6, libadwaita 1.1 API only, built against 22.04 libraries (owner S15) | open |
| RN-29 | AT-SPI parity scenarios | open |

## Wave 5 - parity, packaging, cutover

| Task | Unit | State |
|---|---|---|
| RN-30 | Electron Playwright runner on the shared scenario list | open |
| RN-31 | parity matrix across all three layers | open |
| RN-32 | packaging: macOS dmg (ad-hoc signed, macOS 15+), Linux AppImage + deb built on Ubuntu 22.04 (owner S17); CI | open |
| RN-33 | cutover: delete Electron/Nuxt, rewrite AGENTS.md, spec, docs, CI | open |
| RN-34 | final PR `feature/rust-next` -> develop | open |

## Open questions

- At the lift: `rust/shortcuts-rs/src/port.rs:141` test alias `type_error as te` breaks the no-short-names rule; rename when the port moves into rust/app.

- Port rule (from the types reviews): a request field that today's Electron handler does not validate is never stricter in Rust: type it `Option<serde_json::Value>` and convert in the service exactly as JavaScript would. Any JSON the core writes (store files, harness lines) goes through one JavaScript-style serializer, so `1.0` prints `1` and `1e21` prints `1e+21`.

- Number output: `serde_json` writes `350.0` for an f64 where `JSON.stringify` writes `350`, and the replay compares `3` and `3.0` as different. Every number the core writes (settings file, harness lines) must be formatted as JavaScript does (integer types where the value is an integer, or JS-compatible float formatting). Applies to RN-11 and RN-20 (found by T1, 2026-11-30).

- Rust floor: `rust-version = "1.100"`, toolchain 1.100.1 (coordinator default, 57c5291); record as an ADR together with the libadwaita floor (Q15).
- `uniffi` default features pull its bindgen into the dependency graph: trim in RN-21. The harness placeholder output follows no protocol: replace in RN-20.

- Linux global shortcut on Wayland: after `research/desktop-integration.md`.

## Out of scope

Windows (ADR-002), OCR, speech, browser extension, sync, a third provider (AGENTS.md "Product Boundary").

## Bugs to fix during the port (ADR-016; each fix a recorded difference in the proof)

Settings store, review notes (2026-11-30): checked against zod 4.6.7 source, the port matches on endpoint trimming (`schemas.js:292,318`), `.int()` safe-integer bound (`checks.js:121-127`) and the discriminator issue path (`schemas.js:1455`). Known differences, unreachable from native UIs: a string `app` patch with astral characters (JS spreads UTF-16 units, emits lone-surrogate escapes; Rust writes U+FFFD, as S18); nested integer-like keys in a patch keep insertion order. Core wiring must emit the ApplyShortcuts/ApplyTray/ApplyCloseBehavior events after update/reset (CONTRACT section 3 note 1); the store has no seam for them yet.

Settings store, final read (2026-11-30, MERGE): two more known differences from hand-crafted files only: `to_js_json` reorders integer-like keys first only at the top level of `app` (nested objects keep text order; fix in the writer for every object); `1e400` in settings.json is quarantined by Rust (serde_json "number out of range") where JS parses Infinity. Follow-up for core wiring: one `Clock` seam for history, settings and secrets (two identical traits today, history/deps.rs and settings/deps.rs).

Error module review (2026-11-30): `toErrorCategory` checks of `code` (NETWORK_CODES, CONNECTION_CODES, TLS_CODES) and `status` (401/403, 429, 402, 400) at shared/errors/mapper.ts:65-99 are not in the core error module: they map transport errors, so RN-14 (http client) ports them over reqwest/io error kinds with tests from tests/unit/shared/error-mapper.test.ts.

Error module, final read (2026-11-30, MERGE): `format_error_category` answers "Unknown error" for any unrecognized string, where TypeScript reaches that label only for the typed "unknown" input (unreachable from native UIs: they pass the core's own categories). `Thrown::Core` formats the safe-handler rendered line, per CONTRACT section 6.2.

Triage of the port bug candidates (2026-11-30, coordinator under S19 "Fix bugs if any found"; each fix lands as its own change and is a recorded difference in the proof):

- Fix: pick-file maps ENOENT to `unreadable`, not `permission-denied` (settings 1).
- Fix: shortcut validation checks the running platform, not always `linux` (settings 4).
- Fix: quarantine names never collide (unique suffix when the same millisecond repeats) (settings 7).
- Fix: `settings:update` patches are validated at the boundary before merging (settings 8).
- Fix: a corrupt secrets.json (metadata only; keys live in the OS keystore) is quarantined like settings.json and rebuilt, instead of failing forever (secrets 1).
- Fix: `secrets:set` is serialized (one writer at a time) so concurrent sets cannot lose a provider (secrets 2).
- Fix: one HTTP status table for every error path (the `mapHttpStatusToCategory` superset), so 404 and 5xx map the same whether they arrive as a status or a thrown object (errors 1).
- Not a bug, keep: 404 maps to `endpoint_unreachable` (a wrong base URL is the usual cause) (errors 2); shared default objects (settings 3, JavaScript only); non-string secrets (secrets 6, the FFI type is String).
- Owner decisions (S21, 2026-11-30): unreadable settings file -> read-only until fixed, never overwritten (settings 2); newer-version file -> read, never written, with a message (settings 5, 6); no keychain -> inline note under the API key field (secrets 3, UI); empty secret -> removes the stored key (secrets 4, 5).

Secrets vault, final read (2026-11-30, MERGE): follow-ups for the secrets fix round: `test()` (vault.rs:103) reads the plaintext to check presence and the observer is not told; check presence without reading the value (on macOS a read can raise a Keychain prompt). keyring 4.2.0 error texts checked (keyring-core 1.1.0 src/error.rs:80-100): BadEncoding prints no bytes. Known differences outside the harness comparison: integer-like keys in secrets.json keep insertion order; delete on a non-object file writes nothing.

Oracle provider slice, final read (2026-11-30, MERGE): follow-ups for the next oracle round: (1) the egress gate patches fetch, http.request and https.request only; also gate http.get/https.get, net.connect/tls.connect, http2.connect and direct undici use, so no other client can leave the process; (2) the fake verifies the RS256 assertion against the run's public key and logs `sig_ok`, and logs the request Host, so normalization cannot make a wrong signature or a wrong Google host compare equal; (3) attribution: an entry without `x-parity-call` fails the drain instead of going to the draining call, and entries buffered for a finished call fail at drain or reset; (4) document that `fetchImpl` drops the dispatcher (allowSelfSignedTls has no effect in the oracle; the fake is plain HTTP), that duplicate header names collapse, and that agent/timeout options are dropped on the rewritten node-fetch path.

Settings fixes, final read (2026-12-01, MERGE): nits for a later pass: write_block.rs:48 picks the io error label by comparing Debug text to "Uncategorized"; store.rs:191 checks the quarantine name then renames (gap irrelevant with one process); a blocked store given a malformed patch answers the block error, not the shape error. Retry edge cases match the load path: a file deleted meanwhile gives defaults plus the patch; a file now corrupt is quarantined, then defaults plus the patch.

Secrets fixes (2026-12-01): providerId validation at the boundary waits for the provider registry port (the core's only provider list, settings::slices, is private); add it there with app_text `Unknown provider: <id>`. macOS: keyring 4.2.0's apple store has no attribute-only lookup (apple-native-keyring-store-1.0.3 keychain.rs), so presence still reads the item; a Keychain prompt appears when the app's code signature differs from the one that created the item (ad-hoc signed builds change it on every build): decide in the macOS packaging task (stable signing identity, or security-framework attribute query).

HTTP kernel, final reads (2026-12-01): first read HOLD (reqwest Error Display appends the full URL, reqwest-0.13.5/src/error.rs:301, so a Google ?key= reached error details at 5 sites); fixed with without_url() everywhere, second read MERGE. The interrupted-body and interrupted-download key-leak tests likely pass even without without_url() (reqwest builds body errors without a URL); they stay as guards; connect and timeout tests do fail without the fix.

Secrets fixes, final read (2026-12-01): open check for Wave 3: the macOS branch of rust/app/src/secrets/keyring_store.rs (`#[cfg(target_os = "macos")]`) has never been compiled, because every gate runs in the Linux container; the first macOS core build (cargo for aarch64/x86_64-apple-darwin on this Mac, S6 note) must compile and test it. Known difference: Rust `trim()` keeps U+FEFF where JavaScript `trim()` removes it, so a secret that is only U+FEFF is stored, not removed. metadata.rs checks the quarantine name then renames (another process could race it).

LibreTranslate port, final read (2026-12-01): wiring note for the translation service task: the adapter's `SecretReader` is keyed by field (`"apiKey"`) while the vault's crate-private `read_secret` takes a provider id; the wiring must map provider id + field to the one per-provider secret (registry rejects more than one secret field) and route every read through `read_secret` so the observer sees it. Rust-only text to list in CONTRACT 6.4: `libretranslate: adapter built without a validated provider settings slice` (unreachable through the app).

Known difference (LibreTranslate /languages, 2026-12-01, coordinator ruling): a `targets` value that is a JSON object answers false in Rust; JavaScript reads the object's own `length` with ToNumber (`{"length":3}` true). No LibreTranslate server sends an object there (the field is an array); not reproduced. Every other shape (absent, null, booleans, numbers incl. 0/0.0/-0, strings incl. "", arrays) matches `!lang.targets || lang.targets.length > 0`.

Oracle hardening, final read (2026-12-01): follow-ups for a later oracle round (none used by current code): gate dns.lookup/resolve and dgram; worker_threads and child_process start ungated; `new net.Socket().connect()`, a direct `new http.ClientRequest` and `http.Agent#createConnection` bound before the patch; jwt-verify.ts:54 decodes the signature leniently (padding or non-canonical base64url still verifies): require re-encoding to equal the original.

Known differences (Google token client, 2026-12-01, coordinator ruling, ADR-016): a truthy non-string `access_token` (`123`, `true`, `{}`) is used by JavaScript as the bearer token (`Bearer 123`, `Bearer [object Object]`); the core answers the auth error `google: failed to obtain access token — Could not refresh access token.` instead. Google always sends a string. With `expires_in` present and no access_token, gtoken's cache fails the next call without a request; the core requests again. Token requests use no proxy (today gaxios honors HTTPS_PROXY for the token POST only). No x-goog-api-client / User-Agent on the token POST.

Compare runner, final read (2026-12-01): follow-up: a known-difference entry should also state what the Rust side must answer (`rust_expected`: the line, or the value at the pointer); today a whole-line entry (pointer "") accepts any Rust answer on that line. Known-difference matching takes the request id from the oracle line only.

History absent/null fields, final read (2026-12-01, MERGE): follow-ups: rust/app/src/history/channels.rs:168 hard-codes the zod text "Invalid input: expected boolean, received undefined" instead of deriving it from settings/merge.rs:166 (DRY; confirm by replaying `history:toggle {}`); add a test for history:add with absent fields while history is disabled (TS returns null before binding).

Google adapter, final read (2026-12-01, MERGE): follow-ups: providers/descriptor.rs:6-7 imports `Sleeper` from the concrete google module (move the seam to http or providers); google/mod.rs:1-4 module comment (no-comments rule); no test feeds a bearer-token sentinel through the translation client's errors; the vault read observer can only be checked once the translation service wires the real reader. Known difference: a truthy non-string `detectedSourceLanguage` is dropped (TS passes it through; Google sends strings).

Rust harness, final read (2026-12-01, MERGE): follow-ups: no SIGTERM handler (a killed harness leaves its temp dir; the oracle cleans up); tests/temp_dir_cleanup.rs uses /dev/full (Linux only); a non-UTF-8 input line ends the loop where the oracle replaces bytes with U+FFFD; the dialog answer is taken before the core validates `filters`; a failing settings_get makes the seam precheck treat history as disabled.

Known difference (translation channels, 2026-12-01, coordinator ruling, ADR-016): a non-string providerId is coerced with JavaScript's template conversion before the registry lookup, the cache key and the adapter-id comparison; today's app looks up the raw value (`["google"]` misses in TS, matches in Rust). Unreachable from the native UIs.

Packaging note (2026-12-01): the core's cargo feature `parity-harness` (endpoint overrides, harness-only constructor) is enabled by rust/harness and by the core's own dev-dependency for tests. Cargo unifies features across packages built together, so release builds of the app crates (FFI library, Linux app) must build their package alone (`cargo build --release -p <crate>`), never the whole workspace; CI checks that `parity-harness` is off in those artifacts.

Translation channels, final read (2026-12-01, MERGE): core/providers.rs ~64 falls back to null where handlers.ts uses the descriptor's defaultSettings (unreachable: the settings merge fills every registered provider's slice).

Document file layer (2026-12-01, D1) ADR-016 candidates, fix later: (1) the leading `//` network-path rule rejects a POSIX-valid path (`//foo` is `/foo`); (2) `load` reports a read failure as "file could not be opened" after the open succeeded; (3) output naming replaces an existing file without a collision check. Also: rust/research/ipc-documents.md prints ` - ` in the document texts where the TypeScript has U+2014 (CONTRACT 6.4 fixed in f823efe; the research file left as is).

Document file layer review (2026-12-01, stand-in, accepted as is): (1) the backslash spelling of the network-path rule stays because the TypeScript regex has no platform branch (CONTRACT open point at cutover still applies); (2) an fstat/lstat failure after a successful open maps to the path-free "file could not be opened" text where the TypeScript surfaces a raw error that would carry the path (deliberate, ADR-016, unreachable by a case); (3) the errno-name table renders unlisted codes as `unknown` (detail compares by presence); (4) drop or narrow `#![allow(dead_code)]` in rust/app/src/documents/mod.rs when the document service lands.

Document file layer, final read (2026-12-01, MERGE, 4fe8b89): notes: output_name.rs concatenates where Node `path.join` normalizes (unreachable: the input is a resolved realpath); a non-UTF-8 realpath answers "file could not be opened" where the TypeScript accepts the file (path-free; fix with the UI path type when documents reach the apps); an existing `.partial` at the uuid name is removed on EEXIST, as the TypeScript `rm --force` does.

Oracle document lines, final read (2026-12-01, MERGE, 85d3c9e): notes for the Rust harness document lines: the documents dump sorts paths by UTF-16 code unit (JS default sort), so the Rust dump must sort the same way, not by bytes; the `file` line path check splits on `/` only (fine on macOS and Linux).

Quick-translate pure pieces (2026-12-01, Q1) ADR-016 candidates, fix later: (1) extra modifiers are not enforced by the keydown filter, so a stored `Cmd+Shift+C+C` fires on a bare `Cmd+C+C` (key-observer.ts:65-71, research trap 4); (2) `resolveUiohookKeycode` accepts NaN and -0 as keycodes, so NaN passes the registrar unsupported-key check; (3) the settings schema validates accelerators with platform `linux` on every host (schemas/settings.ts:21, trap 27); (4) the `openMain` shortcut is stored with no consumer; (5) the registrar starts the new observer before stopping the old one (trap 19; the apps own the swap).

Flaky test (2026-12-01, D2 worker): rust/app/tests/core_translation.rs:241 `detects_are_not_sequenced_and_a_cancel_does_not_touch_them` races two concurrent detects against the queue-pop fake server under parallel test load: one failure observed, then 12 green runs. Fix later: give each detect its own route or match by request body instead of queue order.

UniFFI surface, final read (2026-12-01, MERGE): follow-ups for the next ffi round (F4, with the document and quick-translate exports): (1) security: rust/ffi/src/records.rs:183 derives `Debug` on the secrets request record, so a debug print would show the secret: redact it by hand; (2) `provider_switch`, `translate` and `language_list` do blocking work on the async path (`settings_get` file I/O at rust/app/src/core/providers.rs:60, the vault `read_secret` at :128): a Keychain prompt would stall a Swift cooperative thread, run them off the executor; (3) `CoreEvents` callbacks run under the settings write lock (rust/app/src/core/settings.rs:49-51): a Swift callback that calls `settings_update` and waits deadlocks, so either emit after the lock is released or have the Swift side dispatch every callback asynchronously (decide in F4); (4) the production constructor's keyring-or-ephemeral choice is untested on macOS (keyring 4.2 `store_status`): add one host test on the Mac lane. Packaging: the Xcode build script must build `-p opentranslate-ffi --lib --release`; a workspace or all-targets build unifies the `test-vault` dev feature into the library.

Quick-translate chord detector (2026-12-01, final read): the TypeScript overwrites its expiry timer without clearing the old one, so after a same-millisecond double press an orphaned timer can reset a later first press (presses at 1000, 1000, 1100, 1400, 1600: the TypeScript does not fire at 1600, the Rust detector does). Practically unreachable; ADR-016, not reproduced.

Document channels, final read (2026-12-01, MERGE): follow-up for F4 (with the blocking-work item of the UniFFI read): the document file reads and the output write (up to 100 MiB) run synchronously on the async executor thread inside `document_select` and `document_translate`; move them to a blocking thread.

Harness document lines review (2026-12-01, stand-in, accepted): a `file` line with `size` above u64::MAX answers `oracle: invalid request line` in Rust where the oracle answers `oracle: file write failed: ...` (rust/harness/src/document_files.rs:116); oracle-local text only, unreachable by a real case.

Harness document lines, final read (2026-12-01, MERGE): follow-ups: (1) serde-derived request structs also accept a JSON array (sequence form), so `document:translate` with `["/f.txt",["auto"],"en"]` is accepted where zod rejects it (rust/app/src/types/documents.rs:21-44, rust/harness/src/document_requests.rs:26): add a case to the document corpus and reject the sequence form when decoding requests (core types or the harness decoder; applies to every request type decoded from case JSON); (2) a symlink target with a `.` segment (`docs/./x`) is normalized by Node `join` but kept by Rust, so the dump would differ (rust/harness/src/document_files.rs:97, documents_tree.rs:104-110): normalize or reject `.` segments; (3) the harness write-failure text is the OS text, not Node's (oracle-local).

Quick-translate orchestration (2026-12-01, Q2) ADR-016 candidates, fix later: (1) the tray Quick Translate entry reads the clipboard even when `quickTranslateEnabled` is off (trap 21); (2) no keyup handling, so releasing and re-pressing a modifier inside the window still chords (trap 7); (3) key-repeat is undefined: a held chord key fires wherever the OS repeats keydowns (trap 8; the apps must filter repeats); (4) `closeBehavior` hide/ask is overridden when the tray is off (main-window-close.ts:38-41, trap 15). chord_capability is app-owned (desktop-integration.md keys it by session type).

UniFFI round 2, final read (2026-12-01, MERGE): notes: rust/ffi/src/runtime.rs:47 reuses the name `blocking_join_error` for `spawn` join errors too (rename); a panic's JoinError text goes into the error as is; a Swift task cancel leaves the spawned core task running to completion (consistent with CONTRACT 5: cancellation is explicit through translate_cancel); document file I/O still runs on runtime workers, not the blocking pool (core follow-up).

Quick-translate orchestration, final read (2026-12-01, MERGE): test gaps for the next quick-translate round: a test that the core accepts `Ctrl+Q` (the deliberate key-support difference), a test that a rejected set_shortcut leaves a disabled state disabled, a test that dropping the chord future cancels the pending read; the doc comment at rust/app/src/core/quick_translate.rs:84-87 names a UniFFI export that does not exist yet (correct it when the export lands). Three key-map registrar tests and `reset()` with its test were removed with the key-support carve-out (all key-map only).

macOS first slice, final read (2026-12-01, MERGE): follow-ups for the next macOS slice: (1) take CoreHost.swift out of the hostless test target so the production constructor is not even linked into the test bundle, and drop the release-visible test hook `productionConstructorCallCount` (CoreHost.swift:5) once that holds; (2) show a startup failure through `formatError(...).detail`, not `String(describing:)` (OpenTranslateApp.swift:45); (3) debounce on cold start uses 350 like today's app until settings load (ui-main.md:199,324), not the saved value; (4) history add and the detected-source auto-switch should not wait on each other (MainViewModel+Translation.swift:31-35); (5) search trim leaves out newlines. The OPENTRANSLATE_DATA_DIR override stays for the XCUITest lane (macos-app.md:89).

macOS Settings review (2026-12-01): the read-only note can only appear after the first refused save because UniFFI does not export `settings_write_block()` (rust/app/src/core/settings.rs:71); export it in the next ffi round (with the quick-translate orchestration exports) so the macOS and Linux settings windows show the S21 note at open.

macOS Settings window, final read (2026-12-01, MERGE): nits: ProvidersSettingsViewModel.swift:203 names the field key `enabled` (a field key, not a provider id); the Stored badge refreshes only on load (as today); a read-only save still updates local state and reapplies the active provider before the core refuses (as today); old generated files are not pruned by build-core.sh.

Native error copy (2026-12-01, port delta to record in the parity matrix): today's renderer shows channel-prefixed error text such as `[history:list] <message>` from the preload wrapper (electron/preload/index.ts:69-72, ui-screens.md:51); the native apps have no IPC channels and show the core message without the prefix. Deliberate, ADR-016 class.

Flaky case (2026-12-01, P1 worker): translation/translate-google-request-timeout can fail once under load on the oracle side (a second run answered "The operation was aborted due to timeout" on a provider:switch, a real-time timeout racing the load). Make the case independent of wall-clock load (the fake answers after the pinned timeout deterministically, or the case asserts the category only).

Harness parity follow-ups, final read (2026-12-01, MERGE): rust/harness/src/document_files.rs:105 also drops a trailing slash where Node keeps it, so a file line for `docs/a/` fails in Node and succeeds in Rust (no case covers it): keep the trailing slash or reject it as the oracle does.

UniFFI round 3, final read (2026-12-01, MERGE): follow-ups: (1) rust/app/src/core/documents.rs:247 a join error during select returns the raw panic text instead of going through `to_document_error`; (2) `quick_translate_now` runs the foreign clipboard read on the calling thread, so a panicking Swift read traps the non-throwing binding (documented; consider the blocking pool here too); (3) if `spawn_detached` fails after the detector fired, the chord is consumed with no read; (4) the FFI `settings_write_block` can wait behind the store lock during a settings write (predates).

Oracle quick-translate lines, final read (2026-12-01, MERGE): follow-ups: (1) the chord detector's 500 ms reset is a real-time timer in the oracle, so a stall over 500 ms between two key lines could break a chord under load (flake risk; consider a fake-timer mode tied to the pinned clock); (2) `resetQuickTranslate` drops the controller without stopping it, so a case that ends without `settle` could leak a pending read into the next case (stop it on reset).

Native look (owner S22, S23, 2026-12-01; rule R18): both apps follow their platform's design (macOS SwiftUI conventions: toolbars, sidebars, Settings scene, menus, system alerts; Linux GNOME HIG with libadwaita 1.1: header bars, preference rows, toasts) instead of mirroring the Nuxt layout; behavior, states, error texts from the core and accessibility identifiers stay. Screens go native as later work touches them. Wording table (every app-text change from today's renderer, filled as screens change; the parity matrix reads it):

| platform | screen | today's text | native text | why |
|---|---|---|---|---|
| Linux | Settings > Providers endpoint entry | the entry's text is readable over accessibility (Chromium exposes the input value) | the text is not exposed over AT-SPI on GTK 4.14 (a plain entry returns empty text); the scenarios check the saved endpoint in the core settings instead | toolkit limitation |
| Linux | Settings > General, notes group, while no StatusNotifier host is registered and showTray is on | none (today's app says nothing; the limit is only a code comment, electron/main/tray.ts:82-85) | "No tray host is available on this desktop. The tray icon stays hidden until the desktop provides a StatusNotifier host." | vanilla GNOME has no StatusNotifier host; an unavailable capability names its reason |
| Linux | Main-window close with no StatusNotifier host (behavior) | the tray counts as active whenever showTray is on (electron/main/index.ts:59, a Tray is built with or without a host), so Hide hides the window to an invisible tray and Ask still offers "Hide to tray" | the tray is active only when a host registered the item; otherwise the core returns Allow and the window closes and the app quits (rust/app/src/core/window_close.rs) | the window cannot be stranded behind a tray that does not exist |
| Linux | Settings > Shortcuts, quick-translate shortcut row subtitle, when GTK does not run on an X11 display (Wayland sessions, including those with XWayland) | none (today's app has no working chord there and says nothing) | "Quick translate is unavailable in this Wayland session. The shortcut needs to observe keys on an X server, which is not available in this session." (the session name comes from the session type; "in this session" when the type is unknown) | normal Wayland clients observe no keys, an unfocused Wayland client cannot read the clipboard, and the portal cannot express the double tap (research/desktop-integration.md b, c); a disabled control names its reason |
| Linux | Settings > Shortcuts, quick-translate shortcut row subtitle, GTK on X11 but the X server lacks the RECORD extension | none (today's app has no working chord there and says nothing) | "Quick translate is unavailable. This X server does not support the RECORD extension, which the shortcut needs to observe keys system wide." | the X server is there; the extension the passive observer needs is missing |
| macOS | Main window toolbar | "History" / "Documents" / "Settings" as text buttons in the top bar | same words as SF Symbol toolbar items; new help tags "Show translation history", "Translate a document", "Open settings" | HIG: window commands belong in the toolbar; labels become tooltips, accessibility labels unchanged |
| macOS | History window | in-content "← Translate" back link (name "Back to translate") + large "History" title | none; window title bar carries "History" | secondary window: title lives in title bar, close button replaces back link; same call as Linux MAP row "History + Documents back button … none; the header close control hides the window" |
| macOS | History window | "Clear All" text button in content row | "Clear All" toolbar item, same text/identifier/accessible name, no confirm | header actions move to the toolbar (R21) |
| macOS | Documents window | in-content "← Translate" back link + large "Documents" title | none; window title bar carries "Documents"; picker/language row stays under title bar | Linux MAP row: "the same pickers in a toolbar row under the header ... keeps the header to the window title" |
| macOS | Main window toolbar | provider picker + language selectors in content top bar | same controls in window toolbar (navigation placement) | HIG toolbar; content = editors + footers (brief item 3) |
| macOS | Main window toolbar, spacing | one 16 pt row of provider, source, swap and target | one toolbar item per control with the system's own spacing (tighter: at 1100 pt on macOS 26 source 6 pt, swap 12 pt, target 18.5 pt and the window title 17 pt further left); on macOS 26 at 800 pt with the longest provider and language names History, Documents and Settings move into the system's overflow menu (not measured with the old row) | R21 native layout; on macOS 15 several controls in one toolbar item all took the first one's accessibility label |
| Linux | Main header nav | "History" / "Documents" / "Settings" label+icon (`TopBar.vue:21-23`) | icon-only, tooltip keeps the words, same accessible names | GNOME HeaderBar: flat icon buttons, words in tooltip/a11y (round 1, kept) |
| Linux | History header | "Clear All" text button, aria "Clear all history" | trash icon only + tooltip "Clear All" | header actions icon-only (rounds 1-2); round 3: now visible + `edit-clear-all-symbolic`→`user-trash-symbolic` (the old glyph is a stacked-documents shape, reads as Copy) |
| Linux | History rows | "Open" / "Delete" text buttons, aria "Reopen in editor"/"Delete entry" | unchanged text, same positions | text matches today; round 3 only fixed invisible white label (dropped destructive from flat) |
| Linux | Main output footer | button text "Copy"→"Copied" + icon toggle, aria "Copy translation"/"Translation copied" | icon→brief checkmark icon; "Copied" kept as tooltip (accessible description); names unchanged | icon→icon feedback consistent; text feedback was the mismatch |
| Linux | Main input footer | Clear button | same tooltip "Clear"; icon now `edit-clear-symbolic` (circled ×) | old glyph indistinguishable from Copy at 16 px |
| Linux | Settings Providers, credentials | description text shown under label ("Path to a service account JSON key file..."); readonly input placeholder "No file selected" (`ProviderSettingsForm.vue:187`) | description as row tooltip; subtitle shows path, "No file selected" when empty — also after reset | AdwActionRow pattern: subtitle=value, description=tooltip (round 2; value now always rendered) |
| Linux | Settings Providers | "Browse…" text + folder icon | folder icon + tooltip "Browse…" | icon suffix button (pre-round-3 change, listed per brief) |
| Linux | Settings Advanced | "Reset Settings…" | same words, plain color; red destructive kept only on dialog confirm | flat+destructive drew white-on-white, invisible |
| Linux | Window shortcuts | Quit Ctrl+Q / Close Ctrl+W via Electron menu roles; no find/settings accelerators | Ctrl+Q, Ctrl+W (main window: the close decision of its close button; secondary windows), Ctrl+F (History), Ctrl+comma (Settings); Control alone (Caps Lock and Num Lock do not matter), so Ctrl+comma is not reachable on a layout that needs Shift for the comma | GNOME standard; Super reserved to Shell |
| Linux | Quick translate, shortcut that cannot be registered | message boxes "Quick Translate unavailable" (first registration or enable after disabled) and "Quick Translate shortcut not applied" (change while enabled), again on every settings update | the same two as GtkMessageDialog (title as heading, message and detail below, OK at the bottom); not repeated for the same shortcut and case in a row; none on a session where the observer cannot run (Wayland, or X11 without RECORD), where Settings shows the note | R18 native; one notice per failure (owner S25 for the same class of alert) |
| Linux | Settings > Providers | select-field description as the row subtitle | selected value as the row subtitle (AdwComboRow); description moved to the row tooltip | AdwComboRow shows its value; avoids truncated selections (R21) |
| Linux | History | full date and time text per entry (ctime form) | short local date and time (`%x %X`), as HistoryEntry.vue uses toLocaleString | matches today's local date display |
| Linux | Documents | drop hint and unavailable text as centered labels | the same texts as row titles in a preferences group; the picked file's folder as its subtitle | GNOME boxed-list rows instead of hand-drawn frames (R21) |
| Linux | Documents | provider and language pickers in the header bar | the same pickers in a toolbar row under the header | keeps the header to the window title, as the other windows do (R21) |
| Linux | Documents | output path as a centered monospace label | output path as the row subtitle under `Translation saved` | GNOME row pattern; same text (R21) |
| macOS | Settings > Shortcuts, permission note | (none) | Quick translate needs Accessibility permission to watch its shortcut. Grant it in System Settings, then return to this app. | R20: permission state visible in Settings while enabled and missing; replaces dialog spam |
| macOS | Settings > Shortcuts, button | (none) | Open System Settings… | Same action as the alert button (prompt option + open pane); ellipsis per macOS convention for opening another app |
| macOS | Settings > Shortcuts, recorder | aria-label hides the recorded shortcut from screen readers | the recorded shortcut (or the hint) is the control's accessibility value | improvement for VoiceOver; label, identifier and visible text unchanged |
| macOS | Accessibility alert, detail tail | … enable OpenTranslate Desktop, then relaunch the app. | … enable OpenTranslate Desktop. Quick translate turns on as soon as permission is granted. | Relaunch no longer needed: recheck on become-active/registration starts it |
| Linux | Shortcuts | `...key combo you want. The chord pattern (same key pressed twice) is fixed.` | `...key combination you want. The shortcut is always the same key pressed twice.` | vendor/web wording; matches the macOS row |
| Linux | Shortcuts | `(not set - click to record)` | `Click to record` | short native hint; matches macOS |
| Linux | Shortcuts | `...(Ctrl/⌘/Alt/Shift)` | `Shortcut must include at least one modifier (Win, Ctrl, Alt, or Shift).` | no ⌘ on Linux; uses this app's own Linux display labels |
| Linux | Shortcuts | `Shortcut cannot be empty. Record a new combo...` | `Shortcut can't be empty. Record a new shortcut or keep the current one.` | matches macOS |
| Linux | Advanced | `Reset Local Data` | `Reset Settings…` (id kept: `Reset all local data`) | only settings erased; GNOME destructive naming |
| Linux | Advanced helper | `Clears stored settings and the renderer cache. ...OS keychain...` | `Erases saved settings. Translation history and keys in the keyring are kept.` | no renderer cache; keyring is the Linux keystore |
| Linux | Advanced dialog | `Reset all local data?` / long body / `Confirm` | `Reset settings?` / `This erases the settings saved on this computer... keyring...` / `Reset Settings` (id `Confirm reset local data`) | same reasons |
| Linux | Advanced success | title+description pair | one toast `Settings cleared. History and keyring keys were not affected.` | libadwaita 1.1 toasts are title-only (existing MAP row) |
| Linux | About | `Built with Electron, Nuxt 4, and Nuxt UI.` / no version | `Built with Rust, GTK 4, and libadwaita.` / `Version 0.1.1` | ui-screens.md:205 requires the replacement; native About convention as macOS |
| Linux | Documents | (none: today's reveal stub never fails visibly) | `translated file has no containing folder` (reveal failure text when the output path has no parent) | new native failure path for Show in folder; app text, not a core error |
| Linux | History + Documents | back button `Translate`, name `Back to translate` | none; the header close control hides the window | screens are their own windows (macOS 34ca031 made the same call); GNOME closes windows, does not navigate back |
| Linux | History | `No translation history yet` / `No results for "<q>"` as plain dimmed text | same strings as AdwStatusPage titles | native GNOME empty state; text unchanged |
| Linux | History + Documents | error text carries the preload prefix (`[history:list] ...`) | core message without a channel prefix | no IPC layer exists; same difference already recorded in MAP.md for the merged main window/Settings |
| Linux | Documents | `Show in folder` calls Electron `showItemInFolder` | same button text; opens the containing folder via `gio::AppInfo::launch_default_for_uri` on the folder URI | the GTK/GIO equivalent at the GTK 4.6 floor |
| Linux | Documents | reveal failures beyond "no output yet" not observable (Electron stub) | a launcher failure shows the error panel with category `Unknown error` and the launcher text | honest native failure path; core texts unchanged |
| Linux | Documents | capability message + format badges inline | supported: same message + badges; unsupported: same message as an AdwStatusPage title | R18 native look; no text changed |
| macOS | Menu bar icon | `trayTemplate@2x.png` custom template image | SF Symbol `character.bubble`, label "OpenTranslate Desktop" | no asset pipeline in macos/; native symbol; today's tooltip text kept as the accessibility label |
| macOS | Tray click | click/double-click → focus main window | click opens the menu | macOS menu bar items open their menu on click |
| macOS | Close ask title | "Hide to tray or quit?" | "Hide to menu bar or quit?" | platform wording |
| macOS | Close ask body | "…system-tray icon…running in the tray…" | "…menu bar icon…running in the menu bar…" | platform wording |
| macOS | Close ask buttons | "Hide to tray", "Quit"; Esc/backdrop dismiss | "Hide to Menu Bar", "Quit", "Cancel" (Esc) | native alert has no backdrop; today's cancel semantics kept via explicit Cancel |
| macOS | Alert button aria-labels | separate ("Hide window to tray", "Quit OpenTranslate") | NSAlert uses button titles as accessibility names | AppKit behavior |
| Linux | Failure toast (main window + Settings) | title "Error" with a description body carrying the message | the message itself as the single toast title | AdwToast (libadwaita 1.1) has no description property; GNOME toasts show one title line; error context stays in the Settings header note and the main-window error row |
| macOS | Shortcuts | `Click the field, then press the key combo you want. The chord pattern (same key pressed twice) is fixed.` | `Click the field, then press the key combination you want. The shortcut is always the same key pressed twice.` | "combo" and "chord pattern" are vendor/web wording; macOS says key combination and states the double press |
| macOS | Shortcuts | `(not set — click to record)` | `Click to record` | macOS hints are short; no parenthetical sentence |
| macOS | Shortcuts | `Press shortcut… (Esc to cancel)` | `Type the shortcut… (Esc to cancel)` | recorder fields invite typing (Record Shortcut / Type shortcut) |
| macOS | Shortcuts | `Shortcut must include at least one modifier (Ctrl/⌘/Alt/Shift)` | `Shortcut must include at least one modifier (⌘, ⌃, ⌥, or ⇧).` | app copy, not core: macOS names modifiers by glyph, Command first |
| macOS | Shortcuts | `Shortcut cannot be empty. Record a new combo or keep the current one.` | `Shortcut can't be empty. Record a new shortcut or keep the current one.` | contraction; "shortcut" not "combo" |
| macOS | Advanced | `Reset Local Data` | `Reset Settings…` | "local data" is not a Mac concept; only settings are erased; ellipsis marks the confirmation |
| macOS | Advanced | `Clears stored settings and the renderer cache. Translation history and credentials in the OS keychain are not affected.` | `Erases saved settings. Translation history and keys in the Keychain are kept.` | no renderer cache in the native app; Keychain is the macOS name; helper text terse |
| macOS | Advanced | `Reset all local data?` | `Reset settings?` | same naming |
| macOS | Advanced | `This will erase stored settings and the renderer cache (cached languages, last-used provider). Translation history and provider credentials in the OS keychain are not affected.` | `This erases the settings saved on this Mac, including cached languages and the last-used provider. Translation history and keys in the Keychain are not affected.` | no renderer cache; Keychain wording |
| macOS | Advanced | `Confirm` | `Reset Settings` | macOS destructive alerts name the action |
| macOS | Advanced | `Local data reset` | `Settings reset` | coherence with the renamed action |
| macOS | Advanced | `Stored settings cleared. History and keychain credentials were not affected.` | `Settings cleared. History and Keychain keys were not affected.` | same |
| macOS | About | (no version line; `ui-screens.md` BC-3) | `Version` row with the core version | native About convention, allowed by review finding 4 |
| macOS | About | `License: MIT` | `License` label with value `MIT` | macOS label/value rows |
| macOS | About | `Built with Electron, Nuxt 4, and Nuxt UI.` | `Built with Swift, SwiftUI, and the OpenTranslate Rust core.` | `ui-screens.md:205` requires the replacement (carried from the prior round) |

Settings windows are non-modal on both platforms (2026-12-01, Linux final read): a Settings save that sends the whole app slice from the snapshot taken at open writes stale values over a selection the main window changed meanwhile. Linux: fixing in qw-rn-gtkset2 round 2 (patch only the changed key). macOS has the same pattern (macos/OpenTranslate/ViewModel/SettingsDataBridge.swift:77-82 `saveAppSlice` sends `SettingsSliceJSON.appSliceJSON(app)`): fix in the next macOS round (patch only the changed key; the shared provider session keeps the selection). In today's app the settings page and the main page never coexist (one page app), so this is new with native windows. Also: Linux toasts set an AdwToast `description` property that does not exist (panic on first toast, merged main window included): fixing in the same Linux round.

FFI follow-up (2026-12-01, macOS settings tabs): the exported SettingsWriteBlock record carries reason, path and detail but not the composed message, so the macOS app keeps one copy of the two core texts pinned by a test; export the message (or the app text) in the next ffi round so the core stays the only author.

macOS Settings tabs, final read (2026-12-01): rule clarified: accessibility identifiers stay today's values on every platform (the cross-platform scenario keys); accessibility labels may follow native wording like visible text, each listed in the wording table. Deliberate difference (ADR-016 class): the macOS recorder accepts Option+letter, which today's Electron recorder ignores because Chromium reports the composed character (for example å). Follow-ups: a failed reset closes the native alert where today's dialog stays open; the note test pins Swift literals that match write_block.rs:8-10 today (export the message, FFI follow-up above).

Per-key settings saves (2026-12-01, Linux Settings final read; macOS gets the same in qw-rn-macqt): a save refused while settings are blocked (S21: unreadable or newer file) is reported but not sent again; today's renderer resends the whole slice, so its next save after the file is fixed carries the earlier change. Here the earlier key stays unsaved while the window still shows it. Open, fix before the parity run on both platforms: keep the refused keys and resend them with the next save (or reload from the core when the block clears).

macOS quick translate, final read (2026-12-01): differences to record (ADR-016 class) or fix later: (1) ChordKeyTable maps key code 76 to `NumpadEnter`, which is not a UiohookKey name (unreachable: the recorder and parser never produce it); (2) F21-F24 have no macOS key code, so the macOS app rejects them with today's unsupported-key text where today's app accepts them (no Mac keyboard has them); (3) two-word key names (ArrowLeft) are title-cased by the parser and never match the table, the same rejection as today (parity); (4) a start refused for its key leaves the registrar unset, so a later failing Settings change shows the "unavailable" dialog where today's app shows "not applied" (fix with the next macOS round).

Linux History and Documents, final read (2026-12-01), follow-ups: (1) a provider switched in the main window while Documents is open does not re-check support until the window is shown again (macOS the same; the core refuses a translate after a provider change with "provider changed"), so re-check on the shared session's provider change on both platforms; (2) Escape on the History GtkSearchBar hides and clears the search field, where today's field never hides: keep it visible; (3) the Documents filter uses case-sensitive `add_pattern`, so `*.DOCX` is hidden under Supported documents: check what today's Electron/GTK filter does with upper-case extensions and match it (`add_suffix`, GTK 4.4, is case-insensitive).

Write-block text across the bridge, final read (2026-12-01, MERGE): follow-ups: (1) the document join test covers `run_on_blocking` composed with `to_document_error`, not `document_select` itself, so reverting documents.rs:93 would not fail it: test through `document_select` with an injected panicking screening; (2) both apps still classify a refused save by the app-text prefix (macos SettingsWriteNote.swift:4, rust/linux/src/copy.rs:43): on an `InternalAppError` from a save, ask `settings_write_block()` and classify by whether it is set, removing the last copy of the text; (3) rust/ffi/tests/quick_translate_round_trip.rs imports `std::os::unix::fs::PermissionsExt` unguarded (no Windows target after cutover, so a note only).

Accessibility alert (owner S25, R20, 2026-12-01; ADR-016 difference): today's app re-applies the shortcut after every settings:update (electron/main/ipc-setup.ts:148-159) and, while Accessibility is missing, never records the shortcut as applied, so each settings write runs the gate again and shows the alert again (quick-translate-controller.ts:106-108, 141-149). The native apps show it automatically at most once; afterwards the permission is changed only from Settings > Shortcuts. Fixing on macOS in qw-rn-mactrust.

Flaky test (2026-12-01, my Mac gate on bcd0919): macos/OpenTranslateTests/PendingSettingsSavesTests.swift `testRefusedSaveSurvivesALaterSaveThatSucceededFirst` (lines 157-170, merged with 38526e9) starts two saves with `async let` and asserts `settingsPatches[0]` is the theme patch and `[1]` the debounce patch; Swift does not order those child tasks, so under load the patches swap (failed lines 164-165 on run 1, passed on run 2). Fix: assert the first two patches as a set, or sequence the two saves explicitly while keeping the out-of-order completion the test is about. Routed to the next macOS round.

Linux Settings tabs, final re-read (2026-12-01, MERGE): follow-up for the Linux polish pass: during a reset the reset dialog's title-bar close button is visible but does nothing (the close is refused); today's modal hides its close control while loading, so hide it (set_deletable(false) while resetting, restored after) for the same honest state.

macOS Accessibility alert, final re-read (2026-12-01, MERGE): notes for the macOS polish pass: `nonisolated(unsafe)` on the `let defaults` in QuickTranslateSystemServices.swift (~105) is redundant; the prompt-store protocol changed from `@MainActor` to `Sendable` (fine, recorded).

Linux polish, final re-read (2026-12-01, MERGE): follow-ups for a later polish round: the main window card footers ("26 characters" and the icons) sit flush with the card edge (inner margins cover the text only); `Reset Settings…` is indented relative to its group; the credentials clear test runs only under OPENTRANSLATE_SMOKE_DISPLAY.

Flaky test (2026-12-01, CI run 46793930581, macos-15): macos/OpenTranslateTests/HistoryViewModelTests.swift `testDebouncedSearchFiresOnceWithLatestQuery` (lines 54-63) waits a fixed time (`waitForPendingWork`) for the 300 ms search debounce; on the slower GitHub runner the search had not fired yet. Fix: wait on the debounce task itself or poll the fake core with a bounded timeout. Routed to the macOS polish round.

Flaky test (2026-12-01, my gate on b86126a): tests/unit/parity/oracle-bundle.test.ts "removes the boot userData directory on SIGTERM" failed once in the full `pnpm test` run (`SyntaxError: Unexpected end of JSON input` at tests/unit/parity/oracle-lines.ts:53 via oracle-bundle.test.ts:206: an empty stdout read), then passed 5 of 5 runs alone. Load-dependent: the test parses a line before the child wrote one. Fix later: wait for a complete line (or the data_dir side-channel line) before sending SIGTERM.

Harness provider lines, final read (2026-12-01, MERGE, 2f28ed0): follow-ups: (1) Google service-account mode with no fake running: Rust blocks on the API host before the token request (rust/app/src/http/provider.rs:137 runs before the auth headers at :150), Node blocks on oauth2.googleapis.com first; no case covers it yet: add a case and align the block order. (2) `cargo build --workspace` unifies `parity-harness` into ffi: ship builds use `-p opentranslate-ffi` / `-p` per app (packaging note above).

Oracle error split, final read (2026-12-01, MERGE): follow-up: tests/parity/oracle/protocol.ts `splitAppErrorDetail` (marker loop, about line 108) is not anchored: accept a marker only when its index equals `message.indexOf(': ')` (provider ids have no colon), so a caught text or a scripted provider body containing a marker cannot be split inside the detail. Only false failures, never a false pass; no current case triggers it.

Linux debounce fix, worker finding (2026-12-02): follow-up: the Linux display smokes (settings, history, documents) call `application.run()`, which reads the test harness argv; under a filtered `cargo test <name>` their activate step never runs and they pass without checking anything. Use `run_with_args` as controller_smoke.rs does, and give smokes neutral temp and app-id names instead of worker lane names. Run a smoke by its exact test name: the History debounce test (history/flow_tests.rs) iterates the default main context from a test thread and panics ("already acquired by another thread") when a GTK smoke in the same process owns it; giving that test its own MainContext as thread default would remove the clash (final read 2026-12-02, MERGE).

macOS toolbar identifier check, final read (2026-12-02, MERGE): on macOS 15 AppKit exposes each SwiftUI toolbar button as an outer toolbar button with the SwiftUI button nested inside, both carrying the identifier; the XCUITest runner (S2) must resolve such nesting to one element (firstMatch or the outermost match), or `app.buttons["Clear all history"].tap()` fails with "multiple matching elements". Follow-ups: ToolbarControlCheckUnitTests assert only that some issue is reported (assert the issue text so each case isolates its rule; add a nested non-button case); nested buttons' labels are not checked.

Linux tray, final read (2026-12-02): cutover follow-up: the tray icon is `include_bytes!` of build/icons/tray/tray.png (Electron's build directory); move it under rust/linux before the cutover deletes Electron, or the Linux build breaks. Round 2 (MERGE) follow-ups: a second close during the 2 s wait after a remembered Quit shows the dialog again (mark quitting before persisting, close.rs); showTray re-sent while a registration is in flight starts another spawn, and with no session bus every save retries and logs "tray unavailable" (service.rs:118); History and Documents use shortcuts::quit_handler rather than the quitting-aware handler (harmless today).

Linux deb, final read (2026-12-02, MERGE): follow-ups for rust/packaging/linux/build-deb.sh: ship DEBIAN/md5sums as dh_md5sums does; fail when a crate's source directory is not found instead of globbing from the filesystem root; the notices also list proc-macro-only dependencies (syn, quote, proc-macro2) that are not linked; the changelog date from `date -R` makes builds non-reproducible (use SOURCE_DATE_EPOCH). AppImage is the next packaging slice.

macOS dmg, final read (2026-12-02, MERGE): differences from today's dmg: no background picture or fixed icon positions (they need a Finder-written .DS_Store), arm64 only (a universal build needs an x86_64 core build, lipo and project changes). Follow-ups: print the source location for every MPL-licensed crate, not only those without a license file (build-dmg.sh line 161); the deb script needs the same missing-source guard (see the Linux deb entry).

Linux AppImage, final read (2026-12-02, MERGE): the AppImage relies on the AppImage excludelist's host libraries (X11, xcb, Wayland client, fontconfig, freetype, fribidi, harfbuzz, libstdc++, expat, uuid, zlib), present on desktops but not in bare containers. Follow-ups: export the git-fallback epoch as SOURCE_DATE_EPOCH so fallback deb builds are reproducible too (build-deb.sh line 109); exit 130 on SIGINT in AppRun; when the AppImage runtime process itself receives TERM (e.g. from `timeout`), AppRun's pixbuf cache directory is left behind in the temp directory (seen in a 22.04 run), so forward the signal or clean it on start-up.

Linux packaging follow-ups, final read (2026-12-02, MERGE): AppRun's stop loop has two `sleep 1` without `|| true` (a second Ctrl-C or group TERM ends AppRun before the KILL and could leave a hung app and remove its directory); anchor the /proc stat grep; the AppImage runtime still leaves AppRun running when it gets TERM (a later start cleans up).

macOS scenario runner, final read (2026-12-02, MERGE; CI is the gate): follow-ups: individual scenario test methods always report success and only testZzz fails, so running one alone with -only-testing hides a failure; a second launch step inside a scenario is refused (Electron relaunches on fresh or returns early) and must be fixed before covering such scenarios; CI must show whether the sandboxed runner prompts and whether popover search fields and options are hittable; the job is continue-on-error until it has been green across runs.

Linux runner documents group, final read (2026-12-02, MERGE): follow-ups: the folder pick (documents-13) is a runner gap: the app's folder rejection on drop has no test; configure_provider applies a settings patch through a full Core while the app may be running (see the earlier entry); shared pickers resolve in the main window when it keeps the focus, as before the slice.

Linux accessible-name fix, final read (2026-12-02, MERGE): follow-up: smoke_bus.rs's unit test no_bus_is_accepted_without_the_harness_marker assumes OPENTRANSLATE_SMOKE_BUS_ADDRESS is unset; it fails falsely if the whole suite runs with the marker set (set its own environment in the test). settings-26 stays a GTK 4.14 limitation: a plain entry's text is empty over AT-SPI.

Flaky in CI (2026-12-02): Electron scenario baseline documents-01 step 1 (press) timed out once in run 46899164984 (Electron unchanged in that push) and passed in the next run 46900140744.

Flaky under load (2026-12-02): rust/app/src/providers/google/auth/tests.rs concurrent_callers_share_one_failed_refresh_and_the_next_call_starts_fresh failed once in a full workspace run on the test host (request_count 2 instead of 1 at line 222: a caller arrived after the 40 ms-delayed failed refresh completed); 10 isolated runs pass. Deflake by holding the fake server's response until all four callers are waiting (a gate instead of a fixed delay).

Linux row and dialog names, final read (2026-12-02, MERGE): follow-ups: rust/linux/src/settings/smoke_rows.rs records a problem on every transient AT-SPI read failure (retry before failing); the smoke checks combo rows and dialogs only, not action-row names or that the hidden labelled-by label stays out of the AT-SPI tree.

Linux return-to-translator reload, final read (2026-12-02, MERGE): follow-ups: rust/linux/src/documents/smoke.rs line 64 calls bare run(), so a test-name filter makes it pass without its checks (the history smoke had the same, fixed); no smoke covers the return from Documents; pre-existing difference: after Reopen in editor, Electron's remount restores the persisted language pair over the reopened one, while the Linux app persists the reopened pair (rust/linux/src/controller.rs about line 256).

Linux smoke follow-ups, final read (2026-12-02, MERGE): rust/linux/src/settings/smoke_field_visibility.rs measures the Saved toast from when it is first seen, after a wait of up to 25 s for the rows to hide, so under load it can miss the start and fail the 1.5 s minimum: record the select time and measure from there; smokes outside that change still use worker lane names in temp folders and app IDs (smoke_names.rs, smoke_rows.rs, smoke_reset_edits.rs, reset_smoke.rs, settings/smoke_return_rows.rs, smoke_translate_rows.rs, core_port_tests.rs); the names and rows smokes now see only shown nodes, as the runner does, so a mislabelled widget on a hidden page no longer fails them.

Linux documents names, final read (2026-12-02, code MERGE): follow-ups: in the unavailable state the message sits outside the status-role group (Electron keeps role=status and aria-live in every state; the parity matrix lists it); documents/smoke_a11y_names.rs does not check the drop hint in the no-file state; documents/smoke_a11y_lifetime.rs has no positive control (a default log handler may miss structured GTK criticals) and does not cover the main window's error-detail label.

Linux accessible names on the GTK 4.6 floor (2026-12-02, evidence run on Ubuntu 22.04 with GTK 4.6.9 and libadwaita 1.1.7): the exact names are not met there yet: a label with a labelled-by helper exposes its visible text followed by the helper's text ("Unknown error Error category", likewise Full error detail and Translating document) and GetText on labels is empty; the status-role group inside the capability box announces GTK's fallback name "AdwPreferencesGroup"; GtkMessageDialog buttons made with add_button (close_gtk.rs) have doubled names ("Quit Quit"). The unmodified AT-SPI smokes and the runner fail on 4.6 because it reports no SHOWING state below the frame; a visibility test with Component extents makes them pass except for the three label names. L14 takes the doubled names and tries an exact label name; S8 the visibility test. Where the run did not cover a claim (the parent commit on 4.6, whether status and generic roles take an author name there), it is not made.

GTK 4.6 runtime differences seen by the scenario runner (2026-12-02; runner only, the app works): picker widgets (GtkMenuButton for Translation provider, Source and Target language) expose AT-SPI role button, on 4.14 combo box; AdwComboRow popovers do not open through the runner (the row is found, expanded=false, the center-click point does not land); the GtkFileChooserDialog is exposed as a filler (Modal, Visible, no SHOWING), on 4.14 a dialog; a label's name is its visible text followed by the author's name and GetText is empty (see above). The runner adapts to the visibility state on both runtimes (one rule per session); adapting to the three differences above is S10. Non-blocking notes from the final read of the visibility change: require two agreeing samples before the extents rule is fixed for a session; samples cover every app on the session bus, not only this app's tree; hidden stack pages and clipped nodes are assumed to have 0x0 extents, not proven; the app reader visits below rejected nodes; the removed list-item role test has no replacement.

GTK 4.6 label names, what was tried (L14, 2026-12-02; role, Name, GetText on 4.6 and on 4.14): today's helper plus labelled-by: "Visible A Cand A"/empty and "Cand A"/"Visible A"; author label property alone: "Visible B"/empty and "Visible B"/"Visible B" (set_label overwrites the property on both); author property plus relation: "Visible C"/empty and ""/"Visible C"; build-time label and property: "Cand D"/empty and "Cand D"/"Visible D" (exact on both, but the text is nowhere in the 4.6 tree and a dynamic label cannot use it); a named box around the label: "Cand E" panel with "Visible E" label on 4.6, but on 4.14 the name leaves the label; a build-time label with a relation: "Visible G"/empty and ""/"Visible G". Not usable at the floor: re-setting the author property after each text change (Accessible::update_property needs GTK 4.10). The label names therefore stay as they are on 4.6 (visible text followed by the author's name). The close dialog's doubled button names are fixed (the same change). The doubled-names item and the label-name alternative are closed; the app change is the close dialog's.

Linux runner history and settings slice, final read (2026-12-02, MERGE): follow-up: configure_provider (rust/scenario-linux/src/exec.rs) applies a settings patch through a full Core (opening the scenario's history database) while the app may still be running, then restarts it; stop the app first, patch, then start it.

Settings store candidates (worker report, 2026-11-30; to triage once the store merges):

1. `electron/main/pick-file.ts:61` - `ENOENT` maps to `permission-denied`; a missing file is reported as a permission problem.
2. `electron/services/settings/store.ts:305-309` - any read failure other than ENOENT (EACCES, EMFILE: `store.ts:253-258` only treats ENOENT as absent) silently falls back to defaults in memory; the next save rewrites the user's good file with defaults. Silent data loss with no user signal.
3. `electron/services/settings/store.ts:236-240` with `shared/schemas/settings.ts:84` and `shared/schemas/provider-settings.ts:36-53` - default objects are module-level constants shared by reference across store instances and merges (spreads are shallow); a consumer mutating a returned object corrupts the shared defaults.
4. `shared/schemas/settings.ts:21` - shortcut validation hardcodes platform `'linux'`; on macOS `CommandOrControl` validates against ctrl structure while at runtime it resolves as meta.
5. `electron/services/settings/store.ts:312-331` - `save()` persists the raw merged object (only `.success` checked): the on-disk file can carry unknown `app.*` keys and untransformed `targetHistory` (duplicates, over the cap) that memory discards at next load; disk and state intentionally disagree (research `ipc-storage.md` section 5 trap 4).
6. `electron/services/settings/store.ts:298-302` - a future `schemaVersion` (2+) loads, is forced to 1 in memory, and the next write silently downgrades the file's version; no forward-compat refusal (trap 5).
7. `electron/services/settings/store.ts:224-232` - quarantine is best-effort with a millisecond stamp and swallowed errors; two corruptions in the same millisecond lose one copy.
8. `electron/services/settings/handlers.ts` / registration (`ipc-storage.md` section 2) - no zod validation of `settings:update` payloads at the IPC boundary, against AGENTS.md security rule 7.


The quick-translate overlay below stays after cutover (owner S13); every other item is fixed in the Rust core or the native apps when that module is ported.

- After cutover: quick-translate overlay (spec 10.2); the native apps copy the shipped main-window path (owner S13).
- `translation:cancel` does not abort the provider request.
- `tls_error` is never emitted; certificate failures surface as network errors.
- Spec 10.1 output-pane controls (replace input with output, last translated time) are missing.
- Spec 10.1 rule 7: translation runs with target `en` when none is selected.
- Spec 10.3 copy-source / copy-translation buttons in history are missing; "Clear All" has no confirmation.
- Spec 13.3 settings missing: launch at startup, default target language, open-main-window shortcut, diagnostic logs.
- Shortcut recorder "Clear shortcut" cannot clear.

macOS hosted unit tests (2026-12-02): AppKit moved the titled stage window of the hosted tests back onto the screen; AccessibilityHostingProbe's OffscreenStageWindow now keeps it off screen. ShotCapture's window has the same pull-back and is used only when screenshots are captured.

Facts that left the code with its comments (R23, 2026-12-03): the core calls CoreEvents while it holds its settings write lock, so an event handler must never call settings_update or settings_reset on the same thread and hands the work over instead; on_quick_translate_text is its own trait because UniFFI 0.33 rejects default method bodies on exported callback traits; chord text arrives on a bridge runtime thread and quick_translate_now text on the calling thread; the keyring crate has no macOS lookup that answers presence without reading the password, so contains is a fetch there; a corrupt secrets.json may be set aside and rebuilt because it holds only lastUpdated values.
