# OpenTranslate Desktop - Product Specification

## 1. Product Name

**OpenTranslate Desktop**

## 2. Product Definition

OpenTranslate Desktop is a native desktop translator that delivers a two-pane desktop translation workflow for the parts that can be implemented consistently on top of two selectable providers:

- Google Cloud Translation
- LibreTranslate

The application is defined as:

- **Desktop-only application**
- **Native apps**: a Swift app (SwiftUI with AppKit system services) on macOS, a Rust app (GTK4 + libadwaita) on Linux
- **Shared Rust core** owning translation logic, storage, credentials, and error handling
- **No JavaScript and no web frontend anywhere in the product or its packages**
- **MIT-licensed repository**
- **Provider-based translation client**
- **No bundled translation server**

## 3. Product Goal

Deliver a fully open-source desktop translator with a polished two-pane user experience for:

- text translation
- quick translation from any app via shortcut
- translation history
- document translation when supported by the active provider
- simple provider switching between Google Cloud Translation and LibreTranslate

## 4. Scope

### 4.1 In Scope

The application includes:

1. Desktop application shell
2. Main translation window
3. Global shortcut translation overlay
4. Translation history
5. Provider settings and switching
6. Text translation
7. Source-language auto-detection
8. Supported-language discovery
9. Document translation with provider capability gating
10. Local persistence of settings and history
11. Packaging for macOS and Linux
12. MIT-licensed source repository with complete setup and build instructions

### 4.2 Out of Scope

The application does not include:

1. Writing assistance
2. Grammar correction
3. Browser extensions
4. OCR or image translation
5. Voice translation
6. Speech synthesis
7. User accounts
8. Cloud sync
9. Team billing and admin features
10. Provider-side model hosting inside the application
11. Bundled LibreTranslate server distribution
12. Provider-specific enterprise customization features in the common UI

## 5. Licensing Model

1. The desktop application repository is licensed under **MIT**.
2. The application is a client to external translation services.
3. The repository must not embed LibreTranslate server code.
4. The repository may include setup documentation for self-hosted LibreTranslate.
5. Third-party services and servers retain their original licenses.

## 6. Target Platforms

The native apps target macOS and Linux. Windows is no longer a target platform: the last Electron release stays the Windows build for Windows users (owner decision R5/S3).

### 6.1 macOS

- Apple Silicon build
- Intel build
- macOS 15 as the minimum supported version (owner decision R12/S14)
- signed app bundle
- DMG installer artifact

### 6.2 Linux

- x64 build
- Ubuntu 22.04 and later supported, so the app may use only the GTK 4.6 and libadwaita 1.1 APIs (owner decision R13/S15)
- AppImage artifact
- deb artifact
- packages built on Ubuntu 22.04 (owner decision R16/S17)

## 7. Required Technology Stack

1. **Rust core** (`opentranslate-core`, crate folder `rust/app`)
   - provider HTTP client (rustls, no system TLS library)
   - settings file persistence (JSON)
   - translation history in SQLite (rusqlite, bundled)
   - secret storage through the keyring crate: Keychain on macOS, Secret Service on Linux
   - document translation workflow, language catalog, quick-translate orchestration
   - shortcut parsing and formatting, error categorization
   - no `unsafe`; `unsafe_code` is forbidden by the workspace lints
2. **UniFFI**
   - generates the typed Swift bindings the macOS app calls (async methods, typed errors, event callbacks)
3. **Swift 6 + SwiftUI with AppKit integration** (macOS app, folder `macos`)
   - all macOS screens and controls
   - global key monitoring, clipboard, file panels, menu bar item
   - the Xcode project is generated from `macos/project.yml` with xcodegen and is not committed
4. **GTK4 + libadwaita** (Linux app, crate folder `rust/linux`)
   - the Linux app is a Rust binary that links the core crate directly
   - the gtk4-rs and libadwaita-rs bindings are pinned to the v4_6 and v1_1 features (the GTK 4.6 / libadwaita 1.1 floor)
