# OpenTranslate Desktop

MIT-licensed desktop translator with a two-pane translation workflow.

A Rust core (`rust/app`) powers two native apps: a SwiftUI/AppKit app on
macOS 15 (`macos/`, Apple Silicon) and a GTK4 + libadwaita app on Linux
(`rust/linux`, Ubuntu 22.04 and later, GTK 4.6 / libadwaita 1.1 floor).
Talks Google Cloud Translation and LibreTranslate. Desktop client only:
no server, no accounts, no telemetry.

---

## Features

- Two-pane translation UI with instant results and source auto-detect
- Provider switching (Google Cloud Translation, LibreTranslate) with a
  connection check per provider
- Quick translate via a configurable global shortcut (`Cmd+C+C` /
  `Ctrl+C+C`) through the main-window translation path; the overlay
  popup is later work (owner rule R11). macOS uses a global event
  monitor, Linux listens on X11 and reports the shortcut unavailable
  on Wayland
- Local translation history (sqlite) with search, delete and clear
- Capability-gated document translation (LibreTranslate deployments
  that enable file translation)
- Menu bar / system tray presence with a close-behavior choice
- Light / dark mode (follows system)
- Credentials live in the OS keychain (macOS Keychain, freedesktop
  Secret Service); with no keychain the key stays in memory only until
  the app quits, never on disk. Only the core reads them

---

## Build and run from source

### Linux (GTK4 + libadwaita)

Prerequisites (Ubuntu 22.04 or later): Rust 1.100.1 via rustup (pinned
by `rust/rust-toolchain.toml`), `build-essential`, `pkg-config`,
`libgtk-4-dev`, `libadwaita-1-dev` (the apt set CI installs via
`.github/actions/linux-native-deps`).

```bash
cd rust
cargo build --release -p opentranslate-linux
./target/release/opentranslate-linux
```

### macOS

Prerequisites: macOS 15 or later, Xcode 16.4, `xcodegen`
(`brew install xcodegen`), Rust via rustup with the Apple target
(`cd rust && rustup target add aarch64-apple-darwin`).

```bash
bash macos/Scripts/bootstrap.sh   # builds the Rust core, generates the
                                  # UniFFI Swift bindings and the Xcode
                                  # project (the .xcodeproj is generated,
                                  # not committed)
xcodebuild -project macos/OpenTranslate.xcodeproj -scheme OpenTranslate \
  -configuration Release -derivedDataPath macos/build/dd build
open macos/build/dd/Build/Products/Release/OpenTranslate.app
```

---

## Tests

```bash
# Rust unit + integration tests (run on Linux), from rust/:
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Swift unit tests (macOS):
xcodebuild test -project macos/OpenTranslate.xcodeproj \
  -scheme OpenTranslate -only-testing:OpenTranslateTests \
  -destination 'platform=macOS'

# Linux end-to-end scenario groups over AT-SPI (needs xvfb, dbus and
# at-spi2-core; the runner starts and stops its own display, session
# bus and fake provider), from the repo root after building:
cargo build --release -p opentranslate-linux -p opentranslate-scenario-linux \
  -p opentranslate-fake-provider   # from rust/
./rust/target/release/opentranslate-scenario-linux run --root . \
  --group main --results tests/parity/results/main-linux.json
# groups: main settings history documents quick-translate window
```

The macOS UI suite (`OpenTranslateUITests`, XCUITest against the fake
provider) runs only on GitHub Actions as part of CI; it never takes
over your Mac.

---

## Packages

```bash
bash rust/packaging/linux/build-deb.sh        # deb into rust/packaging/linux/out
bash rust/packaging/linux/build-appimage.sh   # AppImage into rust/packaging/linux/out
bash macos/Scripts/build-dmg.sh               # dmg into macos/build/dmg
```

The deb and AppImage build on Ubuntu 22.04 as a non-root user. The dmg
is arm64 and ad-hoc signed (not notarized). Pushing a `v*` tag that
matches the workspace version runs the full release flow: CI, both
packaging jobs, then a draft GitHub pre-release with the three
installers and `SHA256SUMS.txt`.

---

## Providers

### Google Cloud Translation

Requires a Google Cloud project with the Translation API enabled and a
service account JSON key (or a v2 API key for Basic).

Supports Basic (v2) and Advanced (v3) editions. Document translation
requires Advanced edition with a location configured.

See [docs/providers/google.md](docs/providers/google.md).

### LibreTranslate

Open-source, self-hostable translation API. Supports text translation,
language detection, and optionally document translation.

```bash
# Start a local instance via Docker (serves on http://localhost:5050)
docker compose up -d
```

Configure the endpoint in Settings > Providers > LibreTranslate.

See [docs/providers/libretranslate.md](docs/providers/libretranslate.md)
and [docs/self-hosting/libretranslate.md](docs/self-hosting/libretranslate.md).

---

## Layout

| Folder | What lives there |
|---|---|
| `rust/app` | `opentranslate-core`: provider HTTP, settings, secrets vault, sqlite history, documents, quick-translate, error mapping |
| `rust/ffi` | `opentranslate-ffi`: the UniFFI boundary the macOS app calls (one `CoreObject`; no secret ever crosses it) |
| `rust/linux` | the GTK4 + libadwaita app (links the core directly) |
| `rust/fake-provider` | scripted translation server the tests run against |
| `rust/scenario-linux` | AT-SPI scenario runner |
| `rust/packaging/linux` | deb + AppImage build scripts |
| `macos` | SwiftUI/AppKit app, Swift unit tests, XCUITest suite, build scripts |
| `tests/parity/scenarios` | the scenario groups (main, settings, history, documents, quick-translate, window) |
| `.github/workflows` | CI (Rust gates, Linux scenarios, macOS build + tests, UI tests), packaging, release |

---

## Documentation

| Document | Description |
|---|---|
| [Specification](docs/opentranslate-desktop-spec.md) | Product specification |
| [PRD](docs/opentranslate-desktop-prd.md) | Product requirements |
| [Architecture](docs/architecture.md) | Architecture reference |
| [Security](docs/security.md) | Security model and privacy |
| [Threat model](docs/threat-model.md) | Threat model |
| [Packaging](docs/packaging.md) | Building installers |
| [Apple signing](docs/apple-signing.md) | macOS code signing and notarization |
| [Installation](docs/install.md) | First-open steps for released builds |
| [Google provider](docs/providers/google.md) | Google Cloud Translation setup |
| [LibreTranslate provider](docs/providers/libretranslate.md) | LibreTranslate setup |
| [Self-hosting LibreTranslate](docs/self-hosting/libretranslate.md) | Docker + local deployment |
| [Native rewrite ledger](docs/rust-next/STATE.md) | Current implementation status |
| [Owner statements](docs/rust-next/MEMORY.md) | Owner rules for the native rewrite |

---

## Security

- Credentials are read and used only inside the Rust core and stored
  in the OS keychain (macOS Keychain, freedesktop Secret Service); with
  no keychain the core keeps the key in memory only until the app
  quits and never writes it to disk
- No function ever returns a stored secret to the UI layers or across
  the FFI boundary
- Logs redact secrets and, by default, translation content
- The clipboard is read only when the quick-translate shortcut fires
- No telemetry, no cloud sync; history and settings stay local

See [docs/security.md](docs/security.md).

---

## License

[MIT](LICENSE)
