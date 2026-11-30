# RN-03: macOS app - UniFFI, Swift build from CLI, XCUITest, minimum OS, packaging, secrets

Research for building the native macOS app (SwiftUI/AppKit) on the Rust core through UniFFI, driven entirely from the command line, with UI tests. Read with `rust/DECISIONS.md` (ADR-001, ADR-002, ADR-007, ADR-009, ADR-010) and `rust/MAP.md` (RN-21, RN-25, RN-32).

## Method and access limits (read first)

This run could not reach most outside sources. Everything below is either a `path:line` in this repo, a UniFFI page fetched through ctx7 (URLs given), or an explicit `not found`. Do not upgrade a `not found` into a fact without re-running the lookups.

- `WebSearch` / `WebFetch`: no such tool in this session (`ToolSearch` returned no matches for them).
- ctx7 (`npx ctx7@latest`): 3 calls succeeded (1 `library` for uniffi, 2 `docs` for `/mozilla/uniffi-rs`), then every further call failed with `✖ Monthly quota reached. You'll receive 20 bonus API requests tomorrow. Upgrade to Context7 Pro for uninterrupted access and higher limits: https://context7.com/plans`. The xcodegen, Electron and keyring lookups never ran.
- Not reachable this run at all: crates.io, GitHub releases pages, Apple developer docs, docs.rs. So: no current-version + release-date checks (brief item), no Apple API availability checks, no Electron platform-support check. These are marked `not found` per section, not guessed.
- Machine facts, from the task brief: Xcode 26.4.1 and 16.4 installed; xcodegen and tuist not installed. Nothing was executed on this machine except ctx7.
- Local files opened: `electron-builder.yml`, `package.json`, `docs/packaging.md`, `docs/apple-signing.md`, `docs/install.md` (targeted), `docs/opentranslate-desktop-spec.md` (targeted), `build/entitlements.mac.plist`, `rust/DECISIONS.md`, `rust/MAP.md`, `docs/rust-next/STATE.md`, `docs/rust-next/MEMORY.md`.

---

## (a) UniFFI: bindings, async, cancellation, callbacks, errors, threading

### Findings

1. Library identity. `/mozilla/uniffi-rs`, `Source Reputation: High`, `Benchmark Score: 67.55`, description: "UniFFI is a multi-language bindings generator for Rust. It compiles Rust code into shared libraries and generates foreign language bindings for Kotlin, Swift, Python, and Ruby." ctx7 `library` listed `Versions: v0.32.2, v0.29.5, v0.31.2, v0.28.3, v0.33.0`. Current published version and release date: `not found`, crates.io and GitHub releases were unreachable this run.
   Source: ctx7 library search output, /mozilla/uniffi-rs.
2. Both API styles exist. Proc-macro side: `#[uniffi::export]`, `#[derive(uniffi::Error)]`, `#[uniffi::export(async_runtime = "tokio")]` (URLs below). UDL side: "Generate Swift bindings from a single UDL file. Output appears in src/math.swift." with `cargo run --bin uniffi-bindgen generate src/math.udl --language swift`. Which style the book recommends today: `not found` (book pages beyond quota).
   Source: https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/tutorial/foreign_language_bindings.md
3. Async export to Swift, and threading when the core uses tokio. The book's async overview: "The fundamental issue here is that UniFFI can't rely on a Rust async runtime. We don't want to force library authors into a particular runtime. Furthermore, we want to allow library authors to not use a runtime at all and instead to integrate with the runtime of the application using the library. To accomplish this, UniFFI piggybacks off the runtime from the foreign bindings. The generated Rust code schedules work using callbacks provided by the foreign bindings." Per exported async fn, UniFFI generates 4 scaffolding functions: one returning a `RustFuture` handle, plus `rust_future_poll`, `rust_future_complete`, `rust_future_free` (names prefixed `uniffi_[module_prefix]_` in reality). Consequence: the Swift side drives the Rust future with Swift concurrency; a tokio runtime inside the core stays the core's private business, and the export attribute `async_runtime = "tokio"` is what lets an exported async fn use tokio machinery like `tokio::time::sleep`: `#[uniffi::export(async_runtime = "tokio")]`.
   Sources: https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/internals/async-overview.md ; https://github.com/mozilla/uniffi-rs/blob/main/fixtures/futures/src/lib.rs
