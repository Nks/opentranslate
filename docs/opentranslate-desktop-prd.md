# OpenTranslate Desktop - PRD

## 1. Document Information

### Document Title

OpenTranslate Desktop - Product Requirements Document

### Document Type

PRD

### Product Type

Native desktop translator

### Target Stack

- Rust core (shared by both apps)
- UniFFI (typed Swift bindings)
- Swift 6, SwiftUI + AppKit (macOS 15+)
- GTK4 + libadwaita 1.1 (Ubuntu 22.04+)
- SQLite (rusqlite) for history, JSON file for settings, OS keystore for secrets
- No JavaScript and no Electron anywhere (owner decision R25/S30)

### License Requirement

- MIT

## 2. Product Summary

OpenTranslate Desktop is a native desktop application that delivers a polished two-pane desktop translation experience while allowing the user to select one of two translation backends:

- Google Cloud Translation
- LibreTranslate

The product is a desktop client only. It does not bundle a translation server. It provides a consistent, platform-native user interface for text translation, quick translation from any app, local translation history, and document translation when supported by the active provider.

## 3. Problem Statement

Users want a polished desktop translation application with fast, friction-free text translation, but with the ability to choose their backend:

- a proprietary cloud backend for quality and scale
- an open/self-hosted backend for control and local deployment

There is no fully open-source MIT-licensed desktop client in the defined stack that delivers this exact provider-switching two-pane translator workflow on macOS and Linux.

## 4. Product Objective

Build a production-ready desktop translator that:

1. delivers fast, friction-free text translation on desktop
2. is fully open-source on the client side under MIT
3. runs natively on macOS and Linux
4. lets the user switch between Google Cloud Translation and LibreTranslate
5. supports self-hosted LibreTranslate endpoints
6. keeps credentials and provider communication inside the Rust core, out of reach of the UI layer

Windows is no longer a product target: the last Electron release stays the Windows build for Windows users (owner decision R5/S3).

## 5. Success Criteria

The product is successful when:

1. users can translate text immediately after initial setup
2. users can trigger translation from any application using a global shortcut
3. users can switch providers without changing the rest of the workflow
4. users can configure LibreTranslate via custom endpoint and optional API key
5. the app runs as packaged native software on all supported operating systems
6. the codebase is maintainable, typed, testable, and MIT-licensed

## 6. Product Scope

### 6.1 Included in Release Scope

- desktop application shell
- main translation window
- quick translation overlay
- local history
- provider switching
- provider settings
- supported-language discovery
- source-language auto-detection
- document translation with capability gating
- packaging for macOS and Linux
- complete setup and build documentation

### 6.2 Excluded from Release Scope

- writing assistant
- grammar correction
- browser extension
- OCR/image translation
- voice translation
- speech output
- cloud account system
- sync across devices
- browser integration
- team admin/billing features
- provider-specific enterprise tooling in shared UI
- embedded translation server

## 7. Target Users

### 7.1 Primary Users

1. Users who want a polished desktop translator with provider choice rather than lock-in.
2. Users who want to choose between cloud translation and self-hosted translation.
3. Users who want a local desktop workflow on macOS or Linux.
4. Developers and technical users who want to run LibreTranslate locally or on a private endpoint.

### 7.2 Secondary Users

1. Teams that want to distribute a controlled desktop translator internally.
2. Open-source users who need a desktop translator with transparent code and MIT licensing.

## 8. User Jobs

Users need to:

1. translate text quickly
2. translate selected text from any app
3. select target language once and reuse it
4. switch between providers without learning a new interface
5. save and reuse previous translations locally
6. translate documents when the provider supports it
7. configure a custom LibreTranslate endpoint
8. configure Google Cloud Translation credentials

## 9. User Stories

### Core Translation

- As a user, I want to paste text and see the translation automatically.
- As a user, I want the source language to be auto-detected by default.
- As a user, I want to choose the target language and keep it remembered.
- As a user, I want to swap source and target languages and continue translating.

### Quick Translate

