# Electron main process: quick translate, global shortcut, windows, tray, menus

Behavior of record for `rn/inv-main` at c37fa58, for the native macOS and Linux ports.
Every statement cites code read in this run (`path:line`) or names an outside dependency.
Repo code beats this doc and the spec wherever they disagree; divergences are listed in
"Brief corrections" and per section.

Live paths first. The quick-translate overlay described by spec §10.2 is NOT wired in the
current Electron app: trigger forwards clipboard text into the main window
(`electron/main/index.ts:86-95`). The overlay window factory (`electron/main/overlay-window.ts`)
and overlay page (`app/pages/overlay.vue`) exist but are dead code. Both are documented
separately below.

File map:

| Concern | Files |
|---|---|
| shortcut string grammar | `shared/shortcuts/quick-translate.ts` |
| passive key hook | `electron/services/shortcuts/key-observer.ts` |
| double-tap timing | `electron/services/shortcuts/chord-detector.ts` |
| registration lifecycle | `electron/services/shortcuts/quick-translate-registrar.ts` |
| orchestration + warnings | `electron/main/quick-translate-controller.ts`, `electron/main/quick-translate-messages.ts` |
| app assembly | `electron/main/index.ts` |
| windows | `electron/main/window-factory.ts`, `main-window.ts`, `main-window-close.ts`, `overlay-window.ts` |
| permission | `electron/main/accessibility.ts` |
| tray, menus | `electron/main/tray.ts`, `app-menu.ts` |
| settings side effects | `electron/main/app-settings-applier.ts`, `electron/main/ipc-setup.ts:140-177` |
| preload bridge | `electron/preload/index.ts`, `electron/ipc/channels.ts` |
| renderer consumers | `app/pages/index.vue`, `app/components/ConfirmCloseDialog.vue`, `app/components/ShortcutRecorder.vue`, `app/components/SettingsShortcutsTab.vue`, `app/pages/overlay.vue` |

---

## 1. Chord detection

Pipeline: uiohook-napi global `keydown` events → `key-observer` filter → `chord-detector`
timing → `controller.handleChord` (`electron/main/quick-translate-controller.ts:50-64`).

### 1.1 Observer (`electron/services/shortcuts/key-observer.ts`)

- Passive: observes keydown, does not consume it; the focused app still receives the key
  (file header `key-observer.ts:1-9`; spec §10.2.2).
- One keycode + one modifier per observer. A keydown matches only if
  `event.keycode === options.keycode` (`key-observer.ts:61`) AND the primary modifier is
  held at that event: `meta` → `event.metaKey`, `ctrl` → `event.ctrlKey`
  (`key-observer.ts:65-71`).
- `altKey`/`shiftKey` are in the event shape (`key-observer.ts:15`) but never checked:
  extra modifiers are not enforced.
- keydown only. No keyup listener exists anywhere in the observer or detector.
- `start()` attaches listener then `hook.start()`; double `start()` is a no-op
  (`key-observer.ts:76-84`). `stop()` detaches then `hook.stop()`, swallowing any throw
  (`key-observer.ts:86-101`, comment `:96-97`).
- Hook is the `uIOhook` singleton from `uiohook-napi`, required lazily
  (`key-observer.ts:40-46`). Dependency: `uiohook-napi` internals (node_modules, not read)
  decide double-start behavior and key-repeat event emission.
- macOS requires Accessibility permission for events to flow at all (section 4).
  Dependency for Linux: libuiohook needs X11 input; Wayland session support is a
  libuiohook/OS matter, not code here.

### 1.2 Detector algorithm (`electron/services/shortcuts/chord-detector.ts`)

State: `lastTapTime` (ms, starts 0), one-shot expiry `timer`, `callback`.

`tap()` on every matching keydown (`chord-detector.ts:30-50`):

```
now = Date.now()
elapsed = now - lastTapTime
if elapsed <= windowMs && elapsed > 0:        # :34
    lastTapTime = 0; clear timer; fire onChord callback
else:
    lastTapTime = now
    timer = setTimeout(windowMs) → lastTapTime = 0
```

- Window is inclusive on the upper bound (`elapsed <= windowMs`) and excludes zero:
  two taps stamped in the same millisecond are treated as a first tap (`:34` `elapsed > 0`).
- Only two taps per sequence: after a fire, `lastTapTime = 0` (`:35`), so a third immediate
  tap starts a new window; a run of 3 taps fires once.
- After the window expires silently, the next tap is a fresh first tap.
- No hold/press semantics: a tap IS a keydown. Whether OS key-repeat produces keydowns
  through uiohook is a dependency; the code has no repeat filter, so if the platform does
  emit repeats, a held Cmd+C would register repeated taps and fire the chord.
- Release order is irrelevant: no keyup handling. The modifier only needs to be held at
  each individual keydown event. `reset()` exists (`chord-detector.ts:52-59`) but the
  registrar only calls it via `destroy()` on teardown; modifier release never resets.
- A tap also fires when it is the user's normal single copy: first Cmd+C of the pair IS
  the real OS copy (spec §10.2.1-2: single copy does nothing beyond normal copy).

### 1.3 Constants (verbatim)

| Constant | Value | Location |
|---|---|---|
| `DEFAULT_WINDOW_MS` | `500` | `chord-detector.ts:20` |
| `CHORD_WINDOW_MS` (controller passes as `windowMs`) | `500` | `quick-translate-controller.ts:41,54` |
| `CLIPBOARD_READ_DELAY_MS` | `100` | `quick-translate-controller.ts:40` |
| `DEFAULT_QUICK_TRANSLATE_ACCELERATOR` | `'CommandOrControl+C+C'` | `shared/shortcuts/quick-translate.ts:51` |
| renderer translate debounce `debounceMs` default | `350` | `shared/schemas/settings.ts:89` |

### 1.4 Platform differences

- Modifier source: `CommandOrControl`/`CmdOrCtrl` resolve per platform at parse time:
  `darwin` → `meta`, everything else → `ctrl` (`quick-translate.ts:53-59`). Spec §10.2
  "Default Shortcuts" states macOS `Command + C + C`, Windows/Linux `Ctrl + C + C`.