4. Cancellation. Low-level FFI: `type ForeignFutureDroppedCallback = extern "C" fn(u64);` with a struct carrying `callback_data: u64` and `callback`. The book: "The callback receives a u64 data value and is called when the Rust future is dropped. Languages that don't support cancellation can ignore this field by not setting a value." For callback-interface (foreign) async methods the same mechanism appears as a third out-argument `foreign_future_dropped_callback`: "If the foreign bindings set this, it will be called when the Rust future is dropped. This is used to handle cancellation for languages that support it." So cancellation = the Rust future is dropped. How Swift triggers that drop (Swift `Task` cancellation semantics on the generated wrapper): `not found` this run.
   Source: https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/internals/async-ffi.md
5. Events from core to UI (callback interfaces / foreign traits). Generated Swift for a callback interface builds a C vtable whose methods look up the Swift implementation in a handle map; the ctx7 summary of the template: "Generated callback vtables retain callback implementations in a Swift handle map: uniffiFree removes the handle when Rust drops the callback, and uniffiClone creates another handle for ownership transfer. For throwing callbacks, sync methods route through uniffiTraitInterfaceCallWithError and async methods through uniffiTraitInterfaceCallAsyncWithError, using lowerError to serialize the callback error into the Rust call status/result." A missing handle raises `UniffiInternalError.unexpectedStaleHandle` inside the generated code. Foreign methods may be sync or async (`droppedCallback` is passed to `uniffiTraitInterfaceCallAsync` when async).
   Source: https://github.com/mozilla/uniffi-rs/blob/main/uniffi_bindgen/src/bindings/swift/templates/CallbackInterfaceImpl.swift
6. Errors to Swift. "Defines an error enum with the `uniffi::Error` derive, exposing variant fields to foreign code. Use this type as the `E` in a `Result<T, E>` return type of an exported function; the generated foreign function returns `T` and throws the error on `Err(e)`."
   Source: https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/proc_macro/errors.md
7. Records and enums. `not found` this run (book pages not fetchable). UniFFI is described as generating bindings from Rust types (finding 1), but the exact `Record`/`Enum` derives were not opened; verify before writing the port map.
8. Swift binding generation and static lib / xcframework. From the iOS example app: a custom Xcode build rule "that runs the uniffi-bindgen binary on each .udl file to generate Swift and C header scaffolding": `$HOME/.cargo/bin/cargo run -p uniffi-bindgen -- generate "$INPUT_FILE_PATH" --language swift --out-dir "$DERIVED_FILE_DIR"`. "The build script automatically builds a static library (note: this requires rustc 1.64 or newer)" with a plain `[lib] name = "uniffi_todolist"` Cargo.toml entry. XCFramework support: "Command to generate an XCFramework-compatible modulemap using the --xcframework flag in addition to --modulemap": `cargo run -p uniffi-bindgen-swift -- target/release/mylibrary.a build/swift/Modules --xcframework --modulemap --modulemap-filename mymodule.modulemap`. Concrete steps for a mac app linking a static lib into an app target (beyond what the example shows): `not found`; the example is an iOS project.
   Sources: https://github.com/mozilla/uniffi-rs/blob/main/examples/app/ios/README.md ; https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/swift/uniffi-bindgen-swift.md

### Recommendation

- Pin one `uniffi` version in `rust/ffi` (ADR-009 puts UniFFI bindings in `rust/ffi`, `rust/DECISIONS.md:51`); re-check the crates.io latest before the first commit (blocked this run).
- Use proc-macros for the core surface: the exported surface mirrors the IPC registry (ADR-001 "The core's public API takes the place of the IPC channel registry", `rust/DECISIONS.md:9`), and proc-macros keep contract and implementation in one file the agents can read as text. Reconsider only if a book recommendation or a limitation turns up against this.
- Error enums: one UniFFI error enum carrying the shared error categories, so parity compares "the error category and user-facing message text exactly" (`rust/DECISIONS.md:24`).
- Events (shortcut fired, document progress): a callback-interface trait implemented in Swift, registered once at app start; document progress may want an async foreign method only if the book confirms async callbacks are stable, else a plain sync `onProgress(...)` method.
- Async: exported fns as `async fn`, core-internal tokio untouched, `async_runtime = "tokio"` where an exported fn drives tokio futures. `translation:cancel` becomes: Swift keeps the Task, cancels it, core sees the future dropped. Make the drop path cancel-safe in the core.
- Ship as a static lib per arch (`aarch64-apple-darwin`, `x86_64-apple-darwin`) plus generated Swift sources in a Swift module; use the `--xcframework --modulemap` path only if the Xcode project ends up consuming a binary framework rather than sources + lib.

