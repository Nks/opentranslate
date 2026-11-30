# RN-03 research: Linux app - gtk4-rs + libadwaita (`rust/linux`)

## 0. Verification status - read this first

This run could not open any external source. Both lookup routes the task brief allows failed:

1. WebFetch / WebSearch: named in the session's deferred-tool list, but `ToolSearch` could not load them. `select:WebFetch,WebSearch` and `select:WebFetch` / `select:WebSearch` returned `No matching deferred tools found`; `select:CronCreate,Monitor,WebFetch,WebSearch` returned empty output.
2. `npx ctx7@latest`: both the `library gtk4 ...` and `docs /gtk-rs/gtk4-rs ...` calls returned, verbatim: `✖ Monthly quota reached. You'll receive 20 bonus API requests tomorrow. Upgrade to Context7 Pro for uninterrupted access and higher limits: https://context7.com/plans`

Consequence, per the brief's rule "write 'not found' rather than guess": every statement below that would need a crate version, a release date, a distro package fact, a spec quote or any external behavior is marked `not found (this run)` and paired with the exact source to fetch. All repo-code claims carry a `path:line` I opened this run. Only the repo-verified parts of this file are decision-safe; sections (b), (c), (d), (e), (f) need one re-run with working WebFetch/WebSearch or ctx7 quota (suggest `npx ctx7@latest login` or a `CONTEXT7_API_KEY`) before any ADR is written from them.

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
- Current versions and release dates of the `gtk4`, `libadwaita`, `glib` crates, and the system GTK / libadwaita each needs: `not found (this run)`. Fetch: `https://crates.io/api/v1/crates/gtk4`, `/crates/libadwaita`, `/crates/glib`; the matching `-sys` crate pages on docs.rs and the gtk-rs.org version table.
- Plain gtk-rs with composite templates vs relm4: `not found (this run)` for any comparison. ADR-001 already fixed the stack as gtk4-rs + libadwaita (`rust/DECISIONS.md:5-9`), so relm4 would be an extra framework on top, not a replacement. Repo input for the choice: 4 primary screens + 1 overlay, one settings page with 5 tabs, a history list, provider/language pickers, a drop zone (`app/pages/`, `app/components/` listings). No custom-drawn widget visible in the current UI.
- Async pattern (`MainContext::spawn_local`, glib channels, exact API shapes and whether they interoperate with a tokio core): `not found (this run)`. Fetch: docs.rs `glib::MainContext`, the gtk-rs book async chapter. Note the brief's premise "a core that runs tokio" is not yet an ADR: ADR-001 assigns the core its duties without naming a runtime (`rust/DECISIONS.md:5-9`); the runtime choice belongs to `research/core-crates.md` (RN-03, `rust/MAP.md:20`).
- Repo constraints any async design must honor: live translate fires under `debounceMs: 350` with `requestTimeoutMs: 15_000` and an explicit `translation:cancel` channel (`shared/schemas/settings.ts:88,99`; `electron/ipc/channels.ts:67`).

Recommendation: defer crate version pins and the plain-vs-relm4 call to the re-run. Decide widget budget only after (b) data exists. Whatever the async glue, keep provider HTTP off the GTK main thread: with the verified defaults above a blocking call can freeze the UI for 15 s per request.

Traps:
- A blocking call inside a signal handler freezes the whole window, not just the pane; the debounce/timeout numbers make freezes long and user-visible.
- Two runtimes (tokio in core, glib main context in UI) means cross-thread handoff; getting it wrong shows up as panics or dead UI, not as clean errors. Exact safe pattern `not found (this run)`.

## (b) Distro baseline

Findings:
- GTK4 and libadwaita versions shipped in Ubuntu 22.04, Ubuntu 24.04, Debian 12; libadwaita in Fedora 40 and 41: all `not found (this run)`. Fetch: `https://packages.ubuntu.com/jammy/libgtk-4-1`, `/noble/libgtk-4-1`, `/jammy/libadwaita-1-0`, `/noble/libadwaita-1-0`; `https://packages.debian.org/bookworm/libgtk-4-1` and `.../bookworm/libadwaita-1-0`; `https://packages.fedoraproject.org/pkgs/libadwaita/libadwaita/` (builds per Fedora release).
- "Available since" versions for `AdwNavigationSplitView`, `AdwToolbarView`, `AdwAlertDialog`, `AdwPreferencesDialog`, `AdwToast`: `not found (this run)`. Fetch the class pages at `https://docs.gnome.org/libadwaita/doc/` (each page carries the availability line).
- Repo-verified: today's app constrains nothing here. Electron ships its own runtime; the CI package list contains no system GTK or libadwaita (` .github/actions/linux-electron-deps/action.yml:13-28`). The baseline is a fresh decision.

