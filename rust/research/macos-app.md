# RN-03: macOS app - UniFFI, Swift build from CLI, XCUITest, minimum OS, packaging, secrets

Research for building the native macOS app (SwiftUI/AppKit) on the Rust core through UniFFI, driven entirely from the command line, with UI tests. Read with `rust/DECISIONS.md` (ADR-001, ADR-002, ADR-007, ADR-009, ADR-010) and `rust/MAP.md` (RN-21, RN-25, RN-32).

## Method and access limits (read first)

2026-11-30 verification pass: every outside claim below was re-checked with direct read-only documentation fetches (`curl -sS --max-time 30 -A 'docs-lookup'`) against crates.io, the UniFFI book (mozilla.github.io/uniffi-rs) and its raw GitHub files, docs.rs, developer.apple.com (JSON form), electronjs.org, the Electron GitHub repo, github.com/yonaskolb/XcodeGen and github.com/tuist/tuist; URLs per finding, full list in the Verification log. Claims that stayed `not found` carry a one-line reason. The earlier writing run had ctx7 quota loss and no network to the other hosts; its access notes are dropped here.

- Machine facts, from the task brief: Xcode 26.4.1 and 16.4 installed; xcodegen and tuist not installed. Nothing was executed on this machine in either run.
- Local files opened: `electron-builder.yml`, `package.json`, `docs/packaging.md`, `docs/apple-signing.md`, `docs/install.md` (targeted), `docs/opentranslate-desktop-spec.md` (targeted), `build/entitlements.mac.plist`, `rust/DECISIONS.md`, `rust/MAP.md`, `docs/rust-next/STATE.md`, `docs/rust-next/MEMORY.md`.

---

## (a) UniFFI: bindings, async, cancellation, callbacks, errors, threading

### Findings

1. Library identity. `/mozilla/uniffi-rs`, `Source Reputation: High`, `Benchmark Score: 67.55`, description: "UniFFI is a multi-language bindings generator for Rust. It compiles Rust code into shared libraries and generates foreign language bindings for Kotlin, Swift, Python, and Ruby." ctx7 `library` listed `Versions: v0.32.2, v0.29.5, v0.31.2, v0.28.3, v0.33.0`. Settled 2026-11-30: crates.io reports `"max_stable_version":"0.33.0"`, `"updated_at":"2026-11-25T20:54:16.427620Z"`, `"num_versions":69`.
   Sources: https://crates.io/api/v1/crates/uniffi ; ctx7 library search output, /mozilla/uniffi-rs.
2. Both API styles exist. Proc-macro side: `#[uniffi::export]`, `#[derive(uniffi::Error)]`, `#[uniffi::export(async_runtime = "tokio")]` (URLs below). UDL side: "Generate Swift bindings from a single UDL file. Output appears in src/math.swift." with `cargo run --bin uniffi-bindgen generate src/math.udl --language swift`. Which style the book recommends today: settled 2026-11-30 - the book recommends neither. Its front page: "UniFFI requires you to describe your interface via either proc-macros or in an Interface Definition Language (based on WebIDL) file." The proc-macro page still carries a stability warning: "⚠ Warning ⚠ This facility is relatively new, so things may change often. However, this remains true for all of UniFFI, so proceed with caution and the knowledge that things may break in the future." The raw GitHub manual paths cited here still resolve (checked: `docs/manual/src/proc_macro/errors.md` returned 200).
   Sources: https://mozilla.github.io/uniffi-rs/latest/index.html ; https://mozilla.github.io/uniffi-rs/latest/proc_macro/index.html ; https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/tutorial/foreign_language_bindings.md
3. Async export to Swift, and threading when the core uses tokio. The book's async overview: "The fundamental issue here is that UniFFI can't rely on a Rust async runtime. We don't want to force library authors into a particular runtime. Furthermore, we want to allow library authors to not use a runtime at all and instead to integrate with the runtime of the application using the library. To accomplish this, UniFFI piggybacks off the runtime from the foreign bindings. The generated Rust code schedules work using callbacks provided by the foreign bindings." Per exported async fn, UniFFI generates 4 scaffolding functions: one returning a `RustFuture` handle, plus `rust_future_poll`, `rust_future_complete`, `rust_future_free` (names prefixed `uniffi_[module_prefix]_` in reality). Consequence: the Swift side drives the Rust future with Swift concurrency; a tokio runtime inside the core stays the core's private business, and the export attribute `async_runtime = "tokio"` is what lets an exported async fn use tokio machinery like `tokio::time::sleep`: `#[uniffi::export(async_runtime = "tokio")]`.
   Sources: https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/internals/async-overview.md ; https://github.com/mozilla/uniffi-rs/blob/main/fixtures/futures/src/lib.rs