### Traps

- The generated Swift handle map for callbacks can go stale: calling after Rust dropped the implementation hits `unexpectedStaleHandle` (finding 5). Keep strong Swift references to callback implementations for their whole lifetime; do not pass closures that get deallocated.
- Cancellation is "future dropped" (finding 4). A Rust method with non-cancel-safe side effects (half-written history row, half-picked document job) misbehaves when Swift cancels. Audit every exported async fn for drop-safety, matching the app rule "latest translation request wins state; cancel stale in-flight requests".
- Version skew: the Swift bindings are generated by a generator that must match the crate version in the shipped library; with agents editing Cargo and build scripts separately, a stale `uniffi-bindgen` risks generating bindings that no longer match the runtime shipped in the lib. Regenerate bindings in the same build script that compiles the lib.
- The static-lib note carries a hard floor: "requires rustc 1.64 or newer" (finding 8); the core's own MSRV decision (MAP open question territory, `rust/MAP.md:80`) must stay above it.

---

## (b) Project setup: SwiftPM vs hand-kept .xcodeproj vs xcodegen/Tuist

### Findings

1. Machine facts from the brief: Xcode 26.4.1 and 16.4 are installed; xcodegen and tuist are not installed. (Adopting either needs a one-time install on the build Mac; ADR-007 makes the owner's Mac and GitHub Actions macOS runners the gate of record, `rust/DECISIONS.md:41-43`.)
2. Whether SwiftPM can produce a runnable `.app` bundle and host an `XCUITest` UI-test target from `xcodebuild`/`swift test` on macOS: `not found`. Apple docs unreachable; no source opened this run. Do not decide this from memory.
3. xcodegen / Tuist behavior (manifest keys, test-target support, output determinism): `not found`. The ctx7 lookup died on quota before any call landed.

### Recommendation

Recommend **xcodegen with a committed `macos/project.yml`** for a repo where agents edit text and every build runs from the CLI: one declarative YAML file is the whole project, `xcodebuild` consumes the generated project, and the generated `.xcodeproj` never lands in git, so agents never hand-merge a `project.pbxproj`. Fallback if xcodegen's test-target support turns out weak: keep a hand-maintained `.xcodeproj` under strict review, accepting the pbxproj churn risk.

Before adopting, verify from primary sources (next networked run): (1) xcodegen emits a UI-testing target that `xcodebuild test -only-testing:` accepts; (2) how UI-test targets reference the app target; (3) how to set `LSMinimumSystemVersion`-equivalent build settings from the manifest. These three checks gate the choice. SwiftPM stays out unless its UI-test story verifies out - a pure-SwiftPM layout would otherwise be the least tooling.

### Traps

- A generated-but-committed `.xcodeproj` (xcodegen output in git) re-creates the pbxproj-merge-conflict problem the tool is meant to solve. Generate in the build step, ignore in git.
- Two Xcodes installed (26.4.1, 16.4): CLI builds follow `xcode-select` unless scripts pass `-development`/`DEVELOPER_DIR` explicitly; scripts that do not pin one will not be reproducible across the owner's Mac and CI runners. Dependency on local toolchain state.
- Tuist brings its own versioned daemon/toolchain; adopting it pins the build Mac and the CI image to that tool too. If xcodegen fails the checks, weigh that cost before defaulting to Tuist.

---

## (c) XCUITest for a macOS SwiftUI app from the CLI

### Findings

1. XCUITest is the chosen scenario-layer runner: "the spec's E2E scenarios as one list, run on Electron (Playwright), macOS (XCUITest), Linux (AT-SPI), against the same fake provider; results in one parity matrix" (`rust/DECISIONS.md:23`). Task RN-25 owns it (`rust/MAP.md:57`).
2. Electron's current equivalents give the pattern to copy: the packaged smoke test launches with "a fresh `--user-data-dir` in the OS temp dir" and keeps off the OS keyring with `--use-mock-keychain` / `--password-store=basic`; the env var `OPENTRANSLATE_PACKAGED_APP` points the test at a built artifact (`docs/packaging.md:152-171`).
3. What the scenarios must assert on macOS (from the spec, so tests can target real UI promises): the quick-translate overlay "appears above the active application", "Overlay closes on `Esc`.", it "remembers the last used target language", overlay open target "under 250 ms excluding network latency" (`docs/opentranslate-desktop-spec.md:236-259`, `:546`).
4. Accessibility identifier semantics, launch-argument and environment passing from `XCUIApplication()`, TCC/automation permission prompts, logged-in-GUI requirement on headless CI runners: all `not found`. Apple docs and XCTest docs unreachable this run; treat "the test session needs a logged-in GUI user and one-time automation permission grants" as a named dependency on macOS automation permissions (TCC), to be verified, not stated.

### Recommendation

- Give every control an `accessibilityIdentifier` at the view layer, named in a shared scenario table so all three platforms key the same scenarios off the same ids (ADR-003 keeps one scenario list).
- Point the app at fakes through environment, not code branches: an env override for the provider base URL plus a data dir (mirror of the Electron temp-profile trick, finding 2). Design note, not verified behavior: `xcodebuild test` passes the test runner's environment to the launched app is widely relied on but was not sourced this run; verify with `launchEnvironment`/`launchArguments` on first spike.
- Run tests via `xcodebuild test -only-testing:` from the CLI so the same command works locally and on the GitHub macOS runners that are the gate of record (`docs/packaging.md:209-213`, ADR-007).
- Keep the UI layer free of provider ids in the test path: capability-gated document flow must be assertable against the fake provider's reported capability, exactly as Electron does, or the parity matrix lies.

### Traps

- Keychain prompts will block UI tests: the Electron suite explicitly avoided a macOS Keychain prompt for "OpenTranslate Desktop Safe Storage" (`docs/packaging.md:156-158`); a Swift app with the keyring crate can hit an equivalent prompt on first keychain write during tests. Dependency on macOS keychain access rules; give tests a vault override or a pre-authorized test keychain.
- The overlay scenario needs global-shortcut reach and a frontmost-app context (spec 10.2); XCUITest driving hotkeys and checking a panel "above the active application" is exactly where flake lives. Verify the overlay can also be opened through a menu command purely for test reach.
- `xcodebuild test` on CI runners without a GUI session: named dependency, verify per runner type before relying on it (finding 4).

---

## (d) Minimum macOS version

### Findings

1. Today's Electron config sets no floor: the mac block is `electron-builder.yml:30-40` (`appId`, icon, dmg target, category, `identity: '-'`, `extendInfo: LSFileQuarantineEnabled: true`, `hardenedRuntime: false`, `gatekeeperAssess: false`, `notarize: false`); no `minimumSystemVersion` key exists (repo-wide grep found the string in no file). So the Electron app ships with whatever default electron-builder applies, and that default itself is `not found` (electron-builder docs unreachable).
2. Electron 44's supported macOS range: `not found`. Dependency: Electron's platform-support documentation (and Chromium's floor). `package.json:58` pins `"electron": "^44.9.3"`; that is the only local fact.
3. Apple API availability per macOS 13/14/15 - Observation (`@Observable`), `MenuBarExtra`, the `Settings` scene, SwiftUI-hosted `NSPanel` overlays, newer window APIs: all `not found` as facts, Apple docs unreachable this run. What these APIs are for is set by the product spec instead: menu bar + tray work (`rust/MAP.md:14` inventory line "quick-translate, shortcuts, windows, tray, menus"), the overlay (spec 10.2), settings screen.
4. Local OS-behavior data points: Gatekeeper control-click bypass "works" only "On macOS 14 and earlier" (`docs/install.md:46`); macOS 15 Sequoia "no longer allows Control-click bypass for unsigned apps" (`docs/apple-signing.md:251`); CI builds mac on `macos-latest` and `macos-26-intel` runners (`docs/packaging.md:14-15`); mac x64 can be smoke-tested on Apple Silicon "under Rosetta" (`docs/packaging.md:176-177`). ADR-002 targets: "macOS (arm64, x64)" (`rust/DECISIONS.md:14`).

### Recommendation

The version decision cannot be made from evidence yet; `rust/MAP.md:80` lists it as an open question waiting on exactly this research, and the network half of this research failed. Proposed path: on the next run with Apple docs reachable, build one table (API in brief vs `@available` annotation from developer.apple.com) and pick the floor that satisfies: Observation-based state or the chosen observation pattern, `MenuBarExtra` for the menu-bar item (RN-24), a `Settings` scene (RN-23), an overlay path for the quick-translate panel (RN-24). The Rust toolchain floor for `aarch64-apple-darwin`/`x86_64-apple-darwin` targets is a second, independent floor to check (dependency: rust platform support docs).

### Traps

- Choosing the floor from memory is how this repo would end up shipping a target that cannot run on a runner that is fine today: current CI only proves macOS 26 runners (`docs/packaging.md:14-15`).
- A higher floor quietly drops real users: the Electron build today carries no declared floor at all (finding 1), so the Rust app's floor could be stricter than what users experience now; say it out loud in the ADR when picked.
- x64 slices exist only for Intel macs and Rosetta smoke tests (finding 4); an arm64-only floor temptation conflicts with ADR-002 until the owner amends it.

---

## (e) Packaging: Info.plist, ad-hoc signing, dmg, later notarization

### Findings

1. Today's config to port: dmg target only, `identity: '-'`, `hardenedRuntime: false`, `gatekeeperAssess: false`, `notarize: false`, `LSFileQuarantineEnabled: true` (`electron-builder.yml:30-40`); dmg unsigned (`electron-builder.yml:41-42`).
2. What ad-hoc signing achieves here, per this repo's own packaging doc: "Ad-hoc signing seals `Info.plist` and every resource, so a quarantined download gets the regular \"cannot verify\" prompt with **Open Anyway** instead of \"damaged\" (an unsealed bundle with only the linker's ad-hoc executable signature fails `codesign --verify --deep --strict` with \"code has no resources but signature indicates they must be present\")." (`docs/packaging.md:281-286`). Verification runs `codesign --verify --deep --strict` on every mac target (`docs/packaging.md:110-112`).
3. User-facing bypass that packaging must keep working: "open it once, then **System Settings → Privacy & Security → Open Anyway**, or run `xattr -dr com.apple.quarantine \"/Applications/OpenTranslate Desktop.app\"`" (`docs/packaging.md:312-314`); on "macOS 14 and earlier" control-click **Open** works (`docs/install.md:46`), on "macOS 15 Sequoia" it does not (`docs/apple-signing.md:251-253`).
4. Notarization delta, fully documented locally: requires Developer ID Application cert (`docs/apple-signing.md:37-43`; "Mac App Distribution" / "Mac Installer Distribution" are App Store only, `docs/apple-signing.md:51-52`), hardened runtime is "mandatory" (`docs/apple-signing.md:131`), entitlements in `build/entitlements.mac.plist` - file exists, contains exactly `com.apple.security.cs.allow-jit`, `com.apple.security.cs.allow-unsigned-executable-memory`, `com.apple.security.cs.disable-library-validation`, `com.apple.security.network.client` (`build/entitlements.mac.plist:5-11`); app-specific password (`docs/apple-signing.md:86-97`); manual flow `xcrun notarytool submit ... --wait`, `xcrun notarytool log <submission-id> ...`, `xcrun stapler staple` (`docs/apple-signing.md:197-214`); `spctl --assess --type execute --verbose` (`docs/apple-signing.md:244`); "Apple retired `xcrun altool` in November 2023. All notarization must use `notarytool`." (`docs/apple-signing.md:254-255`); never commit certs (`docs/apple-signing.md:258-259`).
5. Raw `hdiutil` command shape and `codesign --sign -` flag details for a hand-rolled Swift bundle: `not found` (Apple CLI docs unreachable). electron-builder produces today's dmg (dependency: electron-builder internals), which disappears with the port.

### Recommendation

For the Swift app, match today's posture: ad-hoc seal the whole bundle after embedding everything (`codesign --force --deep --sign - OpenTranslate.app` as the intent; verify flag order against Apple docs first, finding 5), keep the dmg step a plain folder-image creation, and port the `codesign --verify --deep --strict` gate into the new packaging verify script (RN-32, `rust/MAP.md:74`) so the "damaged" class of bug stays caught as it is now (`docs/packaging.md:281-286`, `:111-113`). Info.plist minimum for this app: `CFBundleIdentifier` (reuse `com.opentranslate.desktop`), `CFBundleName`/`CFBundleDisplayName`, `CFBundleShortVersionString` + `CFBundleVersion`, `LSMinimumSystemVersion` (once (d) decides), `LSApplicationCategoryType: public.app-category.productivity` (today: `electron-builder.yml:34`), `NSHumanReadableCopyright` (today `electron-builder.yml:3`), `LSFileQuarantineEnabled: true` to keep the download quarantine behavior (`electron-builder.yml:36-37`). Exact required-key set: verify against Apple's bundle-structure doc. With the core linked statically (section (a) recommendation), the app has one Mach-O to seal; no per-.dylib signing loop. When notarization lands later (B-032): real Developer ID, hardened runtime on, entitlements file already on hand, staple the ticket; the local doc already describes every step.

### Traps

- Hardened runtime with library validation on breaks loading libs signed by a different team; the current entitlements already carry `com.apple.security.cs.disable-library-validation` (`build/entitlements.mac.plist:9-10`). A Swift app that reuses these entitlements inherits that hole; drop that key when no Electron helper needs it.
- An unsigned (not even ad-hoc) bundle reads as "damaged" to Gatekeeper, the exact failure this repo documents (`docs/packaging.md:284-286`); CI must run the seal check or ship breakage silently.
- On Sequoia the manual bypass users rely on shrinks to System Settings only (finding 3): an unnotarized build stays installable but the README instructions change per OS; install.md needs a rewrite at cutover, not before.
- `CSC_FOR_PULL_REQUEST=true` is electron-builder lore (`docs/packaging.md:287-289`); do not carry it into the Swift pipeline, sign unconditionally there.

---

## (f) Secrets: keyring crate in the core vs Security.framework in Swift

### Findings

1. The binding rule: "the core never hands a secret to a UI (no get-secret in the FFI, as there is no `secrets:get` channel)" (`rust/DECISIONS.md:55`, ADR-010). Today there is no `secrets:get` IPC channel at all (AGENTS.md IPC table; Security Rules "No `secrets:get` IPC channel exists or will exist").
2. Where keys go: "API keys move to macOS Keychain / Secret Service (libsecret); the user re-enters a key once. Electron safeStorage blobs are not decrypted." (`rust/DECISIONS.md:34`, ADR-005).
3. Electron's own test history shows the prompt class to avoid in UI tests: keychain access prompt for "OpenTranslate Desktop Safe Storage" (`docs/packaging.md:157-158`).
4. keyring crate (apple-native backend, APIs, access-control behavior): `not found`, crates.io/docs.rs unreachable this run. Security.framework in Swift: `not found`, Apple docs unreachable. Neither side's real capabilities were opened, so no comparative claims are made.

### Recommendation

Keychain access belongs in the Rust core (via the keyring crate or equivalent), not in Swift. Reason from the opened rule, not from crate facts: ADR-010 requires the secret to never cross the FFI toward the UI, so the lookup must happen on the core side at call time; a Swift-side vault would force secrets across the boundary for every provider call, or duplicate provider logic outside the core. One core-side vault also gives the Linux app (libsecret, ADR-005) and the harness the same code path, and keeps the parity matrix's provider-request comparisons honest ("presence of auth" is compared per call, `rust/DECISIONS.md:24`). The UI does only: set (write-through once, at the settings form), delete, and a "secret present?" boolean, mirroring today's `secrets:set` + `secrets:test` channels with no `secrets:get`. Before adopting, next run must verify: keyring crate current version, macOS backend semantics, access-control/prompt behavior for ad-hoc signed apps.

### Traps

- Keychain item access is bound to the calling binary's identity in ways this run could not source: ad-hoc signatures, rebuilds between CI and local, and the test runner's binary could each surface prompts. Dependency on macOS keychain access rules; spike it early on the owner's Mac with the same signing posture RN-32 ships.
- A `secret_present: bool` FFI can still leak via error text ("key *** failed: <secret>") - the core's redaction rule covers this: "logs redact secrets and translation content by default" (`rust/DECISIONS.md:55`).
- The migration path must load an old settings file that still contains an encrypted Electron blob without error and report the key as missing (ADR-005 consequence, `rust/DECISIONS.md:35`); test that at the FFI boundary, in Swift, not only in cargo tests.

---

## Brief corrections

- Brief vs code: no contradiction. Verified: mac block is `electron-builder.yml:30-40` with `identity: '-'` (`:35`) and no `minimumSystemVersion` anywhere in the repo; `package.json:58` is `"electron": "^44.9.3"`.
- Docs vs code (code wins): `docs/apple-signing.md:6-7` says "Signing is disabled (`identity: null` in `electron-builder.yml`)", but the actual config is `identity: '-'` (`electron-builder.yml:35`) - ad-hoc signing is on. The guide's header note is stale; packaging.md and the yml agree with each other.

## Proposed layout

Repo additions (ADR-009: "`macos/`: the Swift app", `rust/DECISIONS.md:51`):

```text
rust/ffi/                 # uniffi bindings crate, builds the static lib (crate type staticlib + rlib)
macos/
  project.yml             # xcodegen manifest (pending (b) verification; fallback: checked .xcodeproj)
  OpenTranslate/          # SwiftUI app target: App scene, panes, history/settings/documents, overlay, menu bar
    Bridge/               # Swift wrappers around the generated UniFFI module (object lifecycle, callback owners)
  OpenTranslateUITests/   # XCUITest scenario targets, ids from the shared scenario table
  Scripts/
    build-core.sh         # cargo builds both Apple targets + uniffi-bindgen Swift output
    make-dmg.sh           # hdiutil dmg of the built .app (flag set to verify)
  .gitignore: OpenTranslate.xcodeproj/, build/, generated Swift bindings/
```

Build and test commands (proposed; each still unverified on this machine per the no-run rule, and `not found` parts marked above):

```bash
# core for both Apple slices, from rust/
cargo build --release -p opentranslate-ffi --target aarch64-apple-darwin
cargo build --release -p opentranslate-ffi --target x86_64-apple-darwin
# bindings: exact proc-macro-mode invocation not retrieved this run; shape is
cargo run -p uniffi-bindgen -- generate --library <staticlib per target> --language swift --out-dir macos/OpenTranslate/Bridge/Generated
# project
xcodegen generate --spec macos/project.yml
# build + seal, ad-hoc, like today
xcodebuild -project macos/OpenTranslate.xcodeproj -scheme OpenTranslate -configuration Release -derivedDataPath build build
codesign --force --deep --sign - build/Build/Products/Release/OpenTranslate.app
codesign --verify --deep --strict build/Build/Products/Release/OpenTranslate.app
# UI tests (single-scenario run shown)
xcodebuild test -project macos/OpenTranslate.xcodeproj -scheme OpenTranslate -only-testing:OpenTranslateUITests \
  -destination 'platform=macOS'
# dmg
macos/Scripts/make-dmg.sh   # hdiutil create over the signed .app
```

## Open questions for the owner

1. (b) tool: adopt xcodegen (needs `brew install xcodegen` on the build Mac + CI image) or keep a hand-maintained `.xcodeproj`? Recommendation is xcodegen pending the three checks in (b).
2. (d) floor: no evidence reachable this run. Accept a re-run of the Apple-docs lookups before the floor is picked, or have the owner state the floor (and drop whichever UI features it excludes)?
3. (e) notarization: stay ad-hoc like today's `identity: '-'` product through cutover (RN-32 default), or buy a Developer ID and wire `notarytool` from day one, given Sequoia removes the old bypass (`docs/apple-signing.md:251`)?
4. (f/c) test vault: may XCUITest runs touch the real user Keychain on the owner's Mac, or should the app build under test take a file-backed fake vault compiled in only for a test configuration?
5. Network access for research runs: restore ctx7 (login / `CONTEXT7_API_KEY`, per the quota error's own advice) or enable web-capable tools in the session; this brief's version/date checks were impossible without one of the two.
