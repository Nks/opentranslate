# Installation

OpenTranslate Desktop `0.1.1` ships as a pre-release without a Developer
ID certificate. The macOS app is **ad-hoc signed** (sealed but not
notarized), so its first launch must be allowed past Gatekeeper once.
The Linux AppImage and `.deb` need no bypass. Windows is no longer
packaged: it was dropped with the last Electron release (owner rule R5,
`docs/rust-next/MEMORY.md`).

Download the latest binaries from the GitHub releases page:

<https://github.com/Nks/opentranslate/releases/latest>

Each release carries exactly three installers plus one `SHA256SUMS.txt`.

---

## macOS

### Requirements

- macOS 15 or later (the app's floor).
- Apple Silicon only: the dmg is an arm64 build. Intel Macs have no
  build in this release.

### Download

| File |
|---|
| `opentranslate-desktop-0.1.1-mac-arm64.dmg` |

### Install

1. Open the `.dmg`.
2. Drag **OpenTranslate.app** into the **Applications** folder. (The
   bundle is named `OpenTranslate.app`; the app presents itself as
   "OpenTranslate Desktop".)
3. Eject the disk image.

### First open (Gatekeeper)

The app is ad-hoc signed but not notarized, so the first open is blocked
with a message similar to *"Apple could not verify "OpenTranslate
Desktop" is free of malware that could harm your Mac or compromise your
privacy."* (the prompt names the display name, while the bundle on disk
is `OpenTranslate.app`). Allow it once with either path; macOS
remembers the decision.

**Path A - System Settings (no Terminal):**

1. Open **OpenTranslate** from `/Applications` once and dismiss the
   warning with **Done** (or **OK**).
2. Open **System Settings -> Privacy & Security**, scroll to
   **Security**, and click **Open Anyway** next to the OpenTranslate
   entry.
3. Confirm with **Open Anyway** and your password or Touch ID.

**Path B - Terminal (one command):**

```bash
xattr -dr com.apple.quarantine "/Applications/OpenTranslate.app"
```

Then launch normally from Launchpad or Spotlight.

**"… is damaged and can't be opened."** That message means the bundle's
code signature is missing or broken, not that the download is corrupt,
and it offers no **Open Anyway** button. Download the current release,
check its SHA-256 (below), and reinstall; Path B also clears it. If the
problem persists on the current release, file an issue: the release
pipeline is supposed to reject unsealed bundles.

### First-run notes

- Quick-translate requires **Accessibility** permission. macOS prompts
  on first shortcut use; grant it in **System Settings -> Privacy &
  Security -> Accessibility**. The app's Settings > Shortcuts screen
  shows the permission state while it is missing and offers **Open
  System Settings...**.
- The menu bar icon lives in the menu bar (top-right); its menu has the
  Quick Translate entry.
- Provider keys are stored in the macOS Keychain. Because the app is
  ad-hoc signed, a rebuild (for example after an update) can make
  Keychain ask again about the stored item; entering the key once per
  update is the current state until a stable signing identity exists
  (`docs/apple-signing.md`).

---

## Windows

No Windows build is produced. The last Electron release remains the
only Windows artifact; this project ships macOS and Linux only
(`docs/rust-next/MEMORY.md` rule R5).

---

## Linux

### Requirements

- Ubuntu 22.04 or later (the build floor: GTK 4.6, libadwaita 1.1).
  Other distributions need GTK 4 (>= 4.6) and libadwaita (>= 1.1) at
  runtime.
- x86_64. Linux arm64 has no build in this release (deferred, B-059 in
  `docs/rust-next/STATE.md`).

### Download

| Format | File |
|---|---|
| AppImage | `OpenTranslate_Desktop_0.1.1-x86_64.AppImage` |
| Debian / Ubuntu | `opentranslate-desktop_0.1.1_amd64.deb` |