5. **Rust toolchain**
   - pinned version in `rust/rust-toolchain.toml`
6. **No JavaScript**
   - no JavaScript runtime, web frontend, or bundled web content in the apps, their packages, or what their tests need (owner decision R25/S30)

## 8. Architecture

### 8.1 Application Layers

The application uses three layers.

#### Rust Core

Responsible for:

- provider HTTP requests
- settings persistence
- history storage
- secret handling through the OS keystore
- document translation workflow
- quick-translate orchestration
- global shortcut parsing and validation
- language catalog normalization
- error categorization and formatting
- diagnostics

#### Binding Layer

Responsible for:

- the UniFFI static library and the generated Swift bindings for the macOS app
- direct typed crate calls for the Linux app, which is Rust itself

#### Platform UI Layer

Responsible for:

- all screens (macOS: SwiftUI + AppKit; Linux: GTK4 + libadwaita)
- all controls and view state
- platform system services: window lifecycle, menu bar item (macOS) / tray icon (Linux), keyboard monitoring, clipboard, file pickers, reveal in file manager

### 8.2 Security Rules

1. All provider HTTP calls happen in the Rust core. The UI layer never talks to a provider.
2. Provider credentials and API keys are stored and read only by the core's secrets vault, which uses the OS keystore. Stored secret values never reach the UI layer, the settings file, or the logs.
3. The product contains no JavaScript and no web content: no page, no script engine, no remote UI code.
4. The Rust code forbids `unsafe` at the workspace level.
5. The UI reaches the core only through the typed surface (UniFFI on macOS, the crate API on Linux); payloads are validated in the core.
6. File paths and user input are validated in the core before any filesystem access.

### 8.3 Design Rules

1. The macOS app follows Apple's Human Interface Guidelines: standard SwiftUI controls and layouts, grouped settings panes, toolbar items, SF Symbols, system fonts and colors, native sheets and alerts, keyboard shortcuts (owner decision R21/S26).
2. The Linux app follows the GNOME HIG with libadwaita 1.1: header bars, boxed lists and preferences rows, status pages, symbolic icons, standard spacing (owner decision R21/S26).
3. Nothing fancy or custom-drawn; tidy and consistent.
4. Behavior, states, core error texts and accessibility identifiers stay aligned across the two platforms (owner decision R18/S22, S23).

## 9. Product Modes

### 9.1 Main Window Mode

The full desktop application window for normal use.

### 9.2 Quick Translate Mode

A compact overlay window invoked by the global shortcut. It translates currently selected text copied from any application.

Until the overlay ships as its own change (owner decision R11/S13), the shortcut on the native apps performs the shipped main-window flow: it focuses the main window and places the copied clipboard text into the input pane. The overlay remains a requirement.

### 9.3 Background Running Mode

The app can keep running after the main window is closed and stay reachable from the menu bar item (macOS) or the tray icon (Linux). The tray item offers Open OpenTranslate, Quick Translate, and Quit on both platforms.