Recommendation: pick the distro support set first (it is a product call, section "Open questions"), then set the minimum libadwaita to the version on the oldest supported distro, and use only widgets at or under it; every widget above the baseline needs a fallback or a reason. No specific version numbers this run - `not found`.

Traps:
- Whether an AppImage can bundle past the system libadwaita (which decides how hard the baseline bites): `not found (this run)`; check linuxdeploy-plugin-gtk behavior before assuming.
- LTS availability lag between GTK4 and libadwaita on old distros: `not found`; verify per distro.

## (c) UI tests through accessibility in a container

Findings (repo side):
- The parity plan already fixes the Linux driver surface as AT-SPI: scenario layer runs "Linux (AT-SPI)" (`rust/DECISIONS.md:17-25`, list item 3).
- The homelab image is specified to include "Xvfb + AT-SPI" (`rust/MAP.md:22`, RN-04).
- CI already proves a working headless pattern on Linux: `xvfb-run --auto-servernum --server-args="-screen 0 1280x960x24"` (`checks.yml:45`; same args in `package.yml:85`), and the AT-SPI bridge library `libatk-bridge2.0-0t64` is already installed for the Electron stack (`action.yml:17`).
- Root-in-container is a known problem today for Electron and is solved by running the smoke test as a non-root user (`docs/packaging.md:199-203`).

Findings (external): GTK4's AT-SPI support details, whether any env var gates it, how the at-spi2 registry starts on the session/accessibility bus, Xvfb vs a headless Wayland compositor for GTK4 specifically, and the current state of dogtail / pyatspi / the Rust `atspi` crate: all `not found (this run)`. Fetch: `https://docs.gtk.org/gtk4/` accessibility pages, AT-SPI2 docs on freedesktop/gitlab.gnome.org, dogtail at `gitlab.gnome.org/GNOME/dogtail`, `https://crates.io/api/v1/crates/atspi`. A minimal Dockerfile package list therefore `not found (this run)`; do not assemble one from memory.

Recommendation: reuse the proven `xvfb-run` pattern from `checks.yml:45` as the container's display until the re-run proves otherwise; build the AT-SPI driver in the same language as the test runner it joins (the parity matrix runs all three stacks against one scenario list, ADR-003). Choose the driver after the re-run enumerates working options; do not pre-pick dogtail.

Traps:
- GTK4's a11y stack differs from Electron's ATK-bridge setup; the `libatk-bridge2.0-0t64` precedent is necessary-looking but was installed for Chromium, not GTK4 - verify what GTK4 actually needs.
- An accessibility bus that never starts makes every AT-SPI test silently time out, which in a CI matrix reads as "flaky test", not "missing service". Verify how the registry is activated before writing the scenario runner.

## (d) Packaging

Findings (repo side):
- Today's Linux config, verified exactly: `electron-builder.yml:67-73` sets targets `AppImage` and `deb`, `category: Utility`, icon dir `build/icons/`, maintainer `OpenTranslate Desktop contributors <contributors@opentranslate.example>`.
- The rewrite plan already commits to "Linux AppImage + deb" (`rust/MAP.md:74`, RN-32).
- Release publishing counts installers against `SUPPORTED_TARGETS` and asserts exactly 6 (`docs/packaging.md:218-222`); dropping Windows (ADR-002) and Electron makes that assertion and its unit test cutover work.
- The app has no auto-update wired (`docs/packaging.md:227-229`), so packaging is plain distribution.

Findings (external): current state and fit of linuxdeploy + gtk plugin, appimage-builder, cargo-deb, and the case for Flatpak as primary for a GTK4 app; desktop-entry, icon and AppStream metainfo requirements: `not found (this run)`. Fetch: `https://github.com/linuxdeploy/linuxdeploy-plugin-gtk`, appimage-builder docs, `https://github.com/mmstick/cargo-deb`, `https://docs.flatpak.org/`, `https://specifications.freedesktop.org/desktop-entry-spec/latest/`, AppStream spec on freedesktop.

Recommendation: stay with the recorded RN-32 decision, AppImage + deb, so packaging parity with today stays 1:1; treat Flatpak as an owner question, not an implementer choice.