The AppImage bundles the app's library closure; it relies only on the
libraries any desktop already provides (the X11/Wayland client, font and
text stack listed in `docs/packaging.md`).

### Install - AppImage

```bash
chmod +x OpenTranslate_Desktop_0.1.1-x86_64.AppImage
./OpenTranslate_Desktop_0.1.1-x86_64.AppImage
```

To integrate the AppImage with your desktop (icon + menu entry), install
[AppImageLauncher](https://github.com/TheAssassin/AppImageLauncher) and
open the AppImage once; it will offer to register the app.

### Install - Debian / Ubuntu

```bash
sudo dpkg -i opentranslate-desktop_0.1.1_amd64.deb
sudo apt-get install -f
```

The second command resolves any missing dependencies. The package
installs the binary as `opentranslate-linux`; launch it from your
application menu (the entry reads "OpenTranslate Desktop") or run
`opentranslate-linux` from a terminal.

### First-run notes

- The system tray icon requires a working **StatusNotifierItem** host.
  On GNOME, install the [AppIndicator and KStatusNotifierItem
  Support](https://extensions.gnome.org/extension/615/appindicator-support/)
  extension. On KDE, Xfce, MATE, Cinnamon and Budgie the tray works out
  of the box. Without a host the app says so in Settings and keeps the
  tray hidden.
- Quick-translate's global shortcut works on **X11** sessions. Under
  Wayland the shortcut is unavailable (a normal Wayland client cannot
  observe keys); Settings > Shortcuts shows that reason instead of a
  dead control.

---

## Verify download

Each release ships one `SHA256SUMS.txt` listing the SHA-256 of every
installer. Download it next to the installer you picked.

```bash
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

The command checks only the files present in the directory and prints
`OK` for each clean match (`sha256sum -c SHA256SUMS.txt
--ignore-missing` works the same on Linux).

A mismatch means the file is corrupt or tampered with - do **not**
install it; re-download from the official release page.

### Build provenance (GitHub CLI)

Every installer and `SHA256SUMS.txt` carries a signed build-provenance
attestation from the release workflow. With the
[GitHub CLI](https://cli.github.com/) installed:

```bash
gh attestation verify opentranslate-desktop-0.1.1-mac-arm64.dmg --repo Nks/opentranslate
```

A passing check proves the file was built by this repository's release
workflow from the tagged commit. Because the macOS build is ad-hoc
signed only (no Developer ID, gap G-1 in `docs/threat-model.md`), this
attestation and the checksum are the verification path for it.

---

## Troubleshooting

### macOS: the app opens but says nothing about quick-translate

Grant Accessibility (see First-run notes above). The shortcut needs
permission to observe its chord; the app never reads the clipboard
before you press it.

### Linux: no tray icon

Your desktop provides no StatusNotifierItem host. On GNOME install the
extension named above; other desktops host it natively. The app keeps
the tray hidden and says why in Settings rather than pretending.

### Linux (AppImage): the app fails to start on a minimal system

The AppImage expects the AppImage project's excludelist libraries (X11,
fontconfig, harfbuzz, and friends) from the host. Bare or container
installations without a desktop session lack them; install your
distribution's desktop library set or use the `.deb` with its resolved
dependencies.

---

## Reporting issues

File issues at <https://github.com/Nks/opentranslate/issues>. Please
include:

- OS and version (e.g. *macOS 15.2* / *Ubuntu 22.04*).
- Architecture (Apple Silicon / x86_64) and install format
  (dmg / AppImage / deb).
- OpenTranslate Desktop version (the About screen, or the filename you
  downloaded).
- Provider in use (Google Cloud Translation / LibreTranslate) and
  whether the issue reproduces with the other provider.
- Steps to reproduce; what you expected versus what happened.
- The on-screen error text, copied as shown: it is the app's own
  normalized wording and identifies the error category.

Do **not** paste service-account JSON, API keys, or full translation
content into issue reports. The app never displays or logs secret
material; translation text is not written to any log by default.
