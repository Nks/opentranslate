# Packaging

OpenTranslate Desktop ships two native apps built from one Rust core. This
document covers the packaging scripts and the workflows that run them.
The old Electron packaging pipeline (electron-builder with its Node build
scripts) is gone from this branch with the old stack.

| Piece | Lives in | Run by |
|---|---|---|
| Linux deb + AppImage | `rust/packaging/linux/` | `.github/workflows/package.yml` (ubuntu-22.04) or the scripts by hand on Ubuntu 22.04 |
| macOS dmg | `macos/Scripts/build-dmg.sh` | `.github/workflows/package.yml` (macos-15) or the script by hand on macOS |
| Release publish | `.github/workflows/release.yml` | a `v*` tag push |

All artifacts take their version from a single place: `[workspace.package]
version` in `rust/Cargo.toml` (the Linux scripts) and the app `Info.plist`
`CFBundleShortVersionString` (the dmg), which the release bump keeps equal
to the workspace version. `release.yml` refuses a tag that does not equal
`v` + the workspace version.

---

## Release Targets

| Platform | Arch | CI runner | Artifacts |
|---|---|---|---|
| macOS 15+ | arm64 | `macos-15` | `opentranslate-desktop-<ver>-mac-arm64.dmg` |
| Linux (Ubuntu 22.04+) | x86_64 | `ubuntu-22.04` | `OpenTranslate_Desktop_<ver>-x86_64.AppImage`, `opentranslate-desktop_<ver>_amd64.deb` |

Every script prints the artifact path it wrote; the Linux AppImage script
also prints its size. The names come from the scripts themselves:

- dmg: `${PACKAGE_BASE_NAME}-${version}-mac-${ARCHITECTURE}.dmg` in
  `macos/Scripts/build-dmg.sh`, so today `macos/build/dmg/
  opentranslate-desktop-0.1.1-mac-arm64.dmg`. The app bundle inside is
  `OpenTranslate.app` on a volume named `OpenTranslate Desktop <version>`.
- AppImage: `${PRODUCT_NAME// /_}-<version>-x86_64.AppImage` in
  `rust/packaging/linux/build-appimage.sh`, so today `rust/packaging/
  linux/out/OpenTranslate_Desktop_0.1.1-x86_64.AppImage`.