Traps:
- A GTK4 AppImage that re-implements the bundle differently than Electron's does will need its own smoke test; today's packaged smoke recipe (`docs/packaging.md:199-203`) is Electron-specific (chrome-sandbox chmod etc.).
- The `deb` from cargo-deb and the deb from electron-builder are not interchangeable artifacts; installer contents are part of the release assertions above.

## (e) Tray, single instance, autostart

Findings (repo side):
- The tray contract to reproduce is fully specified in code: labels `Open OpenTranslate`, `Quick Translate`, `Quit`, tooltip `OpenTranslate Desktop`, Linux icon `tray.png`, click and double-click both open the window, live show/hide from settings, tray quick-translate forwards clipboard text (`electron/main/tray.ts:21-35,87-124`; `electron/main/app-settings-applier.ts:52-65`; `electron/main/index.ts:119-146`).
- The in-repo note (author's claim, could not independently verify this run): Linux tray "requires a working StatusNotifier host", vanilla GNOME "ships without legacy AppIndicator support", and "The app continues to function via the main window" when the icon is absent (`electron/main/tray.ts:77-86`).
- Single instance is required behavior today (lock + focus-on-second-instance), but via Electron's mechanism, not GApplication (`electron/main/index.ts:68-77`).
- Autostart: persisted flag, zero consumers (`shared/schemas/settings.ts:85` + grep); the `openMain` shortcut is likewise stored and never registered (`shared/schemas/settings.ts:95` + grep).
- Consequence of hide + no tray: with `closeBehavior: 'hide'` and no visible tray icon, the only in-app way back today is relaunching the binary and hitting the single-instance focus path (`electron/main/index.ts:74-76,181-209`).

Findings (external): ksni vs libappindicator maintenance and GNOME extension reality, GApplication flags for single-instance semantics, XDG autostart file semantics: `not found (this run)`. Fetch: `https://crates.io/api/v1/crates/ksni`, docs.rs/ksni, the StatusNotifierItem spec on freedesktop, `https://extensions.gnome.org/extension/615/appindicator-support/`, `https://docs.gtk.org/gio/interface.Application.html`, `https://specifications.freedesktop.org/autostart-spec/`.

Recommendation: prefer a pure-Rust SNI implementation (ksni is the candidate named by the brief; verify it this time) over a libappindicator binding; ship the no-tray fallback deliberately - window stays reachable via GApplication activation (the second-launch focus path must survive as `activate` handling), and surface a settings hint when no StatusNotifier host answers. Autostart decision is an owner call (open question).

Traps:
- Default settings are `showTray: true` and `closeBehavior: 'ask'`: on a GNOME without the extension, a user who picks `hide` ends up running invisibly unless activation is rock solid.
- Single-instance via GApplication and single-instance via the tray/activation path must not fight (flag names `not found`; verify).
- An autostart `.desktop` file inside an AppImage cannot self-register; where the file lands per packaging format needs verification.

## (f) Secrets on Linux

Findings (repo side):
- Today: safeStorage-backed ciphertext in `secrets.json`; when encryption is unavailable the vault degrades to in-memory only and reports `stored: true, ephemeral: true` (`electron/services/secrets/vault.ts:8,74,100-122`).
- The `ephemeral` flag crosses the IPC contract (`electron/ipc/channels.ts:141-144`) but no UI consumes it (`app/composables/useSettingsPage.ts:122-125`); today's user gets no signal that the key is session-only.
- The rewrite changes the failure surface: keys move to Secret Service (libsecret), the user re-enters once, old Electron safeStorage blobs are never decrypted and must load as "missing key" (`rust/DECISIONS.md:32-35`).
- Security boundary that constrains any vault design: no get-secret to a UI, core-only access, clipboard/log rules (`rust/DECISIONS.md:53-55`).

Findings (external): keyring crate API, sync vs async variants, required dbus stack, and the exact error behavior when no Secret Service runs (headless, some KDE setups): `not found (this run)`. Fetch: docs.rs/keyring (Linux backend page), `https://crates.io/api/v1/crates/keyring`.

Recommendation: put vault access in the core (it owns secrets per ADR-001), call it asynchronously from the UI (same main-loop rule as (a)), and make the UI state explicit - `stored`, `session only`, `cannot store: no Secret Service` - because ADR-005 makes the degraded path a first-class user-facing state; today's silent ephemeral fallback exists in code but was designed around Electron's availability, not libsecret's.

Traps:
- The AT-SPI test container will likely have no Secret Service daemon, so every UI scenario that touches a key lands on the degraded path unless the container runs one; decide which behavior the parity scenarios exercise.
- A sync keyring call from the UI thread is a dbus round-trip stall; verify whether the chosen API even has a non-blocking form.

## Proposed layout

Crate per ADR-009: `rust/linux` inside the `rust/` cargo workspace (`rust/DECISIONS.md:50-51`). Names below are proposals; module duties each mirror a cited existing file.

```
rust/linux/
  Cargo.toml                 # crate name proposal: opentranslate-linux; deps pinned after re-run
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
    atspi/                   # scenario driver; stack chosen in (c) re-run
  packaging/
    appimage/  deb/  desktop/  icons/  metainfo/   # tool choices per (d) re-run;
                                                 # desktop Category stays `Utility` (electron-builder.yml:72)
```

Keep each module under the 500-line cap and split before 400 (repo-wide rule in `CLAUDE.md` "Code Quality"; the brief's file-size expectations match it).

Commands (proposed; gates run on homelab + GitHub Actions Linux per ADR-007, `rust/DECISIONS.md:41-43`):
- `cargo fmt --all`, `cargo clippy --all-targets`, `cargo test -p opentranslate-linux`
- `cargo build -p opentranslate-linux --release` (linux x64 only, `scripts/packaging/targets.ts:60-63`)
- AT-SPI scenarios inside the container, display wrapped in the proven pattern `xvfb-run --auto-servernum --server-args="-screen 0 1280x960x24"` (`.github/workflows/checks.yml:45`), as a non-root user (`docs/packaging.md:199-203`)

Container image: base and package list `not found (this run)`; must provide display, session dbus, AT-SPI registry, GTK4 + libadwaita runtime, and the (c) driver. Fill in the re-run and feed RN-04 (`rust/MAP.md:22`).

## Open questions for the owner

1. Distro support set for v0.1.x linux x64 (which of Ubuntu 22.04 / 24.04, Debian 12, Fedora current) - it sets the widget budget in (b); versions must be fetched first.
2. Flatpak: primary packaging (typical GTK4 practice) or keep RN-32's AppImage + deb (`rust/MAP.md:74`)?
3. Autostart: implement XDG autostart, or keep `launchAtStartup` a persisted no-op as in today's code?
4. No Secret Service: keep today's silent session-only fallback (`vault.ts:100-110`) or show the state (proposed in (f))?
5. Quick-translate: ship a real overlay window (brief's "overlay", CLAUDE.md product text) or match current code (clipboard text straight into the main window, `electron/main/index.ts:85-95`)? The ADR-003 scenario list needs one answer before RN-26/RN-28.

## Brief corrections

- "five screens and an overlay": `app/pages/` holds 5 route files total; `overlay.vue` is one of them, so 4 main screens + 1 overlay.
- No popup exists today: `createOverlayWindowOptions` is referenced only by its unit test (`tests/unit/electron/overlay-window.test.ts:4`); the chord path forwards text to the main window (`electron/main/index.ts:85-95`).
- "a core that runs tokio": no repo ADR names a runtime yet (`rust/DECISIONS.md:5-9`); the tokio premise is unrecorded, so async guidance above is runtime-agnostic.
- Confirmed exact: `electron-builder.yml` lines 67-73 do hold AppImage + deb + `category: Utility` as the brief states.
- "Single instance through GApplication": current single-instance is Electron's lock (`electron/main/index.ts:68-77`); GApplication is a future mechanism choice, not a description of today's code.

## Re-run checklist (no claims here, just fetches)

crates.io API JSON for `gtk4`, `libadwaita`, `glib`, `relm4`, `ksni`, `keyring`, `atspi`, `cargo-deb`; docs.rs pages incl. `glib::MainContext`; packages.ubuntu.com (jammy, noble: `libgtk-4-1`, `libadwaita-1-0`); packages.debian.org (bookworm: same names); packages.fedoraproject.org (libadwaita, Fedora 40/41 builds); docs.gnome.org libadwaita class pages for the five widgets in (b); docs.gtk.org GTK4 accessibility + gio Application pages; freedesktop autostart, StatusNotifierItem, desktop-entry, AppStream specs; AT-SPI2 registry docs; dogtail/pyatspi docs; docs.rs/keyring Linux backend; github.com/linuxdeploy/linuxdeploy-plugin-gtk; appimage-builder docs; docs.flatpak.org.