- macOS additionally needs Accessibility (section 4); no equivalent grant on other
  platforms (spec §10.2 prerequisite 4).
- Display glyphs differ (section 2.5); detection itself is identical otherwise.

---

## 2. Shortcut configuration

### 2.1 String grammar and parse (`shared/shortcuts/quick-translate.ts:109-174`)

1. Reject non-string or whitespace-only: `'Shortcut accelerator must be a non-empty string'`
   (`:114`).
2. Split on `'+'`, trim each token, drop empty tokens (`:117-120`).
   Consequence: `'Ctrl++C'` parses as valid Ctrl+C; empty segments are silently removed.
3. Fewer than 2 tokens: `'Shortcut must include at least one modifier and one key'` (`:123`).
4. Classify tokens: modifier iff lowercase token is `'commandorcontrol'`, `'cmdorctrl'`, or
   a key of `MODIFIER_ALIASES` (`:65-71`).
   `MODIFIER_ALIASES` (`:13-25`): `cmd`, `command`, `meta`, `super`, `win` → `meta`;
   `ctrl`, `control` → `ctrl`; `alt`, `option`, `opt` → `alt`; `shift` → `shift`.
   Duplicate modifiers are collapsed (`:134-136`).
5. No modifiers: `'Shortcut must include at least one modifier'` (`:143`).
   No non-modifier token: `'Shortcut must include a non-modifier key'` (`:147`).
   More than 2 non-modifier tokens: `'Shortcut supports at most two trailing key presses'`
   (`:151`).
6. Key normalization (`normalizeKeyName`, `:89-107`): empty trimmed segment throws
   `'Shortcut key segment is empty'`; single character uppercased (`c` → `C`);
   regex `/^[Ff](\d{1,2})$/` → `F<n>` (`f5` → `F5`); otherwise first char upper, rest
   lower (`space` → `Space`). An unmapped alias token throws
   `Unknown modifier "${token}"` (`:83`).
7. Two key tokens must be equal, else `'Chord shortcut must repeat the same key twice (e.g. C+C)'`
   (`:159`); equal pair sets `chord: 'double'`, one key sets `'single'` (`:155-162`).
8. Modifiers are re-ordered canonically `['meta', 'ctrl', 'alt', 'shift']`
   (`CANONICAL_ORDER` `:27`, applied `:164-166`). Result shape:
   `{ modifier, modifiers, key, chord }` with `modifier = modifiers[0]` (`:168-173`).
   So with `Meta` + `Ctrl` both present, `meta` is primary regardless of written order.

`validateQuickTranslateShortcut` wraps parse, returning `[]` or `[message]`
(`:176-187`).

### 2.2 Registration constraints (beyond grammar) (`quick-translate-registrar.ts:70-123`)

- Key name is looked up in `uiohook-napi`'s `UiohookKey` map
  (`quick-translate-controller.ts:194-199`, `quick-translate.ts:225-236`); missing or
  non-numeric entry fails with `Unsupported key "${shortcut.key}" for global shortcut`
  (`registrar:71-78`). Dependency: the accepted key-name set is the native module's map
  (node_modules, not read here).
- Primary modifier must be `meta` or `ctrl`, else `Primary modifier "${shortcut.modifier}"
  is not supported for the global quick-translate shortcut` (`registrar:80-85`). Alt- or
  shift-primary chords therefore parse fine but never register.
- Order inside `applyInternal`: new detector + observer built, `observer.start()` runs
  BEFORE the old observer is torn down (`registrar:96-116`). Start failure returns
  `{ ok: false, reason: <error message> }` and keeps the old registration
  (`registrar:102-112`). Whether `uIOhook.start()` throws when already started is a
  uiohook-napi dependency; a native port must define explicit swap semantics.
- `apply` also runs parse first; parse failure returns its message as `reason`
  (`registrar:125-141`).

### 2.3 Storage and validation

- Persisted key: `app.shortcuts.quickTranslate`, plus `app.shortcuts.quickTranslateEnabled`
  (`shared/schemas/settings.ts:25-29`). Schema: non-empty string, refine via
  `validateQuickTranslateShortcut(value, 'linux')` with message
  `'Invalid quick-translate shortcut accelerator'` (`:17-23`). Note the fixed `'linux'`
  platform for validation: `CommandOrControl` always validates (maps to ctrl); a mac-only
  `Cmd+...` still validates everywhere.
- Defaults (`shared/schemas/settings.ts:94-96`): `quickTranslate:
  DEFAULT_QUICK_TRANSLATE_ACCELERATOR`, `openMain: 'CommandOrControl+Shift+T'`,
  `quickTranslateEnabled: true`. `openMain` has no consumer anywhere in electron code
  (grep: only schema + types); it is stored dead data.
- Spec §13.3 "Shortcuts" lists "quick translate shortcut / open main window shortcut /
  enable/disable quick translation". Only quick-translate + the enable switch exist in
  code and UI.

### 2.4 Setting it from the UI (`app/components/ShortcutRecorder.vue`, `SettingsShortcutsTab.vue`)

- Recorder always builds a double chord: `buildChordAccelerator` pushes the key twice
  (`ShortcutRecorder.vue:79-84`), tokens `Meta`/`Ctrl`/`Alt`/`Shift` (`:70-77`), joined
  with `'+'` in the order meta, ctrl, alt, shift (`:48-68`). Acceptable keys: single
  `[a-z0-9]` uppercased, `F1`-`F24` (`:36-46`); anything else ignored.
- No modifier at all: emits `'Shortcut must include at least one modifier (Ctrl/⌘/Alt/Shift)'`
  (`:121`) shown as an app toast (`SettingsShortcutsTab.vue:39-41`).
- Parse failure after build emits the parse error message verbatim (`:128-134`).
- Escape during recording cancels, value unchanged (`:106-110`). Button texts: while
  recording `Press shortcut… (Esc to cancel)` (`:169`), set value shown via
  `formatShortcutForDisplay` (`:26-34`), unset shows `(not set - click to record)` (`:175`,
  em dash verbatim). aria-labels: `'Record quick-translate shortcut'` (`:159`),
  `'Cancel recording'` (`:181`), `'Clear shortcut'` (`:190`).
