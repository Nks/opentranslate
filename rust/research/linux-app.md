# RN-03 research: Linux app - gtk4-rs + libadwaita (`rust/linux`)

## 0. Verification status - read this first

This pass (2026-11-30) verified the external claims with read-only documentation fetches (`curl`, GET only, primary sources: crates.io API, docs.rs, gtk-rs.org, docs.gtk.org, libadwaita docs, gitlab.gnome.org raw files, packages.ubuntu.com / packages.debian.org / packages.fedoraproject.org, docs.appimage.org, docs.flatpak.org, specifications.freedesktop.org, GitHub raw files and pages for the named repos); every claim below carries its URL or stays plainly unsettled. The Verification log at the end lists each URL fetched and what it settled.

## 1. What the Linux app must reproduce (all repo-verified)

| Item | Electron behavior today | Source |
|---|---|---|
| Screens | 4 route pages: `index` (translate), `history`, `settings`, `documents`; `overlay` is the 5th route file | `app/pages/` (listing) |
| Settings tabs | General, Providers, Advanced, About, Shortcuts | `app/components/SettingsGeneralTab.vue`, `SettingsProvidersTab.vue`, `SettingsAdvancedTab.vue`, `SettingsAboutTab.vue`, `SettingsShortcutsTab.vue` |
| Main window | `1100` x `720`, min `800` x `560`, `autoHideMenuBar: true` | `electron/main/window-factory.ts:13-19` |
| Overlay window | factory exists: `480` x `320`, `frame: false`, `alwaysOnTop: true`, `skipTaskbar: true`, `resizable: false`, `center: true`; nothing in `electron/` or `app/` ever creates it - only its unit test references it | `electron/main/overlay-window.ts:17-26`; `tests/unit/electron/overlay-window.test.ts:4` |
| Quick-translate today | uiohook-napi global key observer + chord detector, window `CHORD_WINDOW_MS: number = 500`, clipboard read delay `CLIPBOARD_READ_DELAY_MS: number = 100`, default accelerator `CommandOrControl+C+C`; on chord: read clipboard, focus main window, send text via `quick-translate:text`. No popup shown | `electron/services/shortcuts/key-observer.ts:2,43`; `electron/main/quick-translate-controller.ts:40-41,76-88`; `shared/shortcuts/quick-translate.ts:51`; `electron/main/index.ts:85-95` |
| Single instance | `app.requestSingleInstanceLock()`; second launch triggers `mainWindowHost.focusOrRestore()` | `electron/main/index.ts:68-77` |
| Tray | default on (`showTray: true`); Linux icon `tray.png`; tooltip `OpenTranslate Desktop`; menu `Open OpenTranslate`, `Quick Translate`, `Quit`; click and double-click both open the window; toggling `showTray` in settings applies live | `shared/schemas/settings.ts:91`; `electron/main/tray.ts:21-24,35,100-106`; `electron/main/app-settings-applier.ts:52-65` |
| Close behavior | default `ask`; renderer answers `quit` / `cancel` / else hide the window; tray-driven quick translate also exists | `shared/schemas/settings.ts:92`; `electron/main/index.ts:181-209,119-127` |
| Quit policy | non-macOS quits when last window closes; hidden-but-open window keeps the app alive | `electron/main/index.ts:217-221` |
| Autostart | `launchAtStartup` default `false`; no consumer exists anywhere in `electron/` (grep for `startup`/`login` found none) - the flag is persisted and ignored | `shared/schemas/settings.ts:85` |
| `openMain` shortcut | stored (`openMain: 'CommandOrControl+Shift+T'`); no registration found in `electron/` or `app/` (grep `openMain` empty) | `shared/schemas/settings.ts:95` |
| Translation loop | settings carry `debounceMs: 350` and `requestTimeoutMs: 15_000`; a `translation:cancel` channel exists | `shared/schemas/settings.ts:88,99`; `electron/ipc/channels.ts:67` |
| Secrets | `secrets.json` in userData holding base64 safeStorage ciphertext; when `isEncryptionAvailable()` is false the vault stores the key in memory only and `secrets:set` returns `stored: true, ephemeral: true`; `secrets:test` returns `{ present, lastUpdated }` | `electron/services/secrets/vault.ts:8,74,100-122,125-155` |
| Ephemeral UI | the `ephemeral` field is in the IPC response contract; the renderer never reads it (no `ephemeral` hit in `app/`; `api.secrets.set` result discarded) | `electron/ipc/channels.ts:141-144`; `app/composables/useSettingsPage.ts:122-125` |
| Target | linux x64 only | `scripts/packaging/targets.ts:47-64`; `rust/DECISIONS.md:12-14` |
| Packaging today | targets `AppImage` + `deb`, `category: Utility` | `electron-builder.yml:67-73` |
| Linux release count today | 6 installers total across 4 targets; release job asserts the number, tied to `SUPPORTED_TARGETS` by a unit test | `docs/packaging.md:220-222` |
| CI display today | e2e on Linux runs under `xvfb-run --auto-servernum --server-args="-screen 0 1280x960x24"` | `.github/workflows/checks.yml:45`; `.github/workflows/package.yml:85` |
| CI Linux libs today | runner installs `xvfb` + Electron runtime libs including `libatk1.0-0t64`, `libatk-bridge2.0-0t64`, `libxtst6`; the list contains no GTK4 or libadwaita package | `.github/actions/linux-electron-deps/action.yml:13-28` |
| Container smoke today | must run as non-root under `xvfb-run` because Electron "refuses to run as root without `--no-sandbox`" | `docs/packaging.md:199-203` |
| Rewrite decisions | core owns services; Linux app is Rust gtk4-rs + libadwaita; parity scenarios on Linux run via AT-SPI; keys move to Secret Service (libsecret), user re-enters once, old safeStorage blobs load as missing key; no secret ever crosses to a UI; GTK app builds/tests run on homelab with GitHub Actions Linux as gate of record; `rust/linux` is the app crate in the `rust/` workspace; packaging stays "Linux AppImage + deb" | `rust/DECISIONS.md:5-9,17-25,32-35,41-43,50-55`; `rust/MAP.md:74` |