- macOS: closing the window never shows a prompt; the app keeps running in the menu bar, or quits when the close setting says so. Quitting from the tray menu or with Cmd+Q always ends the app (recorded difference from the old app; decision taken while the owner was offline, open to the owner's veto).
- Linux: closing the main window shows a choice (keep running in the tray, or quit) with a remember option.
- Linux: the tray icon needs a StatusNotifier host from the desktop; without one the icon stays hidden and Settings says why.

## 10. Functional Specification

## 10.1 Main Translation Window

The main window contains the following regions.

### Top Bar

- provider selector
- source language selector
- swap button
- target language selector
- history button
- settings button

### Input Pane

- multiline text area
- clear button
- character counter (counts characters, not UTF-16 units; recorded difference from the old app)
- auto-detect source language by default
- paste support
- keyboard focus on launch

### Output Pane

- translated text area
- copy button
- replace input with output button
- last translated timestamp
- active provider badge

### Bottom Status Area

- loading indicator
- request status
- retry action
- error summary when failed

### Main Translation Behavior

1. Translation triggers automatically after text changes.
2. Translation debounce is configurable.
3. Default debounce is **350 ms**.
4. Empty input produces empty output.
5. Whitespace-only input does not trigger translation requests.
6. Source language defaults to **Auto Detect**.
7. Target language must always be explicitly selected.
8. Swap is disabled when source language is unresolved auto-detect.
9. When source language becomes concrete, swap:
   - moves translated text into source input
   - swaps source and target languages
   - immediately re-runs translation
10. Returning from Settings, History or Documents never starts a new translation and never adds a history entry (recorded difference from the old app; decision taken while the owner was offline, open to the owner's veto).

## 10.2 Quick Translate Overlay

### Default Shortcuts

- macOS: `Command + C + C`
- Linux: `Ctrl + C + C`

### Behavior

1. Single copy does nothing beyond normal OS copy behavior.
2. The shortcut is detected by passive global key observation and must not intercept, consume, or block the underlying copy keystroke; the focused application performs its normal copy behavior.
3. The app reads clipboard only after the shortcut gesture is triggered.
4. The overlay appears above the active application.
5. The overlay displays:
   - detected source language
   - target language
   - translated text
   - copy translation button
   - open in full app button
   - retry action
6. Overlay closes on `Esc`.
7. Overlay remembers the last used target language.
8. Overlay translation uses the currently active provider.

### Platform Prerequisites

1. On macOS, passive global key observation requires the user to grant **Accessibility** permission to the application in System Settings under Privacy & Security.
2. On macOS the app explains the requirement and points to the system settings pane at most once on its own. After the user dismisses that prompt it never appears again by itself; the permission state is shown in Settings with an Open System Settings action there (owner decision R20/S25).
3. When the permission is not granted, the quick translate shortcut is inactive and the UI must reflect this state honestly without silently failing.
4. Linux requires no user-granted permission for the shortcut, but it requires an X11 session with the RECORD extension. On a Wayland session the shortcut is shown as unavailable with the reason.

## 10.3 Translation History

A dedicated history panel is required.

### History Entry Structure

Each entry contains:

- source text
- translated text
- source language
- target language
- provider
- created timestamp

### History Rules

1. Every successful text translation creates one history entry.
2. History is stored locally only.
3. History is searchable.
4. User can reopen an entry into the main editor.
5. User can copy source text.
6. User can copy translated text.
7. User can delete a single entry.
8. User can clear all history.
9. User can disable history completely.

## 10.4 Document Translation

A dedicated **Documents** screen is required.

### Documents Screen UI

- drag-and-drop area
- file picker button
- source language selector
- target language selector
- provider capability indicator
- progress state
- download translated file action
- error details panel

### Document Translation Rules

1. Documents screen is always visible.
2. Document translation actions are enabled only when the active provider supports document translation.
3. The app must never claim support when provider capability is absent.
4. All file I/O is performed in the Rust core.
5. Output filename format:
   - `<original-name>.<target-lang>.translated<original-extension>`
6. Provider-returned translated file is saved without modification.

## 10.5 Language Management

The app must not hardcode provider language lists.

### Rules

1. On provider activation, the app fetches supported languages.
2. Each provider language is normalized into a shared internal structure.
3. Shared language structure contains:
   - `code`
   - `name`
   - `providerCode`
   - `supportsSource`
   - `supportsTarget`
4. Source and target language selectors use normalized data only.
5. If language loading fails, translation is blocked and setup error state is shown.

## 10.6 Provider Switching

1. Provider can be changed at any time from main window.
2. On provider switch:
   - current source language is revalidated
   - current target language is revalidated
   - unsupported selections are reset
   - translation is re-run if input exists
3. Provider-specific settings remain persisted independently.
4. Last active provider is restored on next launch.

## 11. Provider Specification

## 11.1 Common Provider Contract

Every provider adapter implements the same contract.

### Required Methods

- `getHealth()`
- `getSupportedLanguages()`
- `detectLanguage(text)`
- `translateText(input)`
- `supportsDocumentTranslation()`
- `translateDocument(input)` when supported
- `getCapabilities()`

### Shared Text Translation Input

- `text`
- `sourceLanguage | auto`
- `targetLanguage`
- `format = text`
- `timeoutMs`

### Shared Text Translation Output

- `translatedText`
- `detectedSourceLanguage`
- `provider`
- `rawMetadata`

## 11.2 Google Cloud Translation Adapter

### Required Configuration Fields

1. Provider enabled toggle
2. Google Cloud project ID
3. credentials JSON file path
4. credentials validation action
5. API edition selector:
   - `Basic`
   - `Advanced`
6. location field for Advanced edition
7. request timeout

### Required Behavior

1. Text translation works in both Basic and Advanced mode.
2. Language detection works.
3. Supported-language listing works.
4. Document translation is enabled only in Advanced mode with valid configuration.
5. Credentials file is read only in the Rust core.
6. Errors are categorized into:
   - invalid credentials
   - disabled API
   - quota or billing error
   - unsupported language pair
   - network failure
   - invalid response

## 11.3 LibreTranslate Adapter

### Required Configuration Fields

1. Provider enabled toggle
2. Base API endpoint
3. optional API key
4. health check action
5. request timeout
6. allow self-signed certificate toggle
7. local/self-hosted informational indicator

### Required Behavior

1. Text translation works.
2. Auto-detection works.
3. Supported-language listing works.
4. API key is optional.
5. Document translation is enabled only if capability check confirms support.
6. Endpoint validation confirms:
   - reachability
   - valid response shape
   - supported languages available

## 12. Local / Self-Hosted Setup Requirement

The repository must include `docs/self-hosting/libretranslate.md`.

### Required Sections

1. Connect to public LibreTranslate-compatible endpoint
2. Connect to private hosted LibreTranslate endpoint
3. Connect to local machine endpoint
4. Explain provider endpoint format
5. Explain API key handling
6. Explain that the desktop app does not bundle the server
7. Explain that LibreTranslate belongs to the Argos Translate ecosystem

## 13. UI Specification

## 13.1 Visual Design

The application uses a two-pane translator desktop layout.

### Required Characteristics

1. Two-column translation layout on desktop width.
2. Source and target language controls above text panes.
3. Minimal interface chrome.
4. Strong focus on input and output text areas.
5. Fast copy interaction.
6. Light and dark mode.
7. System theme by default.
8. Each platform looks native, not a replica of the old web UI: the macOS app follows the Apple HIG, the Linux app the GNOME HIG with libadwaita 1.1, both with standard controls, system fonts, colors and icons (owner decision R18/S22, S23, R21/S26).

## 13.2 Required Screens

1. **Translate**
2. **Documents**
3. **History**
4. **Settings**
5. **About**

## 13.3 Settings Structure

### General

- launch at startup
- theme
- default target language
- debounce time
- history enabled
- history retention mode
- analytics disabled by default

### Shortcuts

- quick translate shortcut
- open main window shortcut
- enable/disable quick translation

### Providers

- Google Cloud Translation settings
- LibreTranslate settings

### Advanced

- request timeout
- TLS/self-signed handling for LibreTranslate
- diagnostic logs viewer
- reset local data

## 14. Data Storage Specification

The app uses local file-based storage in the standard per-user application data directory. The data folder keeps the name opentranslate-desktop on both platforms, so the settings and history written by earlier desktop releases are found and read unchanged (macOS: inside Application Support; Linux: under the XDG configuration directory, that is $XDG_CONFIG_HOME/opentranslate-desktop, or ~/.config/opentranslate-desktop when XDG_CONFIG_HOME is not set).

### Stored Data

1. app settings (one versioned JSON settings file, shared with provider settings)
2. provider settings (same file)
3. translation history (SQLite database)
4. non-sensitive UI state

### Data Compatibility and Integrity Rules

1. Existing settings and history are read with plain native parsing: a field that is missing or wrong gets its default (owner decision R9/S8, R26/S31).
2. A settings file the app cannot read is never overwritten: defaults are used for the run, the error names the file, and saving stays refused until the file can be read again (owner decision R17/S21).
3. A settings file written by a newer version is read but never written back; saving is refused with a message saying a newer version wrote the file (owner decision R17/S21).

### Sensitive Data Rules

1. Sensitive values are stored separately from UI settings: API keys never appear in the settings file, the history database, or the logs.
2. macOS uses the system Keychain, Linux uses the Secret Service, both through the keyring crate (owner decision R9/S8).
3. Metadata about stored secrets (which provider has a key, last updated) may be kept as a file; key material never is.
4. If the system keystore is unavailable, nothing is written to disk: the key is kept only until the app quits and Settings shows a note under the API key field (owner decision R17/S21).
5. Saving an empty API key removes the stored key from the keystore (owner decision R17/S21).
6. API keys are not migrated from the old app's encrypted storage; after switching to the native apps the user enters the key once (owner decision R9/S8).
7. A stored secret is never displayed in the UI or printed in a log.

## 15. Error Handling

All provider errors must be normalized into explicit categories.

### Error Categories

1. network unavailable
2. endpoint unreachable
3. TLS/certificate error
4. authentication failure
5. unsupported language
6. document type unsupported
7. quota exceeded
8. rate limited
9. invalid provider response
10. internal app error

### UI Rules

1. Errors must be human-readable.
2. Raw diagnostic details are collapsed by default.
3. Failed requests must not automatically erase the previous successful translation.
4. Retry action is available where safe.
5. Caught failures must always surface to the user as a visible notification. Silent failure modes are not permitted.

## 16. Performance Specification

1. App launch to interactive UI target: under 2 seconds on modern desktop hardware.
2. Quick translate overlay open target: under 250 ms excluding network latency.
3. Translation requests are cancellable.
4. Only the latest in-flight translation result may update the UI.
5. Large pasted text must debounce rather than flood provider requests.

## 17. Privacy Specification

1. Telemetry is disabled by default.
2. Translation content is not logged by default.
3. Diagnostic logs must redact credentials.
4. History is local-only.
5. Clipboard is read only after explicit shortcut invocation.
6. Active provider must always be visible in the UI.

## 18. Accessibility Specification

1. Full keyboard navigation is required.
2. All actions must be usable without mouse.
3. Screen-reader labels are required for all controls.
4. Visible focus states are required.
5. User-scalable font size is required.
6. High-contrast compatible theme tokens are required.
7. Shortcut customization must be available through settings UI.

## 19. Repository Specification

The repository contains the following top-level structure.

- `rust/` (cargo workspace: core `rust/app`, UniFFI bindings `rust/ffi`, Linux app `rust/linux`, fake provider `rust/fake-provider`, Linux scenario runner `rust/scenario-linux`, Linux packaging `rust/packaging/linux`)
- `macos/` (Swift app sources, `macos/project.yml`, build scripts, tests, UI tests)
- `docs/`
- `tests/`

### Required Documentation Files

1. `README.md`
2. `docs/architecture.md`
3. `docs/providers/google.md`
4. `docs/providers/libretranslate.md`
5. `docs/self-hosting/libretranslate.md`
6. `docs/packaging.md`
7. `docs/security.md`
8. `LICENSE`

## 20. Build and Run Specification

The repository must support:

1. local development mode
2. production build
3. desktop packaging
4. linting
5. type-checking
6. unit tests
7. end-to-end tests

### Required Commands

- **Build**: `cargo build` from the workspace folder `rust/`; on macOS, generate the project with xcodegen from `macos/project.yml` and build with xcodebuild
- **Lint**: `cargo fmt --all -- --check` and `cargo clippy` with the workspace lints (all and pedantic)
- **Type-check**: the Rust and Swift compilers check types on every build
- **Test**: `cargo test` from the workspace folder `rust/`; the macOS unit tests run with xcodebuild test against the OpenTranslateTests target
- **End-to-end**: the Linux scenario runner in `rust/scenario-linux` drives the app through AT-SPI; the macOS UI scenarios (XCUITest, folder `macos/OpenTranslateUITests`) run only on a GitHub Actions macOS runner as part of CI (owner decision R22/S27), never on the developer's Mac
- **Package**: `rust/packaging/linux/build-appimage.sh` and `rust/packaging/linux/build-deb.sh` (built on Ubuntu 22.04), and `macos/Scripts/build-dmg.sh` for the macOS DMG

## 21. Testing Specification

Proof is native tests only: Rust and Swift unit and integration tests plus the end-to-end scenarios that plain platform accessibility drives (owner decision R26/S31).

## 21.1 Unit Tests

Required for:

1. provider adapters
2. language normalization
3. shortcut parsing
4. history storage
5. settings validation
6. error mapping

## 21.2 Integration Tests

Required for:

1. Google adapter with mocked responses
2. LibreTranslate adapter with mocked responses
3. provider switching
4. document translation workflow
5. credential validation flow

The Rust fake translation server (`opentranslate-fake-provider`, crate folder `rust/fake-provider`) backs the provider-facing tests; no test touches a real provider, a real keychain or Secret Service, a real user data directory, the real clipboard, or the real session bus.

## 21.3 End-to-End Tests

Required for:

1. app launch
2. main translation flow
3. quick translate overlay (follows the overlay feature)
4. history creation and reuse
5. settings persistence
6. disabled provider states
7. document translation capability enable/disable logic

The quick-translate chord itself and the window open/hide/close behaviors are covered by unit and integration tests instead, because passive global key observation and window state cannot be reached by the accessibility tooling that drives the scenarios.

## 22. Release Criteria

A release is acceptable only if all of the following are true:

1. App builds on macOS.
2. App builds on Linux.
3. Text translation works with Google Cloud Translation.
4. Text translation works with LibreTranslate.
5. Auto-detect works on both providers.
6. Supported-language discovery works on both providers.
7. Global shortcut translation works on all target platforms (with the per-platform prerequisites in 10.2).
8. Settings persist across restarts.
9. History persists and can be cleared.
10. Document translation is enabled only when actually supported.
11. Provider credentials are never exposed to the UI layer.
12. Repository is MIT-licensed and complete.

## 23. Explicit Product Decisions

These decisions are fixed and remove ambiguity from the specification.

1. The product is a desktop client only.
2. The shared feature set is provider-neutral first.
3. The design target is a two-pane desktop translator interaction.
4. Provider-specific enterprise features are excluded from the common UI.
5. Google document translation requires Advanced provider configuration.
6. LibreTranslate document translation requires runtime capability confirmation.
7. Translation history is local only.
8. All provider requests are executed in the Rust core.
9. The repository remains MIT.
10. LibreTranslate server remains external to the application.
11. The product contains no Electron and no JavaScript at any point: not in the packages, not in the code, not in what its tests need (owner decision R25/S30).
12. The apps are native on their own platforms and follow their platform's human interface guidelines; they are not replicas of the old web UI (owner decisions R18/S22, S23, R21/S26).

## 24. Final Scope Statement

OpenTranslate Desktop is a MIT-licensed native desktop translator: a shared Rust core, a SwiftUI/AppKit macOS app, and a GTK4 + libadwaita Linux app. It delivers a two-pane desktop translation workflow for:

- text translation
- global shortcut quick translation
- translation history
- document translation when the active provider supports it

The application supports exactly two providers:

- Google Cloud Translation
- LibreTranslate

LibreTranslate configuration includes custom endpoint support for public, private, and local/self-hosted instances.