- Clear sets model to `''`; the tab then refuses empty updates with toast
  `'Shortcut cannot be empty. Record a new combo or keep the current one.'`
  (`SettingsShortcutsTab.vue:20-30`). So the persisted value can never be cleared to
  empty; disabling is only via the switch (label `'Enable quick translate'` `:59-64`).
- Field label: `'Quick translate shortcut'`, help `'Click the field, then press the key
  combo you want. The chord pattern (same key pressed twice) is fixed.'` (`:46-48`).

### 2.5 Display formats (`shared/shortcuts/quick-translate.ts:189-223`)

- `formatQuickTranslateShortcut`: `'Meta'`/`'Ctrl'`/`'Alt'`/`'Shift'` + key (+key again
  when double), `'+'`-joined (`:189-206`).
- `formatShortcutForDisplay(shortcut, platform)` (`:208-223`) with `DISPLAY_LABELS`
  (`:29-49`):

| Modifier | darwin | other |
|---|---|---|
| meta | `⌘` | `Win` |
| ctrl | `⌃` | `Ctrl` |
| alt | `⌥` | `Alt` |
| shift | `⇧` | `Shift` |

Default display: macOS `⌘+C+C`, other `Ctrl+C+C`. Note `meta` renders as `Win` on Linux.

### 2.6 Change/disable at runtime (`quick-translate-controller.ts:133-184`, `ipc-setup.ts:149-177`)

Every successful `settings:update` or `settings:reset` calls
`getController()?.applyFromSettings(result.app.shortcuts.quickTranslate,
result.app.shortcuts.quickTranslateEnabled)` (`ipc-setup.ts:149-155`), then the app-settings
applier for `showTray`/`closeBehavior` (`:156-159`).

`applyFromSettings(accelerator, enabled)`:
- Unchanged (`accelerator === lastApplied && enabled === lastEnabled`) → no-op (`:148-150`).
- Disable → `registrar?.stop()` (observer off, hook stopped), remember values (`:152-158`).
- Enable with no registrar or previously disabled → `registerObserver`: Accessibility gate
  first (section 4), build/`apply`; on failure log + warning dialog (2.7). Success records
  `lastApplied`/`lastEnabled` (`:160-166`, `:108-131`).
- Re-registration while active: direct `registrar.apply(accelerator)`, NO Accessibility
  re-check; failure keeps the old shortcut active and shows dialog: title
  `'Quick Translate shortcut not applied'`, message `'The new quick-translate shortcut
  could not be registered'`, detail
  `The previous shortcut "${formatPrevious()}" remains active.\n\nDetails: ${result.reason}`
  (`:169-180`, copy from `quick-translate-messages.ts:32-35`). `formatPrevious` renders
  `lastApplied` via display format, or raw string, or `'(none)'` (`:96-106`).

At startup (`index.ts:263-278`): settings load; on load failure log
`'[main] failed to load settings; using defaults'` and use defaults; then
`controller.start(accelerator, enabled)`. `start` when disabled records values and does
NOT touch the hook or Accessibility (`:133-140`) - no permission dialog if the shortcut
is disabled.

Registrar teardown is hooked to `app 'will-quit'` (`controller:59-61`,
`index.ts:113-115`).

### 2.7 Failure dialog on startup registration (`quick-translate-messages.ts:22-31`, `index.ts:96-108`)

Warning box: `type: 'warning'`, `buttons: ['OK']`. Title
`'Quick Translate unavailable'`, message `'Quick translate shortcut could not be
registered'`, detail per platform + `'\n\nDetails: ${result.reason}'`:
- darwin: `'Could not start the global key observer. Check that OpenTranslate Desktop
  has Accessibility permission in System Settings → Privacy & Security → Accessibility.'`
- other: `'Could not start the global key observer. The quick-translate shortcut will be
  unavailable until the app is restarted.'`

---

## 3. On trigger (live path)

Sequence from the second in-window tap (double chord; single-chord shortcuts fire on the
matching press, `registrar:88-90`):

1. `handleChord` schedules `forwardClipboardText` via `setTimeout(..., 100)`
   (`controller:90-94`, `CLIPBOARD_READ_DELAY_MS` `:40`). Purpose: let the real OS copy
   (the first Cmd+C) land in the clipboard before reading.
2. Clipboard read in main: `clipboard.readText()` (`index.ts:85`), result trimmed
   (`controller:66-73`). Read throw → log `'[quick-translate] clipboard read failed'`,
   treated as empty, silent to the user.
3. Empty or whitespace-only text → return, nothing happens, no focus change
   (`controller:79-81`).
4. Send to main window (`controller:83-88` → `index.ts:86-95`): if no main window object,
   silent return; else `focusOrRestore()` (`main-window.ts:85-98`: restore if minimized,
   show if hidden, focus), then `window.show()` again, then
   `webContents.send('quick-translate:text', text)`. No overlay window is shown.
5. Renderer (`app/pages/index.vue:36-46`): sets `translationStore.sourceText = text`,
   calls `scheduleTranslate()` → debounced (`useDebounceFn`, delay =
   `settings.app.debounceMs`, default 350; `useTranslation.ts:122-125`).
6. Translation call (`useTranslation.ts:29-69`):
   `api.translation.translate({ text, source: providersStore.sourceSelection,
   targetLanguage: providersStore.targetLanguage ?? 'en' })` over channel
   `translation:translate` (`channels.ts:65`). Skipped silently if no active provider
   (`useTranslation.ts:30-32`).
7. Success: output pane filled; history row appended (`useTranslation.ts:55-59,105-119`,
   `history:add`). Target-language memory: the target used is the persisted UI selection
   (`settings.app.activeProvider.targetLanguage`, saved via `useSelectionPersistence`
   → `settings:update`; `useSelectionPersistence.ts:13-23`). If detected source equals
   current target, one auto re-translation with a fallback target from
   `settings.app.targetHistory`, persisted (`useTranslation.ts:71-103`). This is how
   spec §10.2.7 "remembers the last used target" is actually served: through the main
   window's persisted selection, not an overlay store.