## (a) gtk4-rs and libadwaita-rs

Findings:
- Crate versions (crates.io API `max_stable_version` / `updated_at`): `gtk4` `0.11.5` (2026-09-20, https://crates.io/api/v1/crates/gtk4); `libadwaita` `0.9.2` (2026-07-07, https://crates.io/api/v1/crates/libadwaita); `glib` `0.22.11` (2026-11-14, https://crates.io/api/v1/crates/glib); `relm4` `0.11.0` (2026-04-08, https://crates.io/api/v1/crates/relm4).
- API feature ranges: the `gtk4` 0.11.5 manifest lists features `v4_2` through `v4_24` (https://docs.rs/crate/gtk4/latest/source/Cargo.toml); docs.rs presents the bindings as targeting `GTK 4.0` APIs with the newer ones behind those features ("...APIs. You can access additional...") (https://docs.rs/gtk4/latest/gtk4/). The `libadwaita` crate lists features `v1_1` through `v1_10` (https://docs.rs/crate/libadwaita/latest/features).
- Minimum system GTK / libadwaita the current crates build against: unsettled. The fetched gtk4-rs README states only "Currently, the minimum supported Rust version is `1.83`" and has no system-library table (https://raw.githubusercontent.com/gtk-rs/gtk4-rs/main/README.md); the fetched docs.rs `gtk4-sys` front page (https://docs.rs/gtk4-sys/latest/gtk4_sys/) states none either. Do not pin the crate series to Ubuntu 22.04's GTK 4.6 / libadwaita 1.1 (section (b)) until a gtk-rs release note or version table confirms it.
- Plain gtk4-rs vs relm4: relm4's version is dated above; a primary-source feature comparison was not found in this pass's allowed sources, so the comparison stays a judgement on repo facts, not a verified claim. ADR-001 already fixed the stack as gtk4-rs + libadwaita (`rust/DECISIONS.md:5-9`), so relm4 would be an extra framework on top, not a replacement. Repo input for the choice: 4 primary screens + 1 overlay, one settings page with 5 tabs, a history list, provider/language pickers, a drop zone (`app/pages/`, `app/components/` listings). No custom-drawn widget visible in the current UI.
- Async pattern: `glib::MainContext::spawn_local` exists, signature `fn spawn_local<R: 'static, F: Future<Output = R> + 'static>(...)`, alongside `spawn_local_with_priority`, `spawn_with_priority`, `wakeup`, `with_thread_default` and a `LocalSpawn` trait (https://docs.rs/glib/latest/glib/struct.MainContext.html). The current gtk4-rs book index (https://gtk-rs.org/gtk4-rs/stable/latest/book/) lists no async or threads chapter, so the earlier "book async chapter" fetch target does not exist in that form. A documented tokio<->glib-main-context bridge pattern: unsettled, no fetched allowed source states one; the runtime choice belongs to `research/core-crates.md` (RN-03, `rust/MAP.md:20`) and the brief's "a core that runs tokio" remains a premise, not an ADR (`rust/DECISIONS.md:5-9`).
- Repo constraints any async design must honor: live translate fires under `debounceMs: 350` with `requestTimeoutMs: 15_000` and an explicit `translation:cancel` channel (`shared/schemas/settings.ts:88,99`; `electron/ipc/channels.ts:67`).

Recommendation: pins are now dateable - `gtk4 0.11`, `libadwaita 0.9`, `glib 0.22` - but hold them until the crate minimum system-library versions are confirmed against the distro baseline in (b). Decide widget budget only after the (b) table and the owner's distro call. Whatever the async glue, keep provider HTTP off the GTK main thread: with the verified defaults above a blocking call can freeze the UI for 15 s per request.

Traps:
- A blocking call inside a signal handler freezes the whole window, not just the pane; the debounce/timeout numbers make freezes long and user-visible.
- Two runtimes (tokio in core - a premise, see "Brief corrections" - glib main context in UI) means cross-thread handoff; `spawn_local` and `with_thread_default` exist but the exact safe bridge pattern is unsettled; getting it wrong shows up as panics or dead UI, not as clean errors.

## (b) Distro baseline

Findings (package versions fetched 2026-11-30, version strings quoted from each page heading):

| Distro | `libgtk-4-1` | `libadwaita-1-0` |
|---|---|---|
| Ubuntu 22.04 (jammy) | `4.6.9+ds-0ubuntu0.22.04.2` ("and others", page flags security updates) | `1.1.0-1ubuntu2` |
| Ubuntu 24.04 (noble) | `4.14.2+ds-1ubuntu1` | `1.5.0-1ubuntu2` |
| Debian 12 (bookworm) | `4.8.3+ds-2+deb12u1` | `1.2.2-1` |
| Fedora 43 / 44 / 45 / Rawhide | gtk4 `4.20.4-1.fc43` / `4.22.5-2.fc44` / `4.24.2-1.fc45` / `4.25.1-1.fc46` | `1.8.8-1.fc43` / `1.9.4-1.fc44` / `1.10.0-2.fc45` / `1.10.0-3.fc46` |

  URLs: the four packages.ubuntu.com pages (`/jammy/libgtk-4-1`, `/noble/libgtk-4-1`, `/jammy/libadwaita-1-0`, `/noble/libadwaita-1-0`), the two packages.debian.org bookworm pages, and `https://packages.fedoraproject.org/pkgs/libadwaita/libadwaita/` plus `.../pkgs/gtk4/gtk4/`; see Verification log.
- Fedora 40 and 41: unsettled. The fetched packages.fedoraproject.org pages list only currently supported releases (43, 44, 45, Rawhide in this window); no 40 or 41 row exists on them, and the archive host is not on this pass's allowed list.
- Widget availability ("Available since" lines on the libadwaita main docs, `https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.<Name>.html`): `AdwNavigationSplitView` `Available since: 1.4`; `AdwToolbarView` `Available since: 1.4`; `AdwAlertDialog` `Available since: 1.5`; `AdwPreferencesDialog` `Available since: 1.5`. `AdwToast` carries no class-level availability note on the main docs page; its class page exists in the 1.0 docs (`.../doc/1.0/class.Toast.html`, HTTP 200), so it predates all rows in the table.
- Consequence (arithmetic on the two tables above, not a new source): a jammy (libadwaita 1.1) or bookworm (1.2) baseline can offer only `AdwToast`-era API; `NavigationSplitView` and `ToolbarView` need 1.4, `AlertDialog` and `PreferencesDialog` need 1.5, i.e. noble (1.5) or current Fedora. The libadwaita crate (0.9.2) exposes `v1_1`..`v1_10` features, so per-distro feature gating is mechanically available once the crate's own minimum system version is confirmed (see (a), unsettled).
- Repo-verified: today's app constrains nothing here. Electron ships its own runtime; the CI package list contains no system GTK or libadwaita (`.github/actions/linux-electron-deps/action.yml:13-28`). The baseline is a fresh decision.

Recommendation: decide the distro support set with the table above (owner question 1). If Ubuntu 22.04 or Debian 12 stay in the set, the widget budget on stock libraries is pre-1.4 (Toast only of the five surveyed): `NavigationSplitView`, `ToolbarView`, `AlertDialog`, `PreferencesDialog` are all out unless libadwaita ships inside the bundle, which the named AppImage tooling does not do (trap below). noble plus current Fedora admits the 1.5 set, still below the crate's newest gated feature. Every widget above the baseline needs a fallback or a reason.

Traps:
- AppImage bundling past the system libadwaita: partially settled. linuxdeploy-plugin-gtk's README calls it "an (as of yet experimental) plugin"; it "Copies the GTK libs and sets GTK path related environmental variables" plus schemas, immodules and pixbuf caches, and the usage line takes the app's desktop file and icon as inputs; neither README nor the plugin script handles libadwaita (the single `Adwaita` hit is the theme variable `APPIMAGE_GTK_THEME="${APPIMAGE_GTK_THEME:-"Adwaita:$GTK_THEME_VARIANT"}"`). AppImage itself is bundle-oriented: the AppDir reference says `usr/` "contains applications, (shared) libraries, desktop files, icons etc." (https://docs.appimage.org/reference/appdir.html). So a libadwaita AppImage is possible in principle; a working bundling recipe beyond the plugin's GTK scope: unsettled.
- LTS availability lag between GTK4 and libadwaita, now measured: jammy pairs GTK `4.6.9` with libadwaita `1.1.0`; bookworm `4.8.3` with `1.2.2`; noble `4.14.2` with `1.5.0` - old distros always sit two-plus libadwaita releases behind.

## (c) UI tests through accessibility in a container

Findings (repo side):
- The parity plan already fixes the Linux driver surface as AT-SPI: scenario layer runs "Linux (AT-SPI)" (`rust/DECISIONS.md:17-25`, list item 3).
- The homelab image is specified to include "Xvfb + AT-SPI" (`rust/MAP.md:22`, RN-04).
- CI already proves a working headless pattern on Linux: `xvfb-run --auto-servernum --server-args="-screen 0 1280x960x24"` (`checks.yml:45`; same args in `package.yml:85`), and the AT-SPI bridge library `libatk-bridge2.0-0t64` is already installed for the Electron stack (`action.yml:17`).
- Root-in-container is a known problem today for Electron and is solved by running the smoke test as a non-root user (`docs/packaging.md:199-203`).

Findings (external, fetched 2026-11-30):
- Env-var gate, settled: `https://docs.gtk.org/gtk4/running.html` documents `GTK_A11Y` - "If set, selects the accessibility backend to use." Values: `atspi` ("Selects the AT-SPI accessibility backend"), `accesskit`, `test`, `none` ("Disables the accessibility backend"). Same page: "The test accessibility backend is recommended for test suites and remote continuous integration pipelines."
- Display, settled enough to keep the pattern: the same page lists the GDK backends including `x11` - "Selects the native backend for connecting to X11 servers" - so GTK4 runs on X11 and the existing Xvfb pattern applies; no primary source found requiring headless Wayland for GTK4.
- Registry activation, settled: `https://gitlab.gnome.org/GNOME/at-spi2-core/-/raw/main/bus/README.md`: accessibility "runs in a separate bus just for accessibility purposes", started by the `at-spi-bus-launcher` daemon; apps "Finding the accessibility bus can then be done on demand for normal applications, via the `GetAddress` method"; `registryd` "claims the name `org.a11y.atspi.Registry`". Unconditional session startup comes from the `at-spi-dbus-bus.desktop` XDG autostart file running `at-spi-bus-launcher --launch-immediately`, gated on gsettings `org.gnome.desktop.interface toolkit-accessibility` (and `screen-reader-enabled`). Dependency named: the container needs a working session dbus for the `GetAddress` activation path; gsettings gating is a GNOME-session mechanism, not required for on-demand startup.
- Rust driver, settled: crates.io `atspi` `0.30.0` (2026-05-06, https://crates.io/api/v1/crates/atspi); README: "Higher level, asynchronous, pure Rust AT-SPI2 protocol implementation using zbus" and "you will need to run an async executer like tokio ... or smol" (https://raw.githubusercontent.com/odilia-app/atspi/master/README.md). Caveat: the GitHub repo page HTML contains "Archived" (3 hits) but the banner wording could not be extracted, so repo ownership/maintenance state is unsettled - verify before adopting (https://github.com/odilia-app/atspi).
- dogtail, unsettled: `https://gitlab.gnome.org/GNOME/dogtail/-/raw/main/README.md` and `https://gitlab.gnome.org/dogtail/dogtail/-/raw/main/README.md` returned sign-in redirects, `https://gitlab.com/dogtail/dogtail/-/raw/main/README.md` returned "Not Found", and `https://gitlab.gnome.org/GNOME/dogtail` returned HTTP 302; the brief's `gitlab.com/dogtail` path does not exist. pyatspi: not found in this pass's allowed sources.
- Minimal container package list: still unsettled by design. The sources above fix what the container must provide (display, session dbus, at-spi2-core bus launcher + registryd, GTK4 + libadwaita runtime); per-image package names were not verifiable from an allowed page.

Recommendation: reuse the proven `xvfb-run` pattern from `checks.yml:45` - GTK4's documented `x11` backend supports it. For the scenario lane, drive the real `atspi` backend over the accessibility bus (the ADR-003 "Linux (AT-SPI)" lane); note GTK's docs recommend the `test` backend for CI pipelines, so RN-04 should decide explicitly which backend each Linux lane selects. Build the driver in the same language as the runner it joins (one scenario list, three stacks, ADR-003); the Rust `atspi` crate is the only driver candidate whose release cadence this pass could date. Do not pre-pick dogtail: its status is unsettled.

Traps:
- The `libatk-bridge2.0-0t64` precedent was installed for Chromium, not GTK4. GTK4 speaks AT-SPI through its own built-in `atspi` backend over the accessibility bus (running.html + bus README above); ATK itself remains "the basic ... library to make applications and GUI toolkits accessible" in the at-spi2-core README, a GTK3-era path GTK4 does not use the same way.
- An accessibility bus that never starts makes every AT-SPI test silently time out, which in a CI matrix reads as "flaky test", not "missing service". The activation mechanism is now known (on-demand `GetAddress` via the session bus launcher); the failure mode is a missing session dbus or missing at-spi2-core install, after which the call cannot be served and the test hangs.


## (d) Packaging

Findings (repo side):
- Today's Linux config, verified exactly: `electron-builder.yml:67-73` sets targets `AppImage` and `deb`, `category: Utility`, icon dir `build/icons/`, maintainer `OpenTranslate Desktop contributors <contributors@opentranslate.example>`.
- The rewrite plan already commits to "Linux AppImage + deb" (`rust/MAP.md:74`, RN-32).
- Release publishing counts installers against `SUPPORTED_TARGETS` and asserts exactly 6 (`docs/packaging.md:218-222`); dropping Windows (ADR-002) and Electron makes that assertion and its unit test cutover work.
- The app has no auto-update wired (`docs/packaging.md:227-229`), so packaging is plain distribution.

Findings (external, fetched 2026-11-30):
- linuxdeploy + gtk plugin: settled to "exists, experimental, GTK-only" - see the quoted README and script findings in (b) Traps; usage form: `./linuxdeploy-x86_64.AppImage --appdir AppDir --plugin gtk --output appimage --icon-file mypackage.png --desktop-file mypackage.desktop` (https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/README.md) - the desktop file and icon are inputs the app must already provide.
- cargo-deb: settled. crates.io `3.8.0` (2026-09-01); the `repository` field now points to `https://github.com/kornelski/cargo-deb` (the `mmstick/` attribution in the earlier draft is stale). README: "automatically creates binary Debian packages (`.deb`) from Cargo projects"; `[package.metadata.deb]` supports `depends = "$auto"`, `section`, `assets`, `maintainer`; "Requires Rust 1.76+." (https://raw.githubusercontent.com/kornelski/cargo-deb/main/README.md)
- appimage-builder: unsettled - its documentation host is not on this pass's allowed primary-source list, so its current state could not be read from a primary source.
- Flatpak: docs define it as "a framework for distributing desktop applications across various Linux distributions" and as "a system for building, distributing, and running sandboxed desktop applications on Linux" (https://docs.flatpak.org/en/latest/introduction.html). A primary source calling Flatpak the standard primary format for GTK4 apps: not found in this pass; the "case for Flatpak" stays a judgement, not a verified fact.
- Desktop entry: settled. "Desktop Entry Specification", "Version 1.5", "Publication Date: 2020-04-27" (https://specifications.freedesktop.org/desktop-entry/latest/index.html; the older `desktop-entry-spec/...` URL now 301s). Note: the 1.5 pages checked do not enumerate main categories (no `Utility` hit on recognized-keys.html or the appendix pages), so the app's `Utility` requirement stays cited to `electron-builder.yml:72`, not to the spec text.
- Icons and AppStream: settled at the AppImage layer. AppDir root: exactly one desktop file - "There MUST NOT be more than one desktop file in the root directory" - plus an icon and `.DirIcon` (https://docs.appimage.org/reference/appdir.html). AppStream metadata: optional, embedded - "This optional metadata travels inside the AppImage", path convention `/usr/share/metainfo/%{id}.appdata.xml` (https://docs.appimage.org/packaging-guide/optional/appstream.html). AppStream's own full specification host is outside this pass's allowed list: unset here.

Recommendation: unchanged and now evidenced where checkable - stay with the recorded RN-32 decision, AppImage + deb, so packaging parity with today stays 1:1; treat Flatpak as an owner question, not an implementer choice (open question 2).

Traps:
- A GTK4 AppImage that re-implements the bundle differently than Electron's does will need its own smoke test; today's packaged smoke recipe (`docs/packaging.md:199-203`) is Electron-specific (chrome-sandbox chmod etc.).
- The `deb` from cargo-deb and the deb from electron-builder are not interchangeable artifacts; installer contents are part of the release assertions above.

## (e) Tray, single instance, autostart

Findings (repo side):
- The tray contract to reproduce is fully specified in code: labels `Open OpenTranslate`, `Quick Translate`, `Quit`, tooltip `OpenTranslate Desktop`, Linux icon `tray.png`, click and double-click both open the window, live show/hide from settings, tray quick-translate forwards clipboard text (`electron/main/tray.ts:21-35,87-124`; `electron/main/app-settings-applier.ts:52-65`; `electron/main/index.ts:119-146`).
- The in-repo note, comment text re-read this run (`electron/main/tray.ts:77-86`): Linux tray "requires a working StatusNotifier host (KDE Plasma, recent GNOME with extension, XFCE, …)", vanilla GNOME "ships without legacy AppIndicator support", and "The app continues to function via the main window". The note is the Electron author's claim; the GNOME-extension half could not be checked from this pass's allowed sources (see (e)).
- Single instance is required behavior today (lock + focus-on-second-instance), but via Electron's mechanism, not GApplication (`electron/main/index.ts:68-77`).
- Autostart: persisted flag, zero consumers (`shared/schemas/settings.ts:85` + grep); the `openMain` shortcut is likewise stored and never registered (`shared/schemas/settings.ts:95` + grep).
- Consequence of hide + no tray: with `closeBehavior: 'hide'` and no visible tray icon, the only in-app way back today is relaunching the binary and hitting the single-instance focus path (`electron/main/index.ts:74-76,181-209`).

Findings (external, fetched 2026-11-30):
- ksni, settled: crates.io `0.3.8` (updated 2026-11-26 - releases this month), repository `https://github.com/iovxw/ksni` (https://crates.io/api/v1/crates/ksni). README: "A Rust implementation of the KDE/freedesktop StatusNotifierItem specification", MSRV badge `1.80.0`; `ksni::Tray` trait exposes `id`, `icon_name`, `title` and nested `menu` items, spawned via `TrayMethods::spawn` (https://raw.githubusercontent.com/iovxw/ksni/master/README.md). The three labels the app must render (`Open OpenTranslate`, `Quick Translate`, `Quit`, `electron/main/tray.ts:21-24`) fit that menu model.
- libappindicator bindings: not assessed - no allowed source fetched its state; ksni's activity makes the binding question moot as long as the recommendation holds.
- StatusNotifierItem spec location: unsettled. The specifications.freedesktop.org index fetched (https://specifications.freedesktop.org/) carries no StatusNotifier entry, so the spec lives on a host outside this pass's allowed list; ksni's self-description is the only fetched evidence about the protocol surface.
- GNOME AppIndicator extension reality: unsettled by source limit - extensions.gnome.org is not on this pass's allowed list. The tray.ts comment (re-read this run, `electron/main/tray.ts:77-86`) stays an in-repo claim: "tray support requires a working StatusNotifier host ... Vanilla GNOME ships without legacy AppIndicator support ... The app continues to function via the main window".
- GApplication single instance, settled: `https://docs.gtk.org/gio/class.Application.html` (note: `interface.Application.html` 404s on current docs.gtk.org): "The ::activate signal is emitted on the primary instance when an activation is requested". Flags page `https://docs.gtk.org/gio/flags.ApplicationFlags.html`: "NON_UNIQUE Make no attempts to do any of the typical single-instance application negotiation, even if the application ID is given."; "FLAGS_NONE Default flags." So uniqueness-by-registration is the default, the second launch reaches the primary instance's `activate` handler, and that is the port target for Electron's second-instance focus path (`electron/main/index.ts:68-77`).
- XDG autostart, settled: `https://specifications.freedesktop.org/autostart/latest/` ("Desktop Application Autostart Specification"): the user directory "is ~/.config/autostart/" and it "is more important than /etc/xdg/autostart/".

Recommendation: prefer a pure-Rust SNI implementation - ksni is now the evidenced candidate (active, dated above) - over a libappindicator binding; ship the no-tray fallback deliberately: the window stays reachable via GApplication `activate` (the default flags give exactly the second-launch focus path today), and surface a settings hint when no StatusNotifier host answers. Autostart decision stays an owner call (open question 3).

Traps:
- Default settings are `showTray: true` and `closeBehavior: 'ask'` (`shared/schemas/settings.ts:91-92`): on a GNOME without the extension, a user who picks `hide` ends up running invisibly unless activation is rock solid.
- Single-instance via GApplication and single-instance via the tray/activation path must not fight: resolved to "set no flags" - leave the default (no `NON_UNIQUE`) and route both the second launch and the tray open through the same `activate` handler.
- An autostart `.desktop` file inside an AppImage cannot self-register; where the file lands per packaging format remains unsettled - the spec fixes only the two search dirs above.

## (f) Secrets on Linux

Findings (repo side):
- Today: safeStorage-backed ciphertext in `secrets.json`; when encryption is unavailable the vault degrades to in-memory only and reports `stored: true, ephemeral: true` (`electron/services/secrets/vault.ts:8,74,100-122`).
- The `ephemeral` flag crosses the IPC contract (`electron/ipc/channels.ts:141-144`) but no UI consumes it (`app/composables/useSettingsPage.ts:122-125`); today's user gets no signal that the key is session-only.
- The rewrite changes the failure surface: keys move to Secret Service (libsecret), the user re-enters once, old Electron safeStorage blobs are never decrypted and must load as "missing key" (`rust/DECISIONS.md:32-35`).
- Security boundary that constrains any vault design: no get-secret to a UI, core-only access, clipboard/log rules (`rust/DECISIONS.md:53-55`).

Findings (external, fetched 2026-11-30):
- keyring crate, settled: crates.io `4.2.0` (2026-08-29); repository field now `https://github.com/open-source-cooperative/keyring-rs` (https://crates.io/api/v1/crates/keyring). docs.rs front: "This library operates in one of two modes" via the `v1` or `cli` feature (https://docs.rs/keyring/latest/keyring/).
- Linux backend and dbus stack, settled: v1 module page - "On *nix operating systems, the secure credential store is the Secret Service." (https://docs.rs/keyring/latest/keyring/v1/index.html). Features page (https://docs.rs/crate/keyring/latest/features): the default store feature is `zbus-secret-service-keyring-store`; alternates are `dbus-secret-service-keyring-store` and `linux-keyutils-keyring-store`. Dependency named: dbus presence is required for the default Secret Service path.
- Sync vs async, settled for the v1 API: `Entry` lists only synchronous methods - `pub fn new`, `pub fn set_password`, `pub fn get_password`, `pub fn delete_credential`, `pub fn get_secret`, `pub fn set_secret`, `pub fn store_status` - and no async form on that page (https://docs.rs/keyring/latest/keyring/v1/struct.Entry.html). The earlier "does a non-blocking form exist" question: answered no for v1 `Entry`; off-thread dispatch is the only way to keep the UI responsive.
- Exact error when no Secret Service runs (headless container, some KDE setups): unsettled. `store_status` exists but its result variants could not be extracted from the fetched pages; no allowed source states the no-service failure behavior.

Recommendation: put vault access in the core (it owns secrets per ADR-001); because the v1 API is synchronous, dispatch every vault call off the UI thread (same main-loop rule as (a)); make the UI state explicit - `stored`, `session only`, `cannot store: no Secret Service` - because ADR-005 makes the degraded path a first-class user-facing state; today's silent ephemeral fallback exists in code but was designed around Electron's availability, not libsecret's.

Traps:
- The AT-SPI test container will likely have no Secret Service daemon, so every UI scenario that touches a key lands on the degraded path unless the container runs one; decide which behavior the parity scenarios exercise. The degraded path's exact API shape is still the unsettled item above.
- A keyring call from the UI thread is a blocking dbus round-trip (v1 `Entry` has no async variant, per the findings).


## Proposed layout

Crate per ADR-009: `rust/linux` inside the `rust/` cargo workspace (`rust/DECISIONS.md:50-51`). Names below are proposals; module duties each mirror a cited existing file.

```
rust/linux/
  Cargo.toml                 # crate name proposal: opentranslate-linux; dated pins from (a): gtk4 0.11, libadwaita 0.9, glib 0.22, keyring 4, ksni 0.3, atspi 0.30 (crate-vs-system minimums still open, see (a))
  src/
    main.rs                  # GApplication wiring, single-instance + activate-focus (mirrors index.ts:68-77)
    app.rs                   # windows + screen composition
    core_bridge.rs           # opentranslate_core calls via the main-context/channel pattern from (a)
    screens/
      translate.rs           # mirrors app/pages/index.vue
      history.rs             # mirrors app/pages/history.vue
      settings.rs            # mirrors app/pages/settings.vue (5 tabs; see §1)
      documents.rs           # mirrors app/pages/documents.vue
    overlay.rs               # quick-translate window; behavior per open question 5
    tray.rs                  # SNI item; labels mirror tray.ts:21-24; fallback per (e)
    secrets_state.rs         # stored/session-only/no-service surface; mirrors (f)
  tests/
    unit/                    # cargo test; no display needed
    atspi/                   # scenario driver; Rust `atspi` 0.30 is the dated candidate, dogtail unsettled, see (c)
  packaging/
    appimage/  deb/  desktop/  icons/  metainfo/   # tools per (d): linuxdeploy + gtk plugin (experimental), cargo-deb 3.8;
                                                 # desktop Category stays `Utility` (electron-builder.yml:72)
```

Keep each module under the 500-line cap and split before 400 (repo-wide rule in `CLAUDE.md` "Code Quality"; the brief's file-size expectations match it).

Commands (proposed; gates run on homelab + GitHub Actions Linux per ADR-007, `rust/DECISIONS.md:41-43`):
- `cargo fmt --all`, `cargo clippy --all-targets`, `cargo test -p opentranslate-linux`
- `cargo build -p opentranslate-linux --release` (linux x64 only, `scripts/packaging/targets.ts:60-63`)
- AT-SPI scenarios inside the container, display wrapped in the proven pattern `xvfb-run --auto-servernum --server-args="-screen 0 1280x960x24"` (`.github/workflows/checks.yml:45`), as a non-root user (`docs/packaging.md:199-203`)

Container image: base and exact package list still unsettled (deliberately not assembled from memory). The (c) sources name what it must provide: a display under the documented GTK4 `x11` backend, session dbus, at-spi2-core (`at-spi-bus-launcher` + `registryd`), GTK4 + libadwaita runtime, and the (c) driver. Feed RN-04 (`rust/MAP.md:22`).

## Open questions for the owner

1. Distro support set for v0.1.x linux x64 (which of Ubuntu 22.04 / 24.04, Debian 12, Fedora current) - versions are fetched into the (b) table now, and they bite: jammy ships libadwaita `1.1.0-1ubuntu2`, bookworm `1.2.2-1`, both below four of the five surveyed widgets; noble ships `1.5.0-1ubuntu2` (four of five available); current Fedora `1.8.8`-`1.10.0`. Fedora 40/41 are off the package pages entirely. One external input is still missing to make old distros viable at all: the gtk-rs crates' minimum buildable system versions (unsettled in (a)).
2. Flatpak: primary packaging (typical GTK4 practice) or keep RN-32's AppImage + deb (`rust/MAP.md:74`)? This pass fetched what Flatpak *is* (docs.flatpak.org quote in (d)) but found no primary source endorsing it as the standard GTK4 format, so "typical practice" stays an assumption; owner call unchanged.
3. Autostart: implement XDG autostart, or keep `launchAtStartup` a persisted no-op as in today's code? Spec semantics are settled in (e) (`~/.config/autostart/` wins over `/etc/xdg/autostart/`); where each packaging format would put the file is the remaining unknown.
4. No Secret Service: keep today's silent session-only fallback (`vault.ts:100-110`) or show the state (proposed in (f))? keyring v1 is synchronous and defaults to zbus Secret Service (settled in (f)); the degraded path's exact API shape (`store_status` result) is the one fetched gap.
5. Quick-translate: ship a real overlay window (brief's "overlay", CLAUDE.md product text) or match current code (clipboard text straight into the main window, `electron/main/index.ts:85-95`)? The ADR-003 scenario list needs one answer before RN-26/RN-28. Purely a repo/owner call; this verification pass adds nothing external.

## Brief corrections

- "five screens and an overlay": `app/pages/` holds 5 route files total; `overlay.vue` is one of them, so 4 main screens + 1 overlay.
- No popup exists today: `createOverlayWindowOptions` is referenced only by its unit test (`tests/unit/electron/overlay-window.test.ts:4`); the chord path forwards text to the main window (`electron/main/index.ts:85-95`).
- "a core that runs tokio": no repo ADR names a runtime yet (`rust/DECISIONS.md:5-9`); the tokio premise is unrecorded, so async guidance above is runtime-agnostic.
- Confirmed exact: `electron-builder.yml` lines 67-73 do hold AppImage + deb + `category: Utility` as the brief states.
- "Single instance through GApplication": current single-instance is Electron's lock (`electron/main/index.ts:68-77`); GApplication is a future mechanism choice, not a description of today's code.
- `cargo-deb` repository: crates.io's `repository` field now returns `https://github.com/kornelski/cargo-deb`; the earlier fetch target `mmstick/cargo-deb` is stale (ownership moved; crates.io history shows both URLs across versions).
- `keyring` repository: field now `https://github.com/open-source-cooperative/keyring-rs`; `hwchen/keyring-rs` appears only in older version entries.
- libadwaita class pages live at `https://gnome.pages.gitlab.gnome.org/libadwaita/doc/...`, not the `docs.gnome.org/libadwaita/doc/` host named in the old fetch list; fetched at the former.
- docs.gtk.org path corrections: GTK4 environment variables are documented in `running.html` (`gtk4/env-vars.html` returns 404); GApplication is `gio/class.Application.html` (`interface.Application.html` 404s); the flags page is `gio/flags.ApplicationFlags.html` (`enum.ApplicationFlags.html` 404s).
- packages.fedoraproject.org lists only currently supported Fedora releases, so the earlier target "Fedora 40/41 builds" cannot be fetched there anymore.

## Re-run checklist (no claims here, just fetches)

Superseded 2026-11-30: every item listed here was fetched during the verification pass (or found unreachable / off-limits, marked as such in the sections above). Per-item results are in (a)-(f) and in the Verification log below.

## Verification log

One line per URL fetched this pass; what it settled:

- https://crates.io/api/v1/crates/gtk4 - `gtk4` `0.11.5`, updated 2026-09-20 (a).
- https://crates.io/api/v1/crates/libadwaita - crate `libadwaita` `0.9.2`, 2026-07-07 (a).
- https://crates.io/api/v1/crates/glib - `glib` `0.22.11`, 2026-11-14 (a).
- https://crates.io/api/v1/crates/relm4 - `relm4` `0.11.0`, 2026-04-08 (a).
- https://crates.io/api/v1/crates/ksni - `ksni` `0.3.8`, 2026-11-26, repo `iovxw/ksni` (e).
- https://crates.io/api/v1/crates/keyring - `keyring` `4.2.0`, 2026-08-29, repo moved to `open-source-cooperative/keyring-rs` (f).
- https://crates.io/api/v1/crates/atspi - `atspi` `0.30.0`, 2026-05-06, repo `odilia-app/atspi` (c).
- https://crates.io/api/v1/crates/cargo-deb - `cargo-deb` `3.8.0`, 2026-09-01, repo now `kornelski/cargo-deb` (d).
- https://raw.githubusercontent.com/gtk-rs/gtk4-rs/main/README.md - MSRV `1.83` only; no minimum-system-GTK table (a).
- https://docs.rs/crate/gtk4/latest/source/Cargo.toml - features `v4_2`..`v4_24` (a).
- https://docs.rs/gtk4/latest/gtk4/ - bindings presented against `GTK 4.0` APIs, newer behind features (a).
- https://docs.rs/gtk4-sys/latest/gtk4_sys/ - no minimum-system statement found on the front page (a).
- https://docs.rs/crate/libadwaita/latest/features - features `v1_1`..`v1_10` (a).
- https://gtk-rs.org/gtk4-rs/stable/latest/book/installation.html - needs "the Rust toolchain, and the GTK 4 library"; no distro package list.
- https://gtk-rs.org/gtk4-rs/stable/latest/book/ - book index has no async/threads chapter (a).
- https://docs.rs/glib/latest/glib/struct.MainContext.html - `spawn_local` signature + related methods (a).
- https://packages.ubuntu.com/jammy/libgtk-4-1 - `4.6.9+ds-0ubuntu0.22.04.2` ("and others") (b).
- https://packages.ubuntu.com/noble/libgtk-4-1 - `4.14.2+ds-1ubuntu1` (b).
- https://packages.ubuntu.com/jammy/libadwaita-1-0 - `1.1.0-1ubuntu2` (b).
- https://packages.ubuntu.com/noble/libadwaita-1-0 - `1.5.0-1ubuntu2` (b).
- https://packages.debian.org/bookworm/libgtk-4-1 - `4.8.3+ds-2+deb12u1` (b).
- https://packages.debian.org/bookworm/libadwaita-1-0 - `1.2.2-1` (b).
- https://packages.fedoraproject.org/pkgs/libadwaita/libadwaita/ - F43 `1.8.8-1.fc43`, F44 `1.9.4-1.fc44`, F45 `1.10.0-2.fc45`, Rawhide `1.10.0-3.fc46`; no 40/41 rows (b).
- https://packages.fedoraproject.org/pkgs/gtk4/gtk4/ - F43 `4.20.4-1.fc43`, F44 `4.22.5-2.fc44`, F45 `4.24.2-1.fc45`, Rawhide `4.25.1-1.fc46` (b).
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.NavigationSplitView.html - `Available since: 1.4` (b).
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.ToolbarView.html - `Available since: 1.4` (b).
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.AlertDialog.html - `Available since: 1.5` (b).
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.PreferencesDialog.html - `Available since: 1.5` (b).
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.Toast.html - no class-level availability note (b).
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/1.0/class.Toast.html - HTTP 200: Toast exists in 1.0 (b).
- https://docs.gtk.org/gtk4/ - index points at `running.html` for environment variables.
- https://docs.gtk.org/gtk4/env-vars.html - 404; docs path corrected in (a)/(Brief corrections).
- https://docs.gtk.org/gtk4/running.html - `GTK_A11Y` values `atspi`/`accesskit`/`test`/`none`, `test` recommended for CI, GDK `x11` backend (c).
- https://gitlab.gnome.org/GNOME/at-spi2-core/-/raw/main/README.md - repo roles: separate a11y bus, `registryd`, ATK described for toolkits (c).
- https://gitlab.gnome.org/GNOME/at-spi2-core/-/raw/main/bus/README.md - `at-spi-bus-launcher`, on-demand `GetAddress`, `org.a11y.atspi.Registry`, gsettings-gated autostart (c).
- https://raw.githubusercontent.com/odilia-app/atspi/master/README.md - async pure-Rust AT-SPI2 over zbus; needs tokio/smol executor (c).
- https://raw.githubusercontent.com/odilia-app/atspi/main/README.md - same text; no move/notice at top (c).
- https://github.com/odilia-app/atspi - page HTML contains `Archived` (3 hits); banner wording not extractable; maintenance state stays unsettled (c).
- https://gitlab.gnome.org/GNOME/dogtail/-/raw/main/README.md - sign-in redirect, nothing settled (c).
- https://gitlab.gnome.org/GNOME/dogtail - HTTP 302 (c).
- https://gitlab.gnome.org/dogtail/dogtail/-/raw/main/README.md - sign-in redirect (c).
- https://gitlab.com/dogtail/dogtail/-/raw/main/README.md - "Not Found"; brief's `gitlab.com/dogtail` path does not exist (c).
- https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/README.md - "as of yet experimental"; GTK libs/schemas/immodules/pixbuf bundling steps; desktop file and icon are inputs; no libadwaita (b,d).
- https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh - single `Adwaita` hit is the `APPIMAGE_GTK_THEME` variable, not libadwaita (b).
- https://raw.githubusercontent.com/kornelski/cargo-deb/main/README.md - deb builder behavior, `$auto` deps, `section`, Rust 1.76+ (d).
- https://docs.appimage.org/ - section index; optional/ holds `appstream.html` and `updates.html` (d).
- https://docs.appimage.org/reference/appdir.html - exactly one root `.desktop` file (MUST), `.DirIcon`/icon, `usr/` carries shared libraries (b,d).
- https://docs.appimage.org/packaging-guide/optional/index.html - AppStream + updates pages confirmed (d).
- https://docs.appimage.org/packaging-guide/optional/appstream.html - metainfo optional, "travels inside the AppImage", `/usr/share/metainfo/%{id}.appdata.xml` (d).
- https://docs.flatpak.org/en/latest/introduction.html - Flatpak definition quotes (d).
- https://specifications.freedesktop.org/ - index: `autostart/latest`, `desktop-entry/latest` exist; no StatusNotifier entry (d,e).
- https://specifications.freedesktop.org/desktop-entry/latest/ - same doc as index.html below.
- https://specifications.freedesktop.org/desktop-entry/latest/index.html - "Desktop Entry Specification", Version 1.5, 2020-04-27 (d).
- https://specifications.freedesktop.org/desktop-entry/latest/recognized-keys.html - no main-category enumeration; no `Utility` (d).
- https://specifications.freedesktop.org/desktop-entry/latest/historical-items.html - no `Utility` (d).
- https://specifications.freedesktop.org/desktop-entry/latest/apes05.html - no `Utility` (d).
- https://specifications.freedesktop.org/desktop-entry-spec/latest/ - 301; current path is `desktop-entry/latest/` (d).
- https://specifications.freedesktop.org/autostart/latest/ - `~/.config/autostart/` "more important than /etc/xdg/autostart/" (e).
- https://docs.gtk.org/gio/class.Application.html - `::activate` "emitted on the primary instance when an activation is requested" (e).
- https://docs.gtk.org/gio/interface.Application.html - 404; path corrected in (Brief corrections) (e).
- https://docs.gtk.org/gio/enum.ApplicationFlags.html - 404; flags moved.
- https://docs.gtk.org/gio/flags.ApplicationFlags.html - `NON_UNIQUE` quote ("Make no attempts to do any of the typical single-instance application negotiation..."); `FLAGS_NONE` "Default flags." (e).
- https://docs.rs/keyring/latest/keyring/ - v1/cli two-mode front page (f).
- https://docs.rs/keyring/latest/keyring/v1/index.html - "On *nix operating systems, the secure credential store is the Secret Service." (f).
- https://docs.rs/crate/keyring/latest/features - default `zbus-secret-service-keyring-store`; `dbus-secret-service-keyring-store`, `linux-keyutils-keyring-store` (f).
- https://docs.rs/keyring/latest/keyring/v1/struct.Entry.html - `set_password`/`get_password`/`delete_credential`/`store_status` are synchronous `pub fn`s (f).
- https://docs.rs/keyring/latest/keyring/v1/enum.StoreResult.html - fetch returned nothing usable; degraded-path result shape stays unsettled (f).