- deb: `${PACKAGE_NAME}_<version>_<arch>.deb` in
  `rust/packaging/linux/build-deb.sh`, `arch` read from
  `dpkg --print-architecture` and stamped into the control file
  (`amd64` on the Ubuntu 22.04 CI host; the deb script itself only
  refuses a non-22.04 release or root, never an architecture - the
  host's Debian arch is simply what it packages). The refusal of a
  non-amd64 host exists only in `build-appimage.sh`.
  Today: `rust/packaging/linux/out/opentranslate-desktop_0.1.1_amd64.deb`.

The binary the Linux packages carry is `opentranslate-linux`
(`/usr/bin/opentranslate-linux` after install; the desktop entry and the
AppRun start it). The package name is `opentranslate-desktop` and the GTK
application id is `com.opentranslate.desktop`.

Architectures are deliberately narrow:

- macOS: arm64 only. The Rust core is built for
  `aarch64-apple-darwin` alone; a universal build needs a second cargo
  build, a lipo step and project changes (`macos/Scripts/build-dmg.sh`
  usage text). Not done.
- Linux: x86_64 in the releases, because the AppImage script refuses
  non-amd64 hosts and the deb builder runs on the amd64 22.04 CI
  runner (its `Architecture` is the host's Debian arch). Linux arm64 is
  deferred (B-059 in the "Deferred from the old backlog" section of
  `docs/rust-next/STATE.md`).

---

## Linux: `rust/packaging/linux/`

Both builders share `linux-package-common.sh`: the constants above, the
Ubuntu 22.04 and non-root refusals (`require_ubuntu_2204`,
`require_nonroot`), the release build
(`cargo build --release --locked -p opentranslate-linux` into
`rust/target`), the desktop entry, the icon staging from
`rust/linux/assets/icons`, and the third-party notices generator
(`cargo tree -p opentranslate-linux --locked -e normal,no-proc-macro`,
license texts from the cargo registry sources, and the MPL-2.0 text
vendored at `rust/packaging/linux/MPL-2.0.txt`).

### The deb (`build-deb.sh`)

1. Builds the release binary and strips it.
2. Stages `/usr/bin/opentranslate-linux`, the GNOME desktop entry, every
   sized icon under `usr/share/icons/hicolor`, and under
   `/usr/share/doc/opentranslate-desktop` a gzipped Debian changelog, the
   license as `copyright`, `CHANGELOG.md` and the crate notices file.
3. Computes `Depends` from the binary's real shared libraries with
   `dpkg-shlibdeps`, pinned to the Ubuntu 22.04 library versions.
   Nothing is bundled.
4. Writes `DEBIAN/md5sums` and dates every staged file from
   `SOURCE_DATE_EPOCH` (or the last commit's timestamp), so two builds of
   the same tree are byte-identical.
5. Packs with `dpkg-deb --root-owner-group` and prints the path.

The build needs build-essential, pkg-config, libgtk-4-dev,
libadwaita-1-dev, dpkg-dev and desktop-file-utils; the script's usage
text also names `lintian` and `desktop-file-validate` as the tools that
verify the result. `.github/workflows/package.yml` inspects each build
(`dpkg-deb -I` and `-c` for the deb, an extract-and-list of `usr/lib`
for the AppImage).

### The AppImage (`build-appimage.sh`, `appimage-libraries.sh`)

The AppImage is self-contained except for the libraries the AppImage
project's excludelist expects the host to provide (the GNU C library
family, the dynamic loader and the listed X11/font/harfbuzz family).

1. Builds and strips the release binary, then sets its RPATH to
   `$ORIGIN/../lib` with `patchelf`, so no `LD_LIBRARY_PATH` is needed.
2. Downloads three pinned inputs, each verified against a SHA-256 and a
   byte size written in the script, into a reusable cache
   (`APPIMAGE_TOOL_CACHE`): appimagetool 1.9.1, the type2 runtime
   20251108, and the excludelist pinned to a pkg2appimage commit.
3. Stages an AppDir: the library closure of the binary, GIO modules,
   GdkPixbuf loaders, the dconf GSettings module, compiled GSettings
   schemas, fontconfig configuration, the shared MIME database, the
   Adwaita icon theme, the app icons, the desktop entry, and the same
   docs set the deb carries (plus a notice listing every bundled Ubuntu
   package with its copyright). A library that cannot be resolved, a
   missing copyright file, or a bundled shared object carrying its own
   RUNPATH is a build failure.
4. Writes an AppRun that points GTK at the bundled data, keeps host GTK
   4 modules from loading into the bundled one, generates the Pixbuf
   loader cache in a private per-launch directory it cleans up, and
   stops the app on SIGINT/SIGTERM (130/143).
5. Packs it (zstd squashfs, the pinned runtime) and prints the path and
   size, then prints the excludelist entries the build relies on.

Both scripts refuse to run outside Ubuntu 22.04 (jammy) or as root; the
AppImage script additionally refuses a non-amd64 host, and the deb's
`Architecture` comes from the host's `dpkg --print-architecture`. The
pinned GTK 4.6 / libadwaita 1.1 floor (see `docs/architecture.md`) is
what makes the 22.04 build host the right one.

---

## macOS: `macos/Scripts/`

- `bootstrap.sh` runs `build-core.sh`, then `xcodegen generate --spec
  project.yml` (`macos/OpenTranslate.xcodeproj` is generated, never
  committed).
- `build-core.sh` runs `cargo build --release --locked -p
  opentranslate-ffi --lib --target aarch64-apple-darwin`, copies
  `libopentranslate_ffi.a` to `macos/build/core/production` (or
  `macos/build/core/test-vault` with `--test-vault`, the UITest lane's
  core that swaps the keyring for an in-memory vault), and generates the
  Swift UniFFI bindings into `macos/build/generated`. The Xcode prebuild
  script calls it per configuration.
- `build-dmg.sh` runs the bootstrap, builds the app with `xcodebuild
  -configuration Release`, stages `OpenTranslate.app` with an
  `Applications` symlink, writes the third-party notices for the crates
  behind `libopentranslate_ffi.a` into the bundle's `Contents/Resources`,
  signs the staged app **ad hoc** (`codesign --force --deep --sign -`)
  and verifies it (`codesign --verify --deep --strict`), then builds a
  compressed read-only dmg with `hdiutil`. The dmg itself is not signed.
  Output: `macos/build/dmg/opentranslate-desktop-<version>-mac-arm64.dmg`.

The signing state is ad-hoc only: no Developer ID, no hardened runtime,
no notarization. That is a tracked gap (G-1 in `docs/threat-model.md`),
not a step this script can take; see `docs/apple-signing.md` for the
future path and `docs/install.md` for what users do today.

Known differences from the retired dmg: no background picture or fixed
icon positions (they need a Finder-written `.DS_Store`), and arm64 only.

---

## Workflows

| Workflow | Trigger | Does |
|---|---|---|
| `ci.yml` | push to `develop`/`feature/rust-next`, PRs to `develop`, `workflow_call` | `rust` job (ubuntu-22.04): workflow policy check, fmt, clippy, `cargo test --workspace`, release build, GTK/libadwaita feature-floor checks. `linux-ui`: the AT-SPI scenario groups. `macos`: xcodegen build + `OpenTranslateTests`. `scenarios-macos`: XCUITest against the fake provider |
| `package.yml` | `workflow_call`, `workflow_dispatch` | `linux` (ubuntu-22.04): `build-deb.sh`, `build-appimage.sh`, `dpkg-deb -I/-c`, an extract-and-list check of the AppImage, upload `package-linux`. `macos` (macos-15): `build-dmg.sh`, upload `package-macos` |
| `release.yml` | tag `v*` | version guard -> `ci.yml` -> `package.yml` -> publish |

- `package.yml` and `ci.yml` both run a symbol check on the shipped
  artifacts (`nm` over the built app binary and
  `macos/build/core/production/libopentranslate_ffi.a`): the plain
  UniFFI constructor must be present and the `test-vault` constructor
  absent, proving the shipped core was built without the `test-vault`
  dev feature. The packaging scripts avoid feature unification by
  building one package at a time with `-p`.
- Both builders install their apt prerequisites through the composite
  action `.github/actions/linux-native-deps` (`kind: package` matches
  the scripts' usage texts).
- Every `actions/checkout` sets `persist-credentials: false`; the
  third-party actions are pinned to full commit SHAs; every job sets
  `timeout-minutes`. `.github/scripts/check-workflows.sh` is the first
  step of the `rust` job.

### The release publish job

1. Refuses to modify a tag that already has a published (non-draft)
   release; a draft is updated in place.
2. Downloads the `package-linux` and `package-macos` artifacts into one
   folder and asserts exactly 3 installers (`*.dmg`, `*.AppImage`,
   `*.deb`), then writes `SHA256SUMS.txt` over them.
3. Attests build provenance for the three installers and the sums file;
   verify with `gh attestation verify` (see
   [install.md](install.md#verify-download)).
4. Creates a **draft pre-release** with `generate_release_notes: true`,
   attaching only the three installers and `SHA256SUMS.txt`. No
   auto-update metadata: auto-update is deferred (B-G-19 in
   `docs/rust-next/STATE.md`).

### Creating a release

```bash
# bump [workspace.package] version in rust/Cargo.toml
# and CFBundleShortVersionString/CFBundleVersion in
# macos/OpenTranslate/Info.plist to the same value
git commit -am "chore(release): 0.2.0"
git tag v0.2.0
git push origin v0.2.0
```

The version guard compares the tag with
`cargo metadata --no-deps` (all members must share one version). Review
the draft on the GitHub releases page, then publish it manually.

---

## Manual builds

```bash
# on Ubuntu 22.04, non-root, from the repo root:
bash rust/packaging/linux/build-deb.sh        # -> rust/packaging/linux/out
bash rust/packaging/linux/build-appimage.sh   # -> rust/packaging/linux/out

# on macOS (needs xcodegen and the pinned Rust toolchain):
bash macos/Scripts/build-dmg.sh               # -> macos/build/dmg
```

---

## Troubleshooting

### macOS Gatekeeper blocks the app, or says it is "damaged"

The ad-hoc signed app is not notarized: open it once, then **System
Settings -> Privacy & Security -> Open Anyway**, or clear the quarantine
attribute (see [install.md](install.md#first-open-gatekeeper)).
"Damaged" means the bundle seal is missing or broken; `build-dmg.sh`
fails such a build before writing the dmg, and `package.yml` re-runs
`codesign --verify --deep --strict` on the mounted dmg.

### The publish job says the installer count is wrong

`release.yml` expects exactly one `.dmg`, one `.AppImage` and one `.deb`
(`EXPECTED_INSTALLERS: 3`). A count mismatch means a package job wrote
nothing or wrote a duplicate; check `package.yml` job logs before
re-running.

### Artifact sizes

The native packages carry the app binary and, for the AppImage, the
library closure: there is no embedded browser or runtime to ship.

### Developer ID signing and notarization

Not configured; the app is ad-hoc signed. Gap G-1
(`docs/threat-model.md`), intent B-032 (`docs/rust-next/STATE.md`,
"Deferred from the old backlog"). See `docs/apple-signing.md`.