8. Failure: normalized error stored for the main-window UI
   (`useTranslation.ts:62-66`); nothing overlay-shaped appears.
9. Esc: nothing in the live path; Esc only exists in the dormant overlay (3.1) and in the
   settings recorder.
10. Copy / open-in-full / retry: only defined in the dormant overlay, none live in this
    path. Spec §10.2.5 lists them for the overlay; the live flow substitutes the main
    window with its own Copy affordances (out of scope here).

Tray-triggered variant (`index.ts:119-127`): same forward but synchronous (no 100ms
delay) and only when a main window exists; no Accessibility check either.

### 3.1 Dormant overlay (documented for parity; not reachable in the Electron app)

- Window factory `electron/main/overlay-window.ts:17-37` (verbatim options):
  `width: 480`, `height: 320`, `show: false`, `frame: false`, `alwaysOnTop: true`,
  `skipTaskbar: true`, `resizable: false`, `movable: true`, `center: true`,
  `backgroundColor: '#ffffff'`; webPreferences same security set as the main window,
  `devTools: process.env.NODE_ENV !== 'production'` (`:28-36`). Position: `center: true`
  only - nothing follows the cursor or active app (spec §10.2.4 says "above the active
  application"; code has no such logic).
- No call site: `git grep createOverlayWindowOptions` matches only its own definition;
  no `BrowserWindow` uses it. The page `app/pages/overlay.vue` is never loaded by any
  window.
- Page UI (`app/pages/overlay.vue`): header line `${detectedLanguage ?? 'Auto'} →
  ${targetLanguage}` and provider name (`:50-60`); loading state shows a spinner icon
  (`:64-72`) until `onMounted` sets `loading = false` (`:42-44`) - it never receives text
  or translation, so it would show an empty body; error branch shows text
  (`:73-78`) but nothing ever sets `error`; buttons `Copy` (aria-label `'Copy translation'`,
  disabled while `translatedText` empty, `:92-100`), `Open Full` (aria-label
  `'Open in full application'`, `:101-108`), `Close` (aria-label `'Close overlay'`,
  `:109-116`); Esc bound to `closeOverlay` via `onKeyStroke('Escape', ...)` (`:40`).
- `openFull`/`close` call `api.quickTranslate.openFull()` / `.close()` which invoke
  channels `'quick-translate:open-full'` / `'quick-translate:close'` with `as never` casts
  (`preload/index.ts:141-150`). Those channels are NOT in `channels` (`channels.ts:53-80`)
  and have no main handler (`ipc-setup.ts` has no quick-translate handlers), so preload's
  allowlist rejects with `preload: channel "${channel}" is not registered`
  (`preload/index.ts:50-58`). Because `invoke` is async, the overlay's try/catch
  (`overlay.vue:23-38`) cannot catch it: Open Full does nothing visible; Close surfaces a
  handled error toast and then `window.close()`.
- Retry action: nowhere in code (spec §10.2.5 lists "retry action").

---

## 4. macOS Accessibility permission (`electron/main/accessibility.ts`)

- Gate call: only on darwin; `systemPreferences.isTrustedAccessibilityClient(false)` -
  the `false` means no system prompt from the check itself (`accessibility.ts:10-16`).
- Non-darwin: returns `true` immediately (`:10-12`).
- Missing permission: returns `false` immediately (`:40`) and asynchronously shows an
  info box (`type: 'info'`, `buttons: ['Open System Settings', 'Later']`,
  `defaultId: 0`, `cancelId: 1`) (`:20-32`) with, verbatim:
  - title: `'Accessibility permission required'`
  - message: `'Enable the quick translate shortcut'`
  - detail: `'OpenTranslate Desktop needs Accessibility permission to detect the
    quick-translate chord anywhere on your Mac. Open System Settings → Privacy &
    Security → Accessibility, enable OpenTranslate Desktop, then relaunch the app.'`
  (`quick-translate-messages.ts:36-46`)
- Button 0 response: `systemPreferences.isTrustedAccessibilityClient(true)` (this second
  call with `true` is what triggers the OS prompt to add the app) AND
  `shell.openExternal('x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility')`
  (`accessibility.ts:34-37`, URL const `:6-7`).
- Gate runs on every `registerObserver` attempt (`controller:109-111`): app start when
  enabled, and `applyFromSettings` whenever enabling or re-enabling.
- Later grant pickup: there is no listener, poll, or timer on permission state. A grant
  made after startup is only detected the next time settings re-apply and hit the gate
  (toggle off/on, or any change while previously disabled - the `!registrar ||
  !lastEnabled` branch `controller:160-167` re-runs `ensureAccessibilityPermission`).
  The active-registration branch (`:169`) skips the check. Test
  `quick-translate-controller.test.ts:171` names exactly this ("starts the observer when
  re-enabled after Accessibility was granted").
- UI while missing: the dialog is the only signal. No window chrome, settings row, or
  tray state shows "shortcut inactive" (spec §10.2.3 asks the UI to reflect it honestly;
  code does not, beyond the one-shot dialog). The detail text's "then relaunch the app"
  is stronger than reality: toggling the setting works without relaunch.
- The `unavailable` warning box (2.7) fires on registrar failure (unsupported key, hook
  start throw), NOT on the permission gate: the gate returns false before any warning
  (`controller:109-111`).

---

## 5. Tray (`electron/main/tray.ts`, wired `electron/main/index.ts:129-154`)

Existence: created at startup iff `app.showTray` (default `true`,
`schemas/settings.ts:80,91`); toggled live by `showTray` settings changes through the
applier (`app-settings-applier.ts:51-67`, `ipc-setup.ts:156-159`): show when turned on,
destroyed when turned off. Destroyed on `before-quit` (`index.ts:223-227`). Idempotent
create/destroy (`tray.ts:90-115`).

Icon (`tray.ts:26-47`, base dir `electron/main/runtime-paths.ts:17` =
`<distElectronDir>/../build/icons/tray`, files present under `build/icons/tray/`):
- darwin: `trayTemplate@2x.png`, `setTemplateImage(true)`
- win32: `tray.ico` (target dropped by ADR-002; code branch remains)
- other: `tray.png`

Tooltip: `'OpenTranslate Desktop'` (`tray.ts:21,97`).

Menu, in order (`tray.ts:49-75`; no `enabled` field is ever set: all items always
enabled; no checkmarks; menu rebuilt per create):

| Label (verbatim) | Action |
|---|---|
| `Open OpenTranslate` | `focusOrRestore()` on main window (no-op if none) (`index.ts:136-138`, `main-window.ts:85-98`) |
| `Quick Translate` | if main window exists: `focusOrRestore()` + `show()` + `forwardClipboardText()` (no delay) (`index.ts:119-127`); silent no-op otherwise |
| separator | - |
| `Quit` | `isQuitting = true; app.quit()` - bypasses the close-ask dialog (`index.ts:140-143`) |

Direct tray interactions: `click` → `onOpen`, `double-click` → `onOpen` (`tray.ts:100-106`).
On macOS a double-click also fires click first; both call the same handler.
Context menu opens on right-click (platform tray default).

Linux dependency: needs a StatusNotifier/AppIndicator host; without one the icon never
appears but the app still runs (`tray.ts:82-85` comment; GNOME without extension).

---

## 6. App menu (`electron/main/app-menu.ts`)

Installed once at startup: `Menu.setApplicationMenu(buildAppMenu({ allowDevTools,
appName: app.name }))` (`index.ts:251-254`). `allowDevTools = !app.isPackaged ||
process.env.OPENTRANSLATE_DEVTOOLS === '1'` (`devtools-policy.ts:3-5`).
`app.name`: packaged = `OpenTranslate Desktop` (`electron-builder.yml:2` productName);
unpackaged = `opentranslate-desktop` (`package.json:2`).

Every item is an Electron built-in role; the code sets no labels (except the app-menu
label) and no accelerators (roles supply Electron's built-in label/accelerator pairs).
Dependency: exact visible titles and accelerators for roles below come from Electron
itself (out-of-repo). Template (`app-menu.ts:69-84`):

| Top level | Condition | Submenu items, in order (`app-menu.ts:16-67`) |
|---|---|---|
| app menu (label = `app.name`) | darwin only | `role: 'appMenu'` (Electron default set: About, Services, Hide, Quit ...) |
| `role: 'editMenu'` | always | `undo`, `redo`, separator, `cut`, `copy`, `paste`, [`pasteAndMatchStyle` darwin only], `delete`, `selectAll` |
| `role: 'viewMenu'` | always | `reload`, `forceReload`, separator, `resetZoom`, `zoomIn`, `zoomOut`, separator, `togglefullscreen`; darwin+non-mac same; then separator + `toggleDevTools` only when `allowDevTools` |
| `role: 'windowMenu'` | always | Electron default (Minimize, Zoom, ...) |

No File menu, no tray-like quit item, no custom menu entries. View submenu never starts
or ends with a separator (`app-menu.test.ts:147-148` asserts).

---

## 7. Window lifecycle

### 7.1 Main window (`window-factory.ts:10-31`, `main-window.ts:31-105`)

Options verbatim: `width: 1100`, `height: 720`, `minWidth: 800`, `minHeight: 560`,
`show: false`, `autoHideMenuBar: true`, `backgroundColor: '#ffffff'`, webPreferences
`contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`,
`webSecurity: true`, `spellcheck: false`, `devTools: allowDevTools`
(`window-factory.ts:13-30`; allowDevTools default falls back to
`process.env.NODE_ENV !== 'production'`, `:11`).

Position/size rules: NO persistence anywhere (`git grep "setBounds|setPosition|setSize|bounds"`
in electron/: empty; no x/y in options). Every creation gets OS-default placement,
1100x720. Native ports that restore window frames would diverge.

Load target (`main-window.ts:74-82`): dev (`ELECTRON_RENDERER_URL` set) → that URL;
`ELECTRON_SMOKE_TEST` → `dist/electron/smoke.html`; else `app://app/`
(`renderer-protocol.ts:12`, `index.ts:37-40`).

Show flow: `ready-to-show` → `show()`; if `allowDevTools && app.isPackaged` → detached
devtools (`main-window.ts:53-61`).

### 7.2 Close (`main-window-close.ts:29-58`, wired `main-window.ts:63-68`)

Matrix, checked in this order:
- `isQuitting` → allow default close (set by `before-quit`, tray Quit, or quit choice;
  `index.ts:62-64,140-143,188-190,223-227`).
- tray not active (not `showTray && trayService !== null`, `index.ts:59`) → allow default
  close. So closing with tray off quits the window outright: on Linux/Windows
  `window-all-closed` then quits the app (`index.ts:217-221`); on macOS the app stays in
  the dock with zero windows.
- `closeBehavior === 'quit'` → allow default close.
- `closeBehavior === 'hide'` → `preventDefault()` + `window.hide()`.
- `closeBehavior === 'ask'` → `preventDefault()` + send `window:close-request` with
  payload `null` (`main-window-close.ts:55-57`; channel
  `channels.ts:92-95`).

Ask flow in renderer: `onCloseRequest` opens `ConfirmCloseDialog` (`index.vue:48-51`).
Dialog verbatim (ConfirmCloseDialog.vue): title `"Hide to tray or quit?"` (`:60`), body
`"OpenTranslate keeps a system-tray icon for quick access. Closing the window can either
keep the app running in the tray or quit entirely."` (`:66-69`), checkbox label
`"Remember this choice"` (`:71-73`), buttons `Hide to tray` (aria-label
`'Hide window to tray'`, `:80-86`) and `Quit` (color error; aria-label
`'Quit OpenTranslate'`, `:87-93`). Dismiss without a button (Esc/backdrop) emits
`choice: 'cancel'` (`:48-53`).

Response handling: renderer persists `closeBehavior` first when `remember &&
choice !== 'cancel'` via `settings.update` (`index.vue:54-75`), then sends
`window:close-response` `{ choice, remember }` (`channels.ts:100-103`). Main
(`index.ts:181-210`): `quit` → `isQuitting = true; app.quit()`; `cancel` → do nothing
(window stays visible; next close attempt re-asks); otherwise (hide) → `window.hide()`.
Persisting also re-applies `closeBehavior` live through the applier
(`ipc-setup.ts:156-159`), so the next close takes the remembered path without restart.
The main process never writes `closeBehavior` itself (comment
`main-window-close.ts:26-28`).

### 7.3 App-level lifecycle (`index.ts:212-283`)

- Single instance: `app.requestSingleInstanceLock()` at bootstrap; failure → `app.quit()`
  and stop (`:68-73`). `second-instance` → `focusOrRestore()` (`:74-76`).
- `window-all-closed`: non-darwin → `app.quit()` (`:217-221`).
- `before-quit`: `isQuitting = true`; tray destroyed (`:223-227`).
- `will-quit`: registrar stops the key hook (`:113-115`, `controller:59-61`).
- `activate` (macOS dock): zero windows → create new; else `focusOrRestore()`
  (`:229-235`). This is how macOS recovers after the window was really closed.
- Quit paths summary: tray `Quit`, dialog `Quit`, `closeBehavior: 'quit'` close,
  `window-all-closed` on non-darwin, second-instance-locked launch, or SIGTERM.

### 7.4 Start at login / start minimized

- Setting `launchAtStartup` (boolean, default `false`, `shared/schemas/settings.ts:70,85`)
  is persisted but NEVER applied: no `setLoginItemSettings` / login-item code anywhere in
  electron (grep). Spec §13.3 General lists "launch at startup"; the Electron app does not
  implement it.
- "Start minimized": no such setting exists in schema, types, or code (grep `minimiz` only
  hits `main-window.ts:90` `isMinimized()` in restore). Brief correction.

---

## 8. Electron-only concerns

| Concern | Code | Native port |
|---|---|---|
| CSP via `onHeadersReceived` | `csp.ts:3-38`; prod set: `default-src 'self' app:`, `script-src 'self' app: 'unsafe-inline'`, `style-src 'self' app: 'unsafe-inline'`, `connect-src 'self' app:`, `img-src 'self' app: data:`, `font-src 'self' app: data:`; dev set widens to dev URL + `ws://localhost:*`; skipped under `ELECTRON_SMOKE_TEST` (`index.ts:244-249`) | Only needed if a native app embeds web content; a SwiftUI/GTK UI has no web origin to police. The invariant to keep: the UI fetches no remote content. |
| DevTools blocking | `devtools-blocker.ts:3-22` blocks `F12`, `Ctrl+Shift+I`, `Alt+Meta+I` on `before-input-event` (non-mac/mac style) when disallowed, plus `devtools-opened` → `closeDevTools()` (`main-window.ts:42-51`); gate `devtools-policy.ts:3-5` (`!app.isPackaged` or env `OPENTRANSLATE_DEVTOOLS === '1'`) | No browser devtools in native UIs; keep the equivalent principle: diagnostics only behind build flag/env in release builds. |
| Custom `app://` protocol | `renderer-protocol.ts`: privileged scheme `standard/secure/supportFetchAPI/corsEnabled` (`:14-26`); host must equal `app` else 404 `'Not Found'` (`:51-55`); `'/'` → `index.html`, decoded path resolved against renderer dir, escape → 403 `'Forbidden'`, missing → 404 `'Not Found'` (`:28-43,56-69`) | Native apps load bundled assets from the bundle directly; port the path-escape screening only wherever user-influenced paths meet bundled resources. |
| Preload channel allowlist | `preload/index.ts:50-58`, registry `channels.ts:53-95` | The FFI boundary replaces IPC; keep the same shape: closed set of calls, unknown call = error. |
| Sandboxed webPreferences (`contextIsolation`, `sandbox`) | `window-factory.ts:21-28` | Electron-specific; the native equivalent is the core's FFI validation (ADR-010). |

---

## 9. Traps for a native port

1. Do not port the overlay because spec §10.2 describes it. The live Electron behavior is
   forward-to-main-window. Parity = matching that (section 3), or amend the spec first.
2. `quick-translate:text` is not in `channels.ts`; it bypasses the preload allowlist
   (raw `webContents.send`/`ipcRenderer.on`, `index.ts:94`, `preload:146-150`). Reproduce
   as a real core event, not a channel-registry entry, if mimicking exactly.
3. `quick-translate:open-full`/`quick-translate:close` are invoked by the dormant overlay
   but never registered (preload rejects). Dead code, not a contract.
4. Extra modifiers are unenforced: `Cmd+Shift+C+C` registered as `Cmd+C+C` fires for the
   bare chord too (observer checks only meta/ctrl per event, `key-observer.ts:65-71`).
   The recorder, however, always captures every held modifier, so the stored string can
   carry them.
5. Primary modifier = canonical-order first (`meta` > `ctrl` > `alt` > `shift`):
   `Ctrl+Cmd+K` and `Cmd+Ctrl+K` both primary `meta`. Alt/shift-primary chords save fine
   in settings (schema validates grammar only) and fail only at registration with the
   `Primary modifier "..." is not supported...` dialog.
6. Same-millisecond double tap is not a chord (`elapsed > 0`, `chord-detector.ts:34`).
7. No keyup handling anywhere: modifier may be released and re-pressed within 500ms and
   the chord still fires. Native ports commonly "do the right thing" on modifier release;
   that would NOT be parity.
8. Key-repeat/hold behavior is delegated to uiohook-napi (`HookKeyEvent` has no repeat
   flag, `key-observer.ts:11-17`). Define explicit repeat semantics in the port and mark
   it as a known Electron-side unknown.
9. The first Cmd+C is the user's real copy and must pass through unconsumed (spec
   §10.2.2); a native global hotkey that swallows keys breaks the OS copy.
10. The 100ms delay before reading the clipboard is required so the first copy lands
    (`controller:90-94`). Removing it reads a stale clipboard.
11. Empty/whitespace clipboard and clipboard read failure are silently ignored
    (`controller:66-81`); no toast, no focus change. Tray `Quick Translate` with no main
    window is also silent (`index.ts:119-127`).
12. Disable at startup means no Accessibility check and no permission dialog at all
    (`controller:133-140`).
13. Accessibility grant is only noticed on a settings re-apply, never automatically
    (section 4); the prompt says "then relaunch the app" but a toggle-off/on suffices.
14. Missing permission shows ONLY the info dialog once per attempt; there is no persistent
    "shortcut inactive" UI state (spec §10.2.3 unmet).
15. `closeBehavior: 'hide'` or `'ask'` with tray hidden still closes the window normally:
    the tray-active check precedes the behavior check (`main-window-close.ts:38-41`). On
    Linux that quits the app via `window-all-closed`; on macOS it leaves a dock-only app
    recoverable via `activate`.
16. The ask-flow close is main-side "held" only by having prevented the default; if the
    renderer is dead/unresponsive the close simply never completes (`index.ts:181-210`
    waits for `window:close-response`). Native ports need a defined timeout policy
    (Electron has none).
17. `Cancel` (Esc/backdrop) leaves the window open and main state untouched; the next
    close attempt sends a fresh `window:close-request` (comment `index.ts:195-200`).
18. `Remember this choice` persists through the renderer's `settings:update`, which also
    re-applies tray visibility + close behavior live (`ipc-setup.ts:149-159`).
19. Re-registration starts the new hook before stopping the old one
    (`registrar:96-116`); on the uiohook singleton this is native-module-dependent. The
    parity port should stop-then-start and must be checked against real Electron runs.
20. Tray `Quit` bypasses the ask dialog; there is no unsaved-data concept to guard
    (`index.ts:140-143`).
21. Tray menu items are never disabled; `Quick Translate` silently no-ops without a
    window (section 5).
22. Tray icons: macOS template images (`trayTemplate.png`, `trayTemplate@2x.png`,
    `setTemplateImage`), Linux plain png needing a StatusNotifier host; a GTK port should
    use `libadwaita`/`AppIndicator` and still skip gracefully without one.
23. No window size/position persistence in Electron; each launch is 1100x720 at OS-chosen
    position. State-restoring native apps diverge unless they also skip persistence.
24. `launchAtStartup` and `openMain` are stored but dead (sections 7.4, 2.3); don't port
    them as if they worked, and don't silently implement them under the guise of parity.
25. Menu labels/accelerators in the app menu come from Electron role defaults; a native
    port reproducing "equivalent" menus should diff against actual Electron output, not
    guess.
26. `app.name` differs unpackaged vs packaged; the macOS app-menu title changes with it.
27. The settings schema validates accelerators with platform hardcoded `'linux'`
    (`schemas/settings.ts:20`); keep the same platform-agnostic accept set or accept
    validation drift on saved values.
28. Clipboard read uses Electron's in-main clipboard (`clipboard.readText`); on Linux,
    Wayland clipboard read needs a portal/seat context - an OS dependency the Electron
    path never had to face (X11 assumed).

---

## 10. Proposed scenarios (accessibility-observable)

Tag = spec section; "code-only" where the spec has no matching section. Observable means
labels, values, enabled state, window visibility via XCUITest / AT-SPI.

1. §10.2.1-2: Given default shortcut and the app running on macOS, When the user presses
   Cmd+C once in another app, Then no OpenTranslate window appears, the clipboard holds
   the copied text, and the source app's copy behaved normally.
2. §10.2: Given Cmd held and `C` tapped twice within 500 ms with non-empty clipboard,
   Then the main window becomes focused and visible and its source pane shows the
   clipboard text.
3. §10.2: Given two `C` taps 600 ms apart with Cmd held, Then no window focus change
   occurs.
4. §10.2: Given first `C` tap with Cmd held, modifier released, Cmd pressed again with a
   second `C` within 500 ms of the first tap, Then the chord fires (modifier is per-event).
5. §10.2: Given `Cmd+C` tapped three times rapidly, Then exactly one main-window
   fill happens (third tap starts a fresh window, no second chord).
6. §10.2: Given shortcut registered as `⌘+C+C`, When the user presses Cmd+Shift+C+C,
   Then the chord still fires (shift ignored by the observer).
7. §13.3: Given the user records `Shift+Alt+C+C` in Settings > Shortcuts, Then saving
   succeeds (grammar valid), a warning dialog appears with message `'Quick translate
   shortcut could not be registered'` and detail containing
   `Primary modifier "alt" is not supported for the global quick-translate shortcut`, and
   the previous shortcut keeps working.
8. §13.3: Given default settings on macOS, Then the shortcut field reads `⌘+C+C` (on
   Linux `Ctrl+C+C`).
9. §13.3: Given recording mode active, When Escape is pressed, Then the field exits
   recording and keeps its previous value.
10. §13.3: Given a set shortcut, When Clear then an attempt to save empty, Then the toast
    `'Shortcut cannot be empty. Record a new combo or keep the current one.'` shows and
    the stored shortcut is unchanged.
11. code-only (`controller:152-166`): Given the enable switch toggled off, When the chord
    is pressed, Then nothing happens; toggled back on, then the chord works again.
12. code-only (`controller:169-180`): Given the shortcut changed to a valid but
    unresolvable key (`Unsupported key ...`), Then dialog `'Quick Translate shortcut not
    applied'` appears with `The previous shortcut "⌘+C+C" remains active.` and the old
    chord still triggers.
13. §10.2.3: Given empty or whitespace clipboard, When the chord fires, Then no window
    focus or content change occurs (silent).
14. §10.2.7: Given last target `en`, When a Spanish clipboard string is quick-translated,
    Then the main window output pane shows the English translation and the target control
    still reads English.
15. §10.3: Given a successful quick-translate run, Then a new history row exists with
    source, translation, provider, timestamp.
16. §10.2 + §10.5: Given target `en`, clipboard is English text and source mode auto,
    Then after one detected-source-equals-target event the target switches to a target
    history entry and re-translates (observable as a new output + changed target value).
17. §10.2 prerequisites: Given macOS without Accessibility permission and shortcut enabled
    at launch, Then an alert with title `'Accessibility permission required'` and buttons
    `Open System Settings` / `Later` appears, and the chord does nothing until permission
    + a settings re-apply.
18. §10.2 prerequisites: Given that alert, When `Open System Settings` is clicked, Then
    the System Settings Accessibility pane opens (deep link) and the app can appear in
    its list.
19. code-only (`controller.test.ts:171`): Given permission granted after launch, When the
    enable switch is toggled off then on, Then the chord works without relaunch.
20. §10.2.3: Given permission missing, Then no window, tray item, or settings control
    shows an inactive-shortcut state (asserts the current gap; spec demands honest UI).
21. §9.2 (code `tray.ts`): Given the tray icon, When `Quick Translate` is chosen, Then the
    main window is focused and its source pane shows the clipboard text.
22. code-only (`tray.ts:51-56`): Given a hidden main window, When clicking the tray icon,
    Then the window is visible and focused.
23. code-only (`tray.ts:66-71`): Given the tray menu, When choosing `Quit`, Then the app
    terminates with no close dialog.
24. §9.1: Given `closeBehavior` `ask` and tray visible, When closing the main window,
    Then the window remains visible and a dialog titled `Hide to tray or quit?` with
    `Hide to tray`, `Quit`, `Remember this choice` appears; the app is still alive.
25. §9.1: Given that dialog, When `Hide to tray`, Then the window is hidden and a tray
    click restores it.
26. §9.1: Given that dialog with `Remember this choice` checked and `Quit`, Then the app
    quits and a later close attempt quits directly without a dialog.
27. §9.1: Given that dialog, When dismissed via Escape/backdrop, Then the window stays
    visible and closing again re-asks.
28. code-only (`index.ts:68-79`): Given one running instance, When launching again, Then
    no second main window appears and the existing window is focused.
29. §6.1/§6.3: Given Linux, behavior `quit`, When the window closes, Then the process
    exits; Given macOS and the window really closed, When the dock icon is clicked, Then
    a fresh 1100x720 window opens.
30. §10.2.4 (documents the current NEGATIVE): Given the chord triggers, Then no separate
    always-on-top overlay window exists in the window list (asserts overlay absence).

---

## 11. Glossary

| Term | Meaning |
|---|---|
| accelerator | stored shortcut string like `'CommandOrControl+C+C'` (`quick-translate.ts:110`) |
| chord | double press of one key while a modifier is held; `chord: 'double'` (`quick-translate.ts:155-162`) |
| tap | one matching keydown event fed to the detector (`chord-detector.ts:30`) |
| chord window | 500 ms inclusive upper bound, same-millisecond rejected (`chord-detector.ts:20,34`) |
| primary modifier | first of the canonically ordered modifiers; only `meta`/`ctrl` registrable (`quick-translate.ts:27,164-169`; `registrar:80-85`) |
| passive observer | global key hook that never consumes the keystroke (`key-observer.ts:1-9`) |
| forward | main reads clipboard and pushes text to the main window via `quick-translate:text` (`controller:76-88`, `index.ts:86-95`) |
| close behavior | `'ask'` \| `'hide'` \| `'quit'` (`shared/types/settings.ts`, matrix in `main-window-close.ts`) |
| tray active | `showTray === true` and a tray instance exists (`index.ts:59`) |
| isQuitting | main-process flag: quit already chosen, close events pass through (`index.ts:50`) |
| focusOrRestore | restore-if-minimized, show-if-hidden, then focus (`main-window.ts:85-98`) |
| deep link | `x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility` (`accessibility.ts:6-7`) |
| template image | macOS menu-bar icon auto-tinted for light/dark (`tray.ts:38-47`) |
| dormant overlay | unwired quick-translate popup: factory + page + preload stubs only (section 3.1) |

---

## 12. Brief corrections

Code vs this brief / spec, found while reading:

1. "overlay show and position, focus" - the overlay window is never created or shown; the
   trigger focuses and fills the main window (section 3). Overlay positioning exists only
   as `center: true` in dead options (`overlay-window.ts:26`).
2. "the copy, open-in-full-app and retry actions" and "Esc" - none of these exist in the
   live path. Copy/Open Full/Close/Esc exist only in the unreachable `overlay.vue`
   (buttons + Escape handler); a retry action exists nowhere in code, though spec §10.2.5
   lists it.
3. "what the overlay shows while loading and on error" - the page has a spinner (until the
   instant `onMounted` clears it) and an error text branch nothing writes to (3.1); no
   reachable state to observe.
4. "target language memory" - implemented through the main window's persisted target
   selection + `targetHistory` (incl. auto-switch when detected source equals target), not
   an overlay-local memory (section 3 steps 6-7).
5. "start at login" - setting exists (`launchAtStartup`) but is never applied by the main
   process (section 7.4).
6. "start minimized" - no such setting or behavior exists in code.
7. "Tray ... when it is enabled" - menu items are never conditionally enabled; only the
   tray's existence is conditional (`showTray`) (section 5).
8. "App menu: every item verbatim with accelerators" - the menu is 100% Electron role
   items; visible titles and accelerators are Electron built-ins, not present in repo
   code; recorded as a dependency (section 6).
9. Spec §10.2.3's "UI must reflect this state honestly" for missing Accessibility is not
   met by the Electron app: one-shot dialog only, no persistent status (section 4).
10. Spec §10.2.4 "overlay appears above the active application" is not implemented (no
    overlay).
11. `openMain` shortcut default `'CommandOrControl+Shift+T'` and the spec §13.3 line
    "open main window shortcut" have no registering code; the value is stored and unused.
12. Spec §13.3 General lists "analytics disabled by default"; no analytics field exists in
    `AppSettings` at all (out of scope per AGENTS.md; noted only because the brief's
    settings range cites it).

Outside dependencies named, not dug into: `uiohook-napi` key-name map and start/stop +
key-repeat semantics (node_modules); Electron menu role labels/accelerators (Electron
version behavior); macOS keychain/TCC prompt flow behind
`isTrustedAccessibilityClient(true)`; Linux StatusNotifier host; Wayland clipboard/hook
behavior; Electron `clipboard`, `dialog`, `shell.openExternal` internals.