- As a user, I want to select text in any app and translate it with a shortcut.
- As a user, I want the shortcut to focus the main window with my copied text, until the translation overlay ships (owner decision R11/S13).
- As a user, I want the translation popup to appear without opening the full app, once the overlay ships.
- As a user, I want to copy the translated text directly from the popup.

### Provider Selection

- As a user, I want to choose between Google Cloud Translation and LibreTranslate.
- As a user, I want LibreTranslate to support a custom API endpoint.
- As a user, I want LibreTranslate to support an optional API key.
- As a user, I want provider switching without losing the app workflow.

### History

- As a user, I want to view past translations.
- As a user, I want to reopen a previous translation into the editor.
- As a user, I want to clear history.
- As a user, I want to disable history completely.

### Documents

- As a user, I want to upload a document for translation when the active provider supports it.
- As a user, I want the app to clearly tell me when document translation is unavailable.

## 10. Product Requirements

## 10.1 Core Experience Requirements

1. The product must open into the main translation window.
2. The main translation window must provide a two-pane translation layout.
3. Translation must auto-run after text input changes.
4. Source language must default to auto-detect.
5. The product must always display the active provider.
6. The target language must persist between launches.
7. The translation workflow must remain consistent across providers.
8. Returning from Settings, History or Documents must not start a new translation and must not add a history entry (recorded difference from the old app; decision taken while the owner was offline, open to the owner's veto).

## 10.2 Quick Translate Requirements

1. The product must support a global shortcut translation flow.
2. The default shortcut must be:
   - macOS: `Command + C + C`
   - Linux: `Ctrl + C + C`
3. Clipboard content must only be read after explicit shortcut invocation.
4. The popup must show translated text, source detection, target language, and copy action.
5. The popup must support opening the full app.
6. The double-tap shortcut must observe the user's copy keystrokes without intercepting them, so a single copy action continues to work normally in every application.
7. Until the overlay ships as its own change (owner decision R11/S13), the shortcut on the native apps performs the shipped main-window flow: it focuses the main window and places the copied clipboard text into the input pane.
8. On macOS, the quick-translate shortcut requires the user to grant Accessibility permission. The app explains the requirement and points to the correct system settings pane at most once on its own; after the user dismisses it the prompt never reappears by itself, and the state and an Open System Settings action live in Settings (owner decision R20/S25). Without this permission the quick-translate shortcut is unavailable while the rest of the app continues to work for in-window translation.
9. Linux requires no user-granted permission for the shortcut, but it requires an X11 session with the RECORD extension; on a Wayland session the app shows the shortcut as unavailable with the reason.

## 10.3 Provider Requirements

### Google Cloud Translation

The product must support:

- project-level configuration
- credentials file configuration
- text translation
- language detection
- supported-language discovery
- document translation only when configured in supported mode

### LibreTranslate

The product must support:

- custom endpoint configuration
- optional API key
- health check
- text translation
- auto-detection
- supported-language discovery
- runtime capability detection for document translation

## 10.4 History Requirements

1. Successful text translations must be stored locally as history entries.
2. History entries must include source text, translated text, language pair, provider, and timestamp.
3. History must be searchable.
4. History must support clear-all.
5. History must support single-entry deletion.
6. History must be disableable.

## 10.5 Document Requirements

1. The product must provide a dedicated documents screen.
2. The screen must include drag-and-drop and file picker support.
3. Document translation must only be enabled when supported by the active provider.
4. Unsupported provider state must be explained in the UI.
5. Provider-returned translated files must be saved without modification.

## 11. Functional Requirements

## 11.1 Main Window

The main window must contain:

- provider selector
- source language selector
- target language selector
- swap action
- text input area
- translated text output area
- copy translation action
- clear input action
- history access
- settings access

## 11.2 Settings

The settings area must contain the following sections.

### General

- launch at startup
- theme
- default target language
- translation debounce
- history enabled/disabled
- history retention mode

### Shortcuts

- quick translate shortcut
- open main window shortcut
- enable/disable quick translate

### Providers

- Google settings
- LibreTranslate settings

### Advanced

- request timeout
- TLS/self-signed behavior for LibreTranslate
- diagnostic logs viewer
- local data reset

## 11.3 Error Handling

The app must normalize provider errors into explicit user-facing categories:

- network unavailable
- endpoint unreachable
- authentication failure
- TLS/certificate problem
- quota exceeded
- unsupported language pair
- unsupported document type
- invalid response
- internal application error

The app must not erase prior successful translation output automatically on failed requests.

Every failure must produce a visible, non-blocking notification to the user. No user-initiated action may fail silently, regardless of whether the failure originates from network, provider, permission, or file I/O.

## 11.4 Data Persistence

The app must store locally, in its per-user data directory (named opentranslate-desktop on both platforms, so data written by earlier releases is found):

- app settings and provider settings in one versioned JSON settings file
- history entries in a SQLite database
- non-sensitive UI state

Missing or wrong fields in stored data get their default through plain native parsing (owner decision R26/S31). An unreadable settings file makes settings read-only until it can be read again and is never overwritten; a settings file from a newer version is read but never written (owner decision R17/S21).

Sensitive values (API keys) must be stored in the OS credential storage: Keychain on macOS, Secret Service on Linux. Without a system keystore the key is kept only until the app quits, with a visible note in Settings, and never written to disk (owner decision R17/S21).

## 12. Non-Functional Requirements

## 12.1 Security

1. The UI layer must not have direct provider credential access.
2. All provider communication must occur inside the Rust core.
3. The product must contain no JavaScript and no web content, in the apps and in their packages.
4. The Rust code forbids `unsafe` at the workspace level.
5. Logs must redact credentials, and a stored secret is never displayed or logged.

## 12.2 Performance

1. App launch target: under 2 seconds on modern hardware.
2. Quick translate popup open target: under 250 ms excluding network latency.
3. In-flight translation requests must be cancellable.
4. Only the latest request result may update UI state.

## 12.3 Privacy

1. No telemetry by default.
2. No translation content logging by default.
3. History must remain local only.
4. Active provider must always be visible.

## 12.4 Accessibility

1. Full keyboard navigation.
2. Screen-reader labels for all controls.
3. Visible focus states.
4. Adjustable font sizing.
5. Shortcut customization from UI.

## 13. UX Requirements

### Visual Requirements

1. Two-column translator layout.
2. Minimal chrome.
3. Fast copy interaction.
4. Clear provider visibility.
5. Light mode and dark mode.
6. System theme by default.
7. Native platform look: Apple HIG with standard SwiftUI controls on macOS, GNOME HIG with libadwaita 1.1 on Linux; system fonts, colors and icons; tidy and consistent, nothing fancy or custom-drawn (owner decisions R18/S22, S23, R21/S26).

### Interaction Requirements

1. Paste must be fast and immediate.
2. Translation must feel continuous, not form-based.
3. Shortcut popup must be lightweight and interrupt minimally.
4. Provider switching must not force users into separate app flows.

## 14. Technical Requirements

## 14.1 Architecture Requirements

The application must use:

- a shared Rust core crate that owns provider HTTP, settings, history, secrets, documents, quick-translate orchestration, and error normalization
- UniFFI-generated typed Swift bindings between the core and the macOS app
- a direct typed crate API between the core and the Linux GTK app
- native UI layers only: SwiftUI + AppKit on macOS, GTK4 + libadwaita on Linux
- a typed provider adapter abstraction inside the core

## 14.2 Provider Adapter Contract

Each provider must implement:

- `getHealth()`
- `getSupportedLanguages()`
- `detectLanguage(text)`
- `translateText(input)`
- `supportsDocumentTranslation()`
- `translateDocument(input)` when available
- `getCapabilities()`

## 14.3 Packaging Requirements

The product must produce:

- macOS DMG
- Linux AppImage
- Linux deb, built on Ubuntu 22.04 (owner decision R16/S17)

## 15. Repository Requirements

The repository must include:

- `README.md`
- `docs/architecture.md`
- `docs/providers/google.md`
- `docs/providers/libretranslate.md`
- `docs/self-hosting/libretranslate.md`
- `docs/packaging.md`
- `docs/security.md`
- `LICENSE`

The repository structure must contain:

- `rust/` (cargo workspace: core, UniFFI bindings, Linux app, fake provider, scenario runner, packaging scripts)
- `macos/` (Swift app sources, project manifest `macos/project.yml`, scripts, tests, UI tests)
- `docs/`
- `tests/`

## 16. Analytics Requirement

Telemetry is out of scope for the initial release.

If telemetry is ever introduced later, it must be:

- opt-in
- documented
- disabled by default
- non-content-based

## 17. Release Requirements

A release is acceptable only if:

1. the app builds on macOS and Linux
2. Google Cloud Translation text translation works
3. LibreTranslate text translation works
4. auto-detect works on both providers
5. supported-language discovery works on both providers
6. quick translate shortcut works on all target platforms (with the per-platform prerequisites)
7. settings persist after restart
8. history persists and can be cleared
9. document translation is only enabled when actually supported
10. the UI layer has no direct provider credential exposure
11. repository is MIT-licensed and complete

## 18. QA Acceptance Checklist

### Core

- [ ] App launches successfully
- [ ] Main translation window renders correctly
- [ ] Provider selector works
- [ ] Source auto-detect works
- [ ] Target language selection works
- [ ] Swap works correctly
- [ ] Copy translation works
- [ ] Clear input works

### Quick Translate

- [ ] Global shortcut is registered
- [ ] Shortcut focuses the main window with the clipboard text (shipped native path)
- [ ] Global shortcut opens overlay (follows the overlay feature)
- [ ] Overlay translates selected text
- [ ] Overlay can copy translated text
- [ ] Overlay can open full app
- [ ] Overlay closes on `Esc`

### Providers

- [ ] Google config validates correctly
- [ ] Google text translation works
- [ ] LibreTranslate endpoint validation works
- [ ] LibreTranslate text translation works
- [ ] Unsupported provider capabilities are shown correctly

### History

- [ ] History entry created after successful translation
- [ ] History search works
- [ ] History reopen works
- [ ] History single delete works
- [ ] History clear-all works
- [ ] History disable works

### Documents

- [ ] Documents screen visible
- [ ] File picker works
- [ ] Drag-and-drop works
- [ ] Capability gating works
- [ ] Unsupported state message shown correctly
- [ ] Successful translated file can be saved

### Security / Privacy

- [ ] The UI layer cannot access raw credentials
- [ ] Logs redact sensitive data
- [ ] Clipboard read occurs only after explicit shortcut invocation
- [ ] No telemetry enabled by default

### Platform

- [ ] macOS Accessibility prompt appears at most once on its own; Settings shows the state and the Open System Settings action
- [ ] Linux shows the shortcut as unavailable with the reason on a Wayland session
- [ ] Settings and history from earlier releases are read with their data intact

## 19. Explicit Decisions

1. The application is desktop-only.
2. The application is client-only.
3. The repository is MIT.
4. LibreTranslate server remains external.
5. The common UX is provider-neutral and follows a two-pane translator layout.
6. Provider-specific advanced enterprise features are excluded.
7. All provider communication is handled inside the Rust core.
8. Local history is part of the initial release.
9. Global shortcut translation is part of the initial release.
10. Document translation is capability-gated, not assumed.
11. The product contains no Electron and no JavaScript at any point: not in the packages, not in the code, not in what its tests need (owner decision R25/S30).

## 20. Final PRD Statement

OpenTranslate Desktop is a MIT-licensed native desktop translator: a shared Rust core with a SwiftUI/AppKit macOS app (macOS 15 and later) and a GTK4 + libadwaita Linux app (Ubuntu 22.04 and later). It is designed to deliver a polished two-pane desktop translation workflow while allowing the user to choose between Google Cloud Translation and LibreTranslate. The product supports text translation, quick translation from any application, local translation history, and document translation when the active provider supports it. It runs on macOS and Linux and is explicitly defined as a desktop client, not a bundled translation server.