4. Cancellation. Low-level FFI: `type ForeignFutureDroppedCallback = extern "C" fn(u64);` with a struct carrying `callback_data: u64` and `callback`. The book: "The callback receives a u64 data value and is called when the Rust future is dropped. Languages that don't support cancellation can ignore this field by not setting a value." For callback-interface (foreign) async methods the same mechanism appears as a third out-argument `foreign_future_dropped_callback`: "If the foreign bindings set this, it will be called when the Rust future is dropped. This is used to handle cancellation for languages that support it." So at the FFI level cancellation = the Rust future is dropped. How the generated Swift reaches that drop: settled 2026-11-30 - for exported async fns it does not. The user guide's "Cancelling async code." section: "We don't directly support cancellation in UniFFI even when the underlying platforms do. You should build your cancellation in a separate, library specific channel; for example, exposing a cancel() method that sets a flag that the library checks periodically." The internals page describes a scaffolding hook (`rust_future_cancel`, "On the Rust side, this causes the future to be dropped"), but the shipped Swift wrapper template (`Async.swift`) contains no `withTaskCancellationHandler` and no `rust_future_cancel` call - cancelling a Swift `Task` around an exported async call does not touch the Rust future. The template's only `cancel()` is the foreign side: `uniffiForeignFutureDroppedCallback` removes the handle and calls `task.cancel()` when Rust drops a foreign async future. CHANGELOG records "Updated the async functionality to correctly handle cancellation (#1669)" under v0.25.0 (2023-10-18).
   Sources: https://mozilla.github.io/uniffi-rs/latest/futures.html ; https://mozilla.github.io/uniffi-rs/latest/internals/async-ffi.html ; https://raw.githubusercontent.com/mozilla/uniffi-rs/main/uniffi_bindgen/src/bindings/swift/templates/Async.swift ; https://raw.githubusercontent.com/mozilla/uniffi-rs/main/CHANGELOG.md ; https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/internals/async-ffi.md
5. Events from core to UI (callback interfaces / foreign traits). Generated Swift for a callback interface builds a C vtable whose methods look up the Swift implementation in a handle map; the ctx7 summary of the template: "Generated callback vtables retain callback implementations in a Swift handle map: uniffiFree removes the handle when Rust drops the callback, and uniffiClone creates another handle for ownership transfer. For throwing callbacks, sync methods route through uniffiTraitInterfaceCallWithError and async methods through uniffiTraitInterfaceCallAsyncWithError, using lowerError to serialize the callback error into the Rust call status/result." A missing handle raises `UniffiInternalError.unexpectedStaleHandle` inside the generated code. Foreign methods may be sync or async (`droppedCallback` is passed to `uniffiTraitInterfaceCallAsync` when async).
   Source: https://github.com/mozilla/uniffi-rs/blob/main/uniffi_bindgen/src/bindings/swift/templates/CallbackInterfaceImpl.swift
6. Errors to Swift. "Defines an error enum with the `uniffi::Error` derive, exposing variant fields to foreign code. Use this type as the `E` in a `Result<T, E>` return type of an exported function; the generated foreign function returns `T` and throws the error on `Err(e)`."
   Source: https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/proc_macro/errors.md
7. Records and enums. Settled 2026-11-30. Records: `#[derive(uniffi::Record)]` on a struct; fields may carry `#[uniffi(default = "hello")]` / `#[uniffi(default)]`; a record can be renamed in bindings via `#[uniffi(name = "RenamedRecord")]`; `#[uniffi::export]` works on an `impl` block for a record. Enums: `#[derive(uniffi::Enum)]`, including payload variants (`WithFields { foo: u8, ... }`) and explicit discriminants (`WithValue = 3`). Note on discriminants: in Swift the macro emits "public enum MyEnum { case foo case bar }", "which means you cannot use the platforms helpful methods like value or rawValue to get the underlying discriminants. Adding a repr will allow the type to be defined in the foreign bindings." (`repr(u8)`, `u16` -> `u64` supported).
   Sources: https://mozilla.github.io/uniffi-rs/latest/proc_macro/records.html ; https://mozilla.github.io/uniffi-rs/latest/proc_macro/enumerations.html
8. Swift binding generation and static lib / xcframework. From the iOS example app: a custom Xcode build rule "that runs the uniffi-bindgen binary on each .udl file to generate Swift and C header scaffolding": `$HOME/.cargo/bin/cargo run -p uniffi-bindgen -- generate "$INPUT_FILE_PATH" --language swift --out-dir "$DERIVED_FILE_DIR"`. "The build script automatically builds a static library (note: this requires rustc 1.64 or newer)" with a plain `[lib] name = "uniffi_todolist"` Cargo.toml entry. XCFramework support: "Command to generate an XCFramework-compatible modulemap using the --xcframework flag in addition to --modulemap": `cargo run -p uniffi-bindgen-swift -- target/release/mylibrary.a build/swift/Modules --xcframework --modulemap --modulemap-filename mymodule.modulemap`. Concrete steps for a mac app linking a static lib into an app target: settled 2026-11-30 except the mac-only details. The book has an "Integrating with Xcode" page: "Broadly, you will need to: Add a build phase to compile the Rust crate into a static lib and link it into your framework. Add a build phase to run uniffi-bindgen and generate the Swift bindings. Include the generated bridging header into your overall bridging header." It contradicts the iOS README's output location: "We recommend having it generate the output files somewhere in your source tree, rather than in Xcode's default $DERIVED_FILE_DIR". The page's build-rule example is still `.udl`-driven; for proc-macro crates use `uniffi-bindgen-swift`, which "always inputs a library path and runs in \"library mode\"", so "proc-macro-based bindings generation is always supported". Still `not found`: a mac-target worked example - the repo example remains the iOS app.
   Sources: https://mozilla.github.io/uniffi-rs/latest/swift/xcode.html ; https://github.com/mozilla/uniffi-rs/blob/main/examples/app/ios/README.md ; https://github.com/mozilla/uniffi-rs/blob/main/docs/manual/src/swift/uniffi-bindgen-swift.md

### Recommendation

- Pin one `uniffi` version in `rust/ffi` (ADR-009 puts UniFFI bindings in `rust/ffi`, `rust/DECISIONS.md:51`): current crates.io stable is `0.33.0`, published `2026-11-25` (finding 1). Re-check crates.io at the first commit; the number is no longer unknown.
- Use proc-macros for the core surface: the exported surface mirrors the IPC registry (ADR-001 "The core's public API takes the place of the IPC channel registry", `rust/DECISIONS.md:9`), and proc-macros keep contract and implementation in one file the agents can read as text. Book check done: it recommends neither style and no proc-macro limitation turned up (finding 2); keep proc-macros.
- Error enums: one UniFFI error enum carrying the shared error categories, so parity compares "the error category and user-facing message text exactly" (`rust/DECISIONS.md:24`).
- Events (shortcut fired, document progress): a callback-interface trait implemented in Swift, registered once at app start. Book check done: async foreign methods are supported - "UniFFI is compatible with the async-trait crate and this can be used to export trait interfaces over the FFI", and in proc-macro mode "make sure to put `#[uniffi::export]` outside the `#[async_trait]` attribute" (https://mozilla.github.io/uniffi-rs/latest/futures.html). Prefer a plain sync `onProgress(...)` anyway unless a progress callback genuinely needs Swift's await; async foreign methods add a dropped-callback handle to manage (finding 4).
- Async: exported fns as `async fn`, core-internal tokio untouched, `async_runtime = "tokio"` where an exported fn drives tokio futures - attribute confirmed current; v0.32.0 extended it to trait exports, "wrapping each method's FFI scaffolding future in `async_compat::Compat`" (https://raw.githubusercontent.com/mozilla/uniffi-rs/main/CHANGELOG.md). Cancellation changes from the earlier recommendation: Swift `Task.cancel()` does NOT reach the Rust future (finding 4), so `translation:cancel` must be a core-side channel - a cancel token / flag the in-flight request checks - exactly as the book prescribes ("exposing a cancel() method that sets a flag that the library checks periodically"). Swift still cancels its own Task to stop waiting, and the core must still make every future drop-safe.
- Ship as a static lib per arch (`aarch64-apple-darwin`, `x86_64-apple-darwin`) plus generated Swift sources in a Swift module; use the `--xcframework --modulemap` path only if the Xcode project ends up consuming a binary framework rather than sources + lib.

### Traps

- The generated Swift handle map for callbacks can go stale: calling after Rust dropped the implementation hits `unexpectedStaleHandle` (finding 5). Keep strong Swift references to callback implementations for their whole lifetime; do not pass closures that get deallocated.
- The trap changed shape: Swift `Task` cancellation silently does nothing on the Rust side (finding 4), so code that "cancels" a translation by cancelling its Task keeps spending provider quota until the future would otherwise finish. Build the cancel-flag channel the book prescribes, and still audit every exported async fn for drop-safety (a half-written history row, half-picked document job) because futures can still be dropped mid-flight, matching the app rule "latest translation request wins state; cancel stale in-flight requests".
- Version skew: the Swift bindings are generated by a generator that must match the crate version in the shipped library; with agents editing Cargo and build scripts separately, a stale `uniffi-bindgen` risks generating bindings that no longer match the runtime shipped in the lib. Regenerate bindings in the same build script that compiles the lib.
- The static-lib note carries a hard floor: "requires rustc 1.64 or newer" (finding 8); the core's own MSRV decision (MAP open question territory, `rust/MAP.md:80`) must stay above it.

---

## (b) Project setup: SwiftPM vs hand-kept .xcodeproj vs xcodegen/Tuist

### Findings

1. Machine facts from the brief: Xcode 26.4.1 and 16.4 are installed; xcodegen and tuist are not installed. (Adopting either needs a one-time install on the build Mac; ADR-007 makes the owner's Mac and GitHub Actions macOS runners the gate of record, `rust/DECISIONS.md:41-43`.)
2. Whether SwiftPM can produce a runnable `.app` bundle and host an `XCUITest` UI-test target from `xcodebuild`/`swift test` on macOS: still unsettled. Retried 2026-11-30: developer.apple.com has no reachable page on SwiftPM-built macOS app bundles or UI-test hosting (the XCTest UI-test symbols now live under the `XCUIAutomation` framework docs, see (c)); SwiftPM's own manual lives in the swiftlang GitHub org, which is not on this run's allowed source list. Do not decide this from memory.
3. xcodegen behavior: settled 2026-11-30 from its `Docs/ProjectSpec.md`. Target types include `bundle.ui-testing` (and `bundle.unit-test`). Target build settings are free-form (`settings`), and XcodeGen sets `TEST_TARGET_NAME`: "for ui tests that target an application" automatically - that is how a UI-test target names its app. Schemes take `testTargets` entries (plain name or `local: {target-name}` / `project:` / `package:` reference), plus per-test options `parallelizable`, `randomExecutionOrder`, `skipped`, `skippedTests`, `selectedTests`, and UI-test actions carry `captureScreenshotsAutomatically` (default true), `deleteScreenshotsWhenEachTestSucceeds` (default true), `preferredScreenCaptureFormat` (`screenshots` / `screenRecording`, "Default is `screenRecording`"). Deployment floor: `options.deploymentTarget.{macOS: String}` project-wide or per-target `deploymentTarget`; the string `LSMinimumSystemVersion` appears nowhere in ProjectSpec.md, so that Info.plist key is not auto-generated - supply it via the target `info` plist (which auto-generates only `CFBundleIdentifier`, `CFBundleInfoDictionaryVersion`, `CFBundleExecutable`, `CFBundleName`, `CFBundleDevelopmentRegion`, `CFBundleShortVersionString`, `CFBundleVersion`, `CFBundlePackageType`). Latest release: `2.49.0` (GitHub `releases.atom`, feed dated 2026-11-25). Tuist: latest stable release line is `CLI 4.218.7` (its `releases.atom`, fetched 2026-11-30); its manifest keys and test-target support remain `not found` - Tuist's documentation site (docs.tuist.io) is not on this run's allowed source list, and GitHub holds only the canary changelog noise. Output determinism for neither tool: `not found` (not documented in the fetched pages).
   Sources: https://raw.githubusercontent.com/yonaskolb/XcodeGen/master/Docs/ProjectSpec.md ; https://github.com/yonaskolb/XcodeGen/releases.atom ; https://github.com/tuist/tuist/releases.atom

### Recommendation

Recommend **xcodegen with a committed `macos/project.yml`** for a repo where agents edit text and every build runs from the CLI: one declarative YAML file is the whole project, `xcodebuild` consumes the generated project, and the generated `.xcodeproj` never lands in git, so agents never hand-merge a `project.pbxproj`. xcodegen's test-target support is now verified from its own spec (finding 3), so the hand-maintained `.xcodeproj` fallback - with its pbxproj churn risk - is a last resort, kept only if the first spike shows the generated UI-test target fails to run.

The three adoption checks were run 2026-11-30 against the XcodeGen spec (finding 3). (2) and (3) are fully settled: `TEST_TARGET_NAME` is wired automatically for ui tests, and the floor comes from `deploymentTarget` + an `info` plist that must carry `LSMinimumSystemVersion` explicitly. (1) is settled at the manifest level (`bundle.ui-testing` target type, scheme `testTargets`); whether `xcodebuild test -only-testing:` runs the generated UI target exactly as emitted is the one item left for the first spike on the build Mac. Recommendation unchanged: xcodegen, latest `2.49.0`. SwiftPM stays out - its UI-test story is still unsourced (finding 2), a pure-SwiftPM layout would otherwise be the least tooling.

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
4. Settled 2026-11-30, with two items left open. SwiftUI's identifier modifier: "Uses the string you specify to identify the view." (`accessibilityidentifier(_:)`). On the test side, `XCUIApplication` exposes both `launchArguments` and `launchEnvironment`; the latter's doc abstract reads: "The environment variables that pass to the application on launch." Note the doc tree moved: `/documentation/xctest/xcuiapplication` 301-redirects to `/documentation/xcuiautomation/xcuiapplication` (XCUIAutomation framework), so old XCTest citations 404. Still `not found`: TCC/automation permission-prompt behavior and the logged-in-GUI requirement on headless CI runners - Apple documents neither in the fetched docs set, and the TCC material is not on developer.apple.com pages reachable here. Treat "the test session needs a logged-in GUI user and one-time automation permission grants" as a named dependency on macOS automation permissions (TCC), to be verified on a runner, not stated.
   Sources: https://developer.apple.com/tutorials/data/documentation/swiftui/view/accessibilityidentifier(_:).json ; https://developer.apple.com/tutorials/data/documentation/xcuiautomation/xcuiapplication/launchenvironment.json ; https://developer.apple.com/documentation/xcuiautomation/xcuiapplication

### Recommendation

- Give every control an `accessibilityIdentifier` at the view layer, named in a shared scenario table so all three platforms key the same scenarios off the same ids (ADR-003 keeps one scenario list).
- Point the app at fakes through environment, not code branches: an env override for the provider base URL plus a data dir (mirror of the Electron temp-profile trick, finding 2). Sourced 2026-11-30: set `launchEnvironment` / `launchArguments` on the `XCUIApplication` explicitly in the test ("The environment variables that pass to the application on launch.", finding 4); do not lean on whatever env `xcodebuild test` happens to inherit.
- Run tests via `xcodebuild test -only-testing:` from the CLI so the same command works locally and on the GitHub macOS runners that are the gate of record (`docs/packaging.md:209-213`, ADR-007).
- Keep the UI layer free of provider ids in the test path: capability-gated document flow must be assertable against the fake provider's reported capability, exactly as Electron does, or the parity matrix lies.

### Traps

- Keychain prompts will block UI tests: the Electron suite explicitly avoided a macOS Keychain prompt for "OpenTranslate Desktop Safe Storage" (`docs/packaging.md:156-158`); a Swift app with the keyring crate can hit an equivalent prompt on first keychain write during tests. Dependency on macOS keychain access rules; give tests a vault override or a pre-authorized test keychain.
- The overlay scenario needs global-shortcut reach and a frontmost-app context (spec 10.2); XCUITest driving hotkeys and checking a panel "above the active application" is exactly where flake lives. Verify the overlay can also be opened through a menu command purely for test reach.
- `xcodebuild test` on CI runners without a GUI session: named dependency, verify per runner type before relying on it (finding 4).

---

## (d) Minimum macOS version

### Findings

1. Today's Electron config sets no floor: the mac block is `electron-builder.yml:30-40` (`appId`, icon, dmg target, category, `identity: '-'`, `extendInfo: LSFileQuarantineEnabled: true`, `hardenedRuntime: false`, `gatekeeperAssess: false`, `notarize: false`); no `minimumSystemVersion` key exists (repo-wide grep found the string in no file). So the Electron app ships with whatever default electron-builder applies, and that default stays `not found`: electron-builder's docs host (electron.build) and its repo (electron-userland/electron-builder) are outside this run's allowed primary-source list.
2. Electron 44's supported macOS range: settled 2026-11-30. The README at tag `v44.9.3` states: "macOS (Ventura and up): Electron provides 64-bit Intel and Apple Silicon / ARM binaries for macOS." (same line on `main` today). Dependency named by the same doc: "In general, Electron tries to align with Chromium on platform support." - Chromium's floor, not Electron's text, is the real boundary. `package.json:58` pins `"electron": "^44.9.3"`.
   Sources: https://raw.githubusercontent.com/electron/electron/v44.9.3/README.md ; https://raw.githubusercontent.com/electron/electron/main/README.md
3. Apple API availability: settled 2026-11-30 from developer.apple.com metadata (`introducedAt`): `@Observable` (Observation) macOS `14.0`; `MenuBarExtra` macOS `13.0`; `Settings` scene macOS `11.0`; `Window` scene macOS `13.0`. The quick-translate overlay path has no Apple availability claim to check - hosting an `NSPanel` from SwiftUI is AppKit plumbing, not a versioned SwiftUI API. What these APIs are for is set by the product spec: menu bar + tray work (`rust/MAP.md:14` inventory line "quick-translate, shortcuts, windows, tray, menus"), the overlay (spec 10.2), settings screen.
   Sources: https://developer.apple.com/tutorials/data/documentation/observation/observable.json ; https://developer.apple.com/tutorials/data/documentation/swiftui/menubarextra.json ; https://developer.apple.com/tutorials/data/documentation/swiftui/settings.json ; https://developer.apple.com/tutorials/data/documentation/swiftui/window.json
4. Local OS-behavior data points: Gatekeeper control-click bypass "works" only "On macOS 14 and earlier" (`docs/install.md:46`); macOS 15 Sequoia "no longer allows Control-click bypass for unsigned apps" (`docs/apple-signing.md:251`); CI builds mac on `macos-latest` and `macos-26-intel` runners (`docs/packaging.md:14-15`); mac x64 can be smoke-tested on Apple Silicon "under Rosetta" (`docs/packaging.md:176-177`). ADR-002 targets: "macOS (arm64, x64)" (`rust/DECISIONS.md:14`).

### Recommendation

The network half of this research is done (2026-11-30); the availability table exists (finding 3) and the choice is now an owner trade-off, not a missing fact:
- Floor `macOS 14.0` iff the app state uses Observation (`@Observable`, introduced `14.0`).
- Floor `macOS 13.0` if the app stays on `ObservableObject`: every other needed API clears 13 - `MenuBarExtra` `13.0` (RN-24), `Window` `13.0`, `Settings` `11.0` (RN-23); the overlay path is AppKit, no constraint.
13.0 also matches Electron's own floor, "macOS (Ventura and up)" (finding 2), so it drops no user the Electron app supports. The Rust toolchain floor for `aarch64-apple-darwin`/`x86_64-apple-darwin` is still a second, independent floor to check - `not found` here because the rust platform-support site (doc.rust-lang.org / the rust-lang org) is outside this run's allowed source list.

### Traps

- Choosing the floor from memory is how this repo would end up shipping a target that cannot run on a runner that is fine today: current CI only proves macOS 26 runners (`docs/packaging.md:14-15`).
- A higher floor quietly drops real users: the Electron build today carries no declared floor at all (finding 1), but its binaries support "macOS (Ventura and up)" (finding 2), so any Rust floor above 13.0 is stricter than what users experience now; say it out loud in the ADR when picked.
- x64 slices exist only for Intel macs and Rosetta smoke tests (finding 4); an arm64-only floor temptation conflicts with ADR-002 until the owner amends it.

---

## (e) Packaging: Info.plist, ad-hoc signing, dmg, later notarization

### Findings

1. Today's config to port: dmg target only, `identity: '-'`, `hardenedRuntime: false`, `gatekeeperAssess: false`, `notarize: false`, `LSFileQuarantineEnabled: true` (`electron-builder.yml:30-40`); dmg unsigned (`electron-builder.yml:41-42`).
2. What ad-hoc signing achieves here, per this repo's own packaging doc: "Ad-hoc signing seals `Info.plist` and every resource, so a quarantined download gets the regular \"cannot verify\" prompt with **Open Anyway** instead of \"damaged\" (an unsealed bundle with only the linker's ad-hoc executable signature fails `codesign --verify --deep --strict` with \"code has no resources but signature indicates they must be present\")." (`docs/packaging.md:281-286`). Verification runs `codesign --verify --deep --strict` on every mac target (`docs/packaging.md:110-112`).
3. User-facing bypass that packaging must keep working: "open it once, then **System Settings → Privacy & Security → Open Anyway**, or run `xattr -dr com.apple.quarantine \"/Applications/OpenTranslate Desktop.app\"`" (`docs/packaging.md:312-314`); on "macOS 14 and earlier" control-click **Open** works (`docs/install.md:46`), on "macOS 15 Sequoia" it does not (`docs/apple-signing.md:251-253`).
4. Notarization delta, fully documented locally: requires Developer ID Application cert (`docs/apple-signing.md:37-43`; "Mac App Distribution" / "Mac Installer Distribution" are App Store only, `docs/apple-signing.md:51-52`), hardened runtime is "mandatory" (`docs/apple-signing.md:131`), entitlements in `build/entitlements.mac.plist` - file exists, contains exactly `com.apple.security.cs.allow-jit`, `com.apple.security.cs.allow-unsigned-executable-memory`, `com.apple.security.cs.disable-library-validation`, `com.apple.security.network.client` (`build/entitlements.mac.plist:5-11`); app-specific password (`docs/apple-signing.md:86-97`); manual flow `xcrun notarytool submit ... --wait`, `xcrun notarytool log <submission-id> ...`, `xcrun stapler staple` (`docs/apple-signing.md:197-214`); `spctl --assess --type execute --verbose` (`docs/apple-signing.md:244`); "Apple retired `xcrun altool` in November 2023. All notarization must use `notarytool`." (`docs/apple-signing.md:254-255`); never commit certs (`docs/apple-signing.md:258-259`).
5. Raw `hdiutil` command shape and `codesign --sign -` flag details for a hand-rolled Swift bundle: still `not found` after the 2026-11-30 pass. Reason: Apple does not publish `hdiutil` / `codesign` reference pages on developer.apple.com; they ship as local man pages. Check `man hdiutil` and `man codesign` on the build Mac at RN-32 time. electron-builder produces today's dmg (dependency: electron-builder internals), which disappears with the port.

### Recommendation

For the Swift app, match today's posture: ad-hoc seal the whole bundle after embedding everything (`codesign --force --deep --sign - OpenTranslate.app` as the intent; check the flag shape against `man codesign` on the build Mac, finding 5), keep the dmg step a plain folder-image creation, and port the `codesign --verify --deep --strict` gate into the new packaging verify script (RN-32, `rust/MAP.md:74`) so the "damaged" class of bug stays caught as it is now (`docs/packaging.md:281-286`, `:111-113`). Info.plist minimum for this app: `CFBundleIdentifier` (reuse `com.opentranslate.desktop`), `CFBundleName`/`CFBundleDisplayName`, `CFBundleShortVersionString` + `CFBundleVersion`, `LSMinimumSystemVersion` (once (d) decides), `LSApplicationCategoryType: public.app-category.productivity` (today: `electron-builder.yml:34`), `NSHumanReadableCopyright` (today `electron-builder.yml:3`), `LSFileQuarantineEnabled: true` to keep the download quarantine behavior (`electron-builder.yml:36-37`). Exact required-key set: still unsettled - Apple's bundle-structure / plist-key-reference pages did not resolve at the JSON paths tried this pass (`corefoundation/bundle-structure`, `bndl`, `bndl/lsminimumsystemversion` all 404), and the docs search endpoint is not a plain document. The key list above is today's bundle's own keys; confirm on a build Mac against Apple docs before freezing `project.yml` `info:`. With the core linked statically (section (a) recommendation), the app has one Mach-O to seal; no per-.dylib signing loop. When notarization lands later (B-032): real Developer ID, hardened runtime on, entitlements file already on hand, staple the ticket; the local doc already describes every step.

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
4. Settled 2026-11-30 for the crate's identity and macOS backend; access-control behavior stays a dependency. crates.io: `keyring` `"max_stable_version":"4.2.0"`, `"updated_at":"2026-08-29T23:48:56.175457Z"`, description "All-in-One Rust Keyring". docs.rs 4.2.0: the crate "operates in one of two modes, depending on which of the two features v1 or cli are enabled"; "Linking your application with this crate using the v1 feature allows your app to use the exported Entry type to set, get, and delete secrets"; backend selection is automatic - "On macOS, the secure credential store is Keychain Services." (Windows: "Windows Credential Manager", *nix: "Secret Service"). The macOS store is gated by the `apple-native-keyring-store` feature flag (listed in the crate's feature flags). Apple side: Keychain Services is a documented Security-framework group - "Securely store small chunks of data on behalf of the user." Not found: per-app access-control / prompt behavior for ad-hoc-signed binaries - none of the fetched pages document it; named dependency on macOS keychain access rules, spike it (finding also in Traps).
   Sources: https://crates.io/api/v1/crates/keyring ; https://docs.rs/keyring/4.2.0/keyring/ ; https://docs.rs/keyring/4.2.0/keyring/v1/index.html ; https://docs.rs/crate/keyring/4.2.0/features ; https://developer.apple.com/tutorials/data/documentation/security/keychain-services.json

### Recommendation

Keychain access belongs in the Rust core (via the keyring crate or equivalent), not in Swift. Reason from the opened rule, not from crate facts: ADR-010 requires the secret to never cross the FFI toward the UI, so the lookup must happen on the core side at call time; a Swift-side vault would force secrets across the boundary for every provider call, or duplicate provider logic outside the core. One core-side vault also gives the Linux app (libsecret, ADR-005) and the harness the same code path, and keeps the parity matrix's provider-request comparisons honest ("presence of auth" is compared per call, `rust/DECISIONS.md:24`). The UI does only: set (write-through once, at the settings form), delete, and a "secret present?" boolean, mirroring today's `secrets:set` + `secrets:test` channels with no `secrets:get`. Adoption facts are now settled (finding 4): `keyring` 4.2.0, v1-mode `Entry` set/get/delete, macOS store = Keychain Services behind `apple-native-keyring-store`. The one thing still to prove before adopting is access-control/prompt behavior for ad-hoc-signed apps - a spike on the owner's Mac, not a doc read.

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
  project.yml             # xcodegen manifest (spec supports bundle.ui-testing + testTargets; runtime check on first spike)
  OpenTranslate/          # SwiftUI app target: App scene, panes, history/settings/documents, overlay, menu bar
    Bridge/               # Swift wrappers around the generated UniFFI module (object lifecycle, callback owners)
  OpenTranslateUITests/   # XCUITest scenario targets, ids from the shared scenario table
  Scripts/
    build-core.sh         # cargo builds both Apple targets + uniffi-bindgen Swift output
    make-dmg.sh           # hdiutil dmg of the built .app (flag set from `man hdiutil` on the build Mac, (e) finding 5)
  .gitignore: OpenTranslate.xcodeproj/, build/, generated Swift bindings/
```

Build and test commands (proposed; each still unverified on this machine per the no-run rule, and `not found` parts marked above):

```bash
# core for both Apple slices, from rust/
cargo build --release -p opentranslate-ffi --target aarch64-apple-darwin
cargo build --release -p opentranslate-ffi --target x86_64-apple-darwin
# bindings: library mode is the proc-macro path - "uniffi-bindgen-swift always inputs a library
# path and runs in \"library mode\". This means proc-macro-based bindings generation is always
# supported." (https://raw.githubusercontent.com/mozilla/uniffi-rs/main/docs/manual/src/swift/uniffi-bindgen-swift.md)
cargo run -p uniffi-bindgen-swift -- target/aarch64-apple-darwin/release/libopentranslate_ffi.a macos/OpenTranslate/Bridge/Generated --swift-sources
cargo run -p uniffi-bindgen-swift -- target/aarch64-apple-darwin/release/libopentranslate_ffi.a macos/OpenTranslate/Bridge/Headers --headers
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

1. (b) tool: adopt xcodegen (needs `brew install xcodegen` on the build Mac + CI image) or keep a hand-maintained `.xcodeproj`? Evidence side is done (2026-11-30): the three spec checks passed against XcodeGen's own ProjectSpec (finding 3), current release `2.49.0`. Remaining call is the owner's yes/no on adding the tool.
2. (d) floor: the Apple-docs lookups are now re-run; the choice is between macOS 13.0 (stay on `ObservableObject`; matches Electron's "Ventura and up") and 14.0 (adopt Observation's `@Observable`). Rust-side floor still needs one check outside this pass's source list. Which floor does the owner set?
3. (e) notarization: stay ad-hoc like today's `identity: '-'` product through cutover (RN-32 default), or buy a Developer ID and wire `notarytool` from day one, given Sequoia removes the old bypass (`docs/apple-signing.md:251`)? Unchanged this pass: the notarization flow is fully documented locally (`docs/apple-signing.md`), no outside source was needed or consulted for it.
4. (f/c) test vault: may XCUITest runs touch the real user Keychain on the owner's Mac, or should the app build under test take a file-backed fake vault compiled in only for a test configuration? keyring 4.2.0 / Keychain Services is now settled as the runtime store (finding (f) 4); the prompt behavior under an ad-hoc signature is still the unverified dependency the spike must hit.
5. Network access for research runs: resolved - no ctx7 needed. This pass used direct `curl` fetches against crates.io, docs.rs, the UniFFI book, developer.apple.com JSON, electronjs.org + the Electron repo, XcodeGen and Tuist, and settled everything those hosts document. Still no host reachable for: electron-builder defaults, doc.rust-lang.org platform support, Tuist's manifest docs, Apple CLI man pages.

## Verification log

One line per URL fetched this pass (2026-11-30), what it settled.

- `https://crates.io/api/v1/crates/uniffi` - uniffi stable `0.33.0`, updated `2026-11-25T20:54:16.427620Z` (a1, a recommendation).
- `https://crates.io/api/v1/crates/keyring` - keyring stable `4.2.0`, updated `2026-08-29T23:48:56.175457Z` (f4).
- `https://mozilla.github.io/uniffi-rs/` - book redirects to `latest/`; no claim.
- `https://mozilla.github.io/uniffi-rs/print.html` - nothing, 404.
- `https://mozilla.github.io/uniffi-rs/latest/` - page map used to pick every book citation below.
- `https://mozilla.github.io/uniffi-rs/latest/index.html` - book recommends neither API style (a2).
- `https://mozilla.github.io/uniffi-rs/latest/proc_macro/index.html` - proc-macro stability warning + library-mode requirement (a2).
- `https://mozilla.github.io/uniffi-rs/latest/proc_macro/records.html` - `#[derive(uniffi::Record)]`, defaults, rename (a7).
- `https://mozilla.github.io/uniffi-rs/latest/proc_macro/enumerations.html` - `#[derive(uniffi::Enum)]`, Swift rawValue gap (a7).
- `https://mozilla.github.io/uniffi-rs/latest/proc_macro/functions.html` - no `async_runtime` text; pushed the CHANGELOG check.
- `https://mozilla.github.io/uniffi-rs/latest/proc_macro/traits.html` - text extraction empty; nothing used.
- `https://mozilla.github.io/uniffi-rs/latest/Getting_started.html` - no style guidance; nothing used.
- `https://mozilla.github.io/uniffi-rs/latest/futures.html` - no direct cancellation + async-trait export rule (a4, a recommendation).
- `https://mozilla.github.io/uniffi-rs/latest/internals/async-ffi.html` - `rust_future_cancel` at the scaffolding level (a4).
- `https://mozilla.github.io/uniffi-rs/latest/swift/xcode.html` - Xcode build-phase steps, source-tree output recommendation (a8).
- `https://raw.githubusercontent.com/mozilla/uniffi-rs/main/uniffi_bindgen/src/bindings/swift/templates/Async.swift` - no Swift-side cancel wiring; foreign-side `task.cancel()` (a4).
- `https://github.com/mozilla/uniffi-rs/tree/main/uniffi_bindgen/src/bindings/swift/templates` - template file list; located `Async.swift`.
- `https://raw.githubusercontent.com/mozilla/uniffi-rs/main/CHANGELOG.md` - cancellation handling fixed v0.25.0; `async_runtime = "tokio"` extended to traits in v0.32.0 (a4, a recommendation).
- `https://raw.githubusercontent.com/mozilla/uniffi-rs/main/fixtures/futures/src/lib.rs` - async exports use plain `#[uniffi::export]` (a context).
- `https://raw.githubusercontent.com/mozilla/uniffi-rs/main/docs/manual/src/SUMMARY.md` - nothing, 404 (book source moved; pages found via book instead).
- `https://raw.githubusercontent.com/mozilla/uniffi-rs/main/docs/manual/src/proc_macro/functions.md` - no `async` text matched; nothing used.
- `https://raw.githubusercontent.com/mozilla/uniffi-rs/main/docs/manual/src/proc_macro/errors.md` - 200; the old ctx7-era manual URLs in this file still resolve.
- `https://raw.githubusercontent.com/mozilla/uniffi-rs/main/docs/manual/src/swift/uniffi-bindgen-swift.md` - library mode always supports proc-macro; `--swift-sources` / `--headers` shapes (a8, Proposed layout).
- `https://www.electronjs.org/docs/latest/tutorial/support` (fetched twice, plus `/` and `/1` variants) - only a "doc has moved" stub; pointed to README + releases doc.
- `https://www.electronjs.org/docs/latest/tutorial/electron-releases` - no macOS floor text matched; nothing used.
- `https://raw.githubusercontent.com/electron/electron/main/README.md` - "macOS (Ventura and up)" + Chromium alignment note (d2).
- `https://raw.githubusercontent.com/electron/electron/v44.9.3/README.md` - same floor at the pinned version (d2).
- `https://raw.githubusercontent.com/electron/electron/main/docs/tutorial/support.md` - moved-doc pointer only.
- `https://raw.githubusercontent.com/electron/electron/main/docs/tutorial/electron-timelines.md` - support policy "latest 3 stable releases" (d2 context).
- `https://github.com/electron/electron` - repo file tree JSON only; unusable for the README.
- `https://github.com/electron/electron/blob/main/docs/tutorial/support.md` - nothing, 503 (switched to the repo's raw host).
- `https://docs.rs/keyring/4.2.0/keyring/` - v1 vs cli modes (f4).
- `https://docs.rs/keyring/4.2.0/keyring/v1/index.html` - "On macOS, the secure credential store is Keychain Services." (f4).
- `https://docs.rs/crate/keyring/4.2.0/features` - `apple-native-keyring-store` feature flag (f4).
- `https://raw.githubusercontent.com/yonaskolb/XcodeGen/master/Docs/ProjectSpec.md` (grepped four times) - `bundle.ui-testing`, `TEST_TARGET_NAME`, scheme test options, `deploymentTarget`, auto Info.plist keys, `LSMinimumSystemVersion` absent (b3, d, layout).
- `https://github.com/yonaskolb/XcodeGen/releases.atom` - latest release `2.49.0` (b3).
- `https://github.com/tuist/tuist/releases.atom` - latest stable `CLI 4.218.7`; manifest docs not here (b3).
- `https://developer.apple.com/tutorials/data/documentation/observation/observable.json` - `@Observable` macOS `14.0` (d3).
- `https://developer.apple.com/tutorials/data/documentation/swiftui/menubarextra.json` - `MenuBarExtra` macOS `13.0` (d3).
- `https://developer.apple.com/tutorials/data/documentation/swiftui/settings.json` - `Settings` macOS `11.0` (d3).
- `https://developer.apple.com/tutorials/data/documentation/swiftui/window.json` - `Window` macOS `13.0` (d3).
- `https://developer.apple.com/tutorials/data/documentation/swiftui/view/accessibilityidentifier(_:).json` - identifier semantics quote (c4).
- `https://developer.apple.com/tutorials/data/documentation/swiftui/view/accessibilityidentifier(%28_%29.json` - nothing, 404; the unencoded form works.
- `https://developer.apple.com/documentation/xctest/xcuiapplication` - 301 to `/documentation/xcuiautomation/xcuiapplication` (c4).
- `https://developer.apple.com/tutorials/data/documentation/xctest/xcuiapplication.json` and `.../launchenvironment.json` - nothing, 404 (docs moved to XCUIAutomation).
- `https://developer.apple.com/tutorials/data/documentation/xcuiautomation/xcuiapplication.json` - `launchArguments` + `launchEnvironment` exist (c4).
- `https://developer.apple.com/tutorials/data/documentation/xcuiautomation/xcuiapplication/launchenvironment.json` - pass-through abstract quote (c4, c recommendation).
- `https://developer.apple.com/tutorials/data/documentation/xcuiautomation/xcuielement/identifier.json` - nothing, 404.
- `https://developer.apple.com/tutorials/data/documentation/security/keychain_services.json` - nothing, 404 (underscore form).
- `https://developer.apple.com/tutorials/data/documentation/security.json` - gave the kebab path below.
- `https://developer.apple.com/tutorials/data/documentation/security/keychain-services.json` - Keychain Services abstract (f4).
- `https://developer.apple.com/tutorials/data/documentation/corefoundation/bundle-structure.json`, `.../bndl.json`, `.../bndl/lsminimumsystemversion.json` - nothing, all 404; Info.plist required-key set stays unsettled (e5).
- `https://developer.apple.com/tutorials/data/search.json?query=LSMinimumSystemVersion` and `?query=bundle%20structures` - nothing; not a plain document.
