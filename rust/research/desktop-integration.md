# RN-03: Desktop integration research - quick-translate, clipboard, overlay, tray

Task: how the native apps reproduce the quick-translate shortcut, clipboard read,
overlay and tray on macOS and Linux. Map rows: `rust/MAP.md:19` (RN-03),
related `rust/MAP.md:46` (RN-19), `rust/MAP.md:56` (RN-24), `rust/MAP.md:65` (RN-28),
`rust/MAP.md:81` ("Linux global shortcut on Wayland: after
`research/desktop-integration.md`.").

## Method and evidence limits (read first)

- Every in-repo claim below cites `path:line`. Constants are quoted verbatim.
- External claims: **not found in this run**. No primary source outside this
  repository could be opened. Two reasons, both reported:
  1. WebSearch and WebFetch tools do not exist in this harness session.
  2. The one allowed lookup command failed. Verbatim output:
     `✖ Monthly quota reached. You'll receive 20 bonus API requests tomorrow.`
     from `npx ctx7@latest library <name> <query>`.
- Per the run brief, no other network route was attempted.
- Consequence: OS-API specifics (CGEventTap, NSEvent monitors,
  AXIsProcessTrustedWithOptions, pasteboard `changeCount`, XRecord/XInput2,
  the GlobalShortcuts portal, ext-data-control, NSPanel levels, layer-shell,
  MenuBarExtra, StatusNotifierItem) are named as **dependencies to verify**
  against primary sources, never asserted as fact here. Each section says what
  to verify and why it matters before implementation.
- ADR context that is repo-sourced: core owns services and security boundary
  (`rust/DECISIONS.md:8` ADR-001, `rust/DECISIONS.md:55` ADR-010: "the clipboard
  is read only after an explicit quick-translate").

## 0. What the app actually does today (code evidence)

All of this is live behavior at HEAD `c37fa58`.

1. Default shortcut: `DEFAULT_QUICK_TRANSLATE_ACCELERATOR: string = 'CommandOrControl+C+C'`
   (`shared/shortcuts/quick-translate.ts:51`); enabled by default:
   `quickTranslateEnabled: true` (`shared/schemas/settings.ts:96`), applied at
   startup (`electron/main/index.ts:263-278`).
2. Parsing: `CommandOrControl` resolves to `meta` on darwin, `ctrl` elsewhere
   (`shared/shortcuts/quick-translate.ts:57-59`). A two-key tail must repeat the
   same key: error `Chord shortcut must repeat the same key twice (e.g. C+C)`
   (`shared/shortcuts/quick-translate.ts:159`); at most two trailing presses:
   `Shortcut supports at most two trailing key presses`
   (`shared/shortcuts/quick-translate.ts:151`).
3. Observation is passive, via uiohook-napi. Header comment: "Unlike Electron's
   `globalShortcut`, this observes keypresses without consuming them - the
   focused app still receives the key event normally. This lets us detect a
   Cmd+C+C chord without blocking the system copy or needing to simulate a
   replacement keystroke (which previously caused an infinite feedback loop)."
   (`electron/services/shortcuts/key-observer.ts:3-8`). The listener fires
   `onKey` only when the configured keycode arrives with the configured modifier
   held (`electron/services/shortcuts/key-observer.ts:60-74`).
4. Chord timing: window constant `DEFAULT_WINDOW_MS = 500`
   (`electron/services/shortcuts/chord-detector.ts:20`); controller passes
   `CHORD_WINDOW_MS: number = 500` (`electron/main/quick-translate-controller.ts:41`).
   Trigger condition: `elapsed <= windowMs && elapsed > 0`
   (`electron/services/shortcuts/chord-detector.ts:34`) - second identical press
   within `500` ms of the first fires the chord; the first press always passes
   through.
5. Clipboard read after gesture: `CLIPBOARD_READ_DELAY_MS: number = 100`
   (`electron/main/quick-translate-controller.ts:40`). On chord, a
   `setTimeout(..., CLIPBOARD_READ_DELAY_MS)` then reads
   (`electron/main/quick-translate-controller.ts:90-94`). Reader is Electron
   `clipboard.readText()` (`electron/main/index.ts:85`). Text is `.trim()`ed;
   empty text returns without action
   (`electron/main/quick-translate-controller.ts:66-81`).
6. Where the text goes: the main window. `sendTextToMainWindow` does
   `mainWindowHost.focusOrRestore()`, `window.show()`,
   `window.webContents.send('quick-translate:text', text)`
   (`electron/main/index.ts:86-95`). The renderer sets `translationStore.sourceText`
   and calls `scheduleTranslate()` (`app/pages/index.vue:42-44`).
7. Modifier gate: only `meta` or `ctrl` accepted as primary modifier; failure
   reason `Primary modifier "..." is not supported for the global
   quick-translate shortcut`
   (`electron/services/shortcuts/quick-translate-registrar.ts:80-85`). Key
   support comes from the uiohook `UiohookKey` map
   (`electron/main/quick-translate-controller.ts:194-199`); unsupported key
   reason: `Unsupported key "..." for global shortcut`
   (`electron/services/shortcuts/quick-translate-registrar.ts:76`).
8. macOS permission: `systemPreferences.isTrustedAccessibilityClient(false)`
   checked before registering; on denial a dialog with buttons
   `Open System Settings` and `Later` (`electron/main/accessibility.ts:14-32`).
   Deep link constant:
   `'x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility'`
   (`electron/main/accessibility.ts:6-7`), opened with `shell.openExternal` plus
   a second `isTrustedAccessibilityClient(true)` call
   (`electron/main/accessibility.ts:33-38`). Prompt text says "then relaunch the
   app" (`electron/main/quick-translate-messages.ts:40-43`). There is no
   poll/re-detect path: only these two call sites exist.
9. Failure copy when the observer cannot start: title
   `Quick Translate unavailable`, message
   `Quick translate shortcut could not be registered`, darwin detail
   "Could not start the global key observer. Check that OpenTranslate Desktop
   has Accessibility permission in System Settings -> Privacy & Security ->
   Accessibility." (`electron/main/quick-translate-messages.ts:22-31`), shown via
   `dialog.showMessageBox` (`electron/main/index.ts:96-108`).
10. Re-registration failure keeps the old shortcut: detail
    `The previous shortcut "${formatPrevious()}" remains active.`
    (`electron/main/quick-translate-controller.ts:176`).
11. Observer stop swallows native throws: comment "libuiohook occasionally
    throws on stop during app shutdown; safe to ignore because the process is
    exiting anyway." (`electron/services/shortcuts/key-observer.ts:95-98`).
12. Tray: tooltip `OpenTranslate Desktop`; menu labels `Open OpenTranslate`,
    `Quick Translate`, `Quit` (`electron/main/tray.ts:21-24`). Icons:
    `trayTemplate@2x.png` + `image.setTemplateImage(true)` on darwin,
    `tray.ico` on win32, `tray.png` elsewhere
    (`electron/main/tray.ts:26-47`). Single click and double-click both call
    `onOpen` (`electron/main/tray.ts:100-106`). In-repo Linux note: "tray support
    requires a working StatusNotifier host (KDE Plasma, recent GNOME with
    extension, XFCE, ...). Vanilla GNOME ships without legacy AppIndicator
    support; users on those desktops will not see the icon."
    (`electron/main/tray.ts:82-85`). Tray `Quick Translate` focuses/restores the
    main window and forwards clipboard text without any chord
    (`electron/main/index.ts:119-127`).
13. Overlay: a pure options factory exists - `width: 480`, `height: 320`,
    `frame: false`, `alwaysOnTop: true`, `skipTaskbar: true`,
    `resizable: false`, `movable: true`, `center: true`,
    `backgroundColor: '#ffffff'` (`electron/main/overlay-window.ts:18-27`).
    It is referenced only by `tests/unit/electron/overlay-window.test.ts:4,7` -
    nothing in `electron/main` creates the window.
14. Overlay IPC is dangling: preload exposes `quick-translate:open-full` and
    `quick-translate:close` (`electron/preload/index.ts:143-145`); neither
    string appears anywhere in `electron/main` or `electron/ipc/channels.ts`.
    `quick-translate:text` is sent directly, also not in the channels registry
    (`electron/main/index.ts:94`).
15. `createQuickTranslateService` (translate + result shape,
    `electron/services/quick-translate/service.ts:23-53`) is constructed only in
    `tests/unit/electron/quick-translate.test.ts:50`; not wired into main.
16. Last target language: persisted per provider selection
    (`shared/schemas/settings.ts:48` `targetLanguage`,
    `shared/schemas/settings.ts:72` `defaultTargetLanguage`, store save/load at
    `app/stores/providers.ts:35,52,64`).

Spec text the native apps must reproduce (docs/opentranslate-desktop-spec.md):
shortcuts `Command + C + C` / `Ctrl + C + C` (lines 240-242); "Single copy does
nothing beyond normal OS copy behavior." (line 246); "detected by passive global
key observation and must not intercept, consume, or block the underlying copy
keystroke" (line 247); "reads clipboard only after the shortcut gesture" (line
248); "The overlay appears above the active application." (line 249); closes on
`Esc` (line 257); remembers last target language (line 258); macOS
Accessibility requirement, prompt + direct link, honest inactive state
(lines 263-265); "Windows and Linux do not require an equivalent user-granted
permission for the quick translate shortcut." (line 266, treated as a claim
about the X11/libuiohook path - see section b).

## a. macOS passive key observation

Findings (in-repo):
1. Today's mechanism is libuiohook via uiohook-napi, observe-only, never
   consuming keys (`key-observer.ts:3-8,60-83`); the rewrite must keep this
   property verbatim (`spec:247`, ADR-010 clipboard rule `DECISIONS.md:55`).
2. The first `C` press must pass through untouched; only the second identical
   press within `500` ms (`chord-detector.ts:20,34`) starts the flow. A
   consuming shortcut would break copy; the old consuming approach caused a
   feedback loop (`key-observer.ts:6-8`).
3. Permission gate is Accessibility, checked with
   `isTrustedAccessibilityClient(false)` before any observer start
   (`accessibility.ts:14`, called from `quick-translate-controller.ts:109`).
   Registration failure surfaces a real dialog, never silence
   (`quick-translate-controller.ts:117-128`) - this honest-state behavior is
   what the native apps must match (`spec:265`).
4. The deep link and its copy ship today
   (`accessibility.ts:6-7,36`; `quick-translate-messages.ts:36-46`).

Findings (external): not found in this run (see Method). Dependencies to verify
against Apple documentation before implementing:
- `CGEventTapCreate` listen-only option semantics: does a listen-only tap
  guarantee the event still reaches the focused app, and what permission (the
  brief asks Accessibility vs Input Monitoring on macOS 14, 15 and 26) gates
  creation vs delivery.
- `NSEvent.addGlobalMonitorForEvents(matching:handler:)` as the AppKit-level
  alternative, its permission class, and whether it sees the same keydown set.
- `AXIsProcessTrustedWithOptions` prompt behavior and whether a mid-session TCC
  grant re-enables a tap created earlier (today's copy tells users to "relaunch
  the app", `quick-translate-messages.ts:43`, so a poll-and-reattach path would
  be an improvement, not a regression).
- Whether the `x-apple.systempreferences:...Privacy_Accessibility` URL still
  opens the right pane on macOS 14/15/26 (it is what ships today).

Recommendation:
- The Swift/AppKit layer owns the OS input tap (CGEventTap or global monitor,
  whichever verification picks). The Rust core owns everything between "key
  pressed" and "text ready": chord window, parse, gate, clipboard-agnostic
  orchestration. This mirrors the current dependency-injection shape exactly -
  the controller already injects `createObserver` and `readClipboardText`
  (`quick-translate-controller.ts:19-31,50-64`) - so port RN-19 unchanged and
  keep the 500 ms chord logic pure Rust for the parity harness (ADR-003).
- Add a low-frequency poll of the trust check (`AXIsProcessTrustedWithOptions`
  without prompt, pending docs verification) that re-creates the tap when the
  grant lands, replacing today's relaunch instruction. Keep the link button.

Traps:
- Listen-only vs default-tap confusion: a default (consuming) tap that swallows
  the first Cmd+C replicates the old "infinite feedback loop" bug
  (`key-observer.ts:6-8`). Acceptance must assert the focused app still copies.
- A tap created without permission may deliver nothing silently rather than
  error; the UI state must come from the check, not from event flow
  (matches `accessibility.ts` pattern: gate first, then register).
- TCC databases, prompt style and pane URLs shift across macOS major versions;
  pin the verification to 14, 15, 26 as separate checks (dependency named, not
  resolved here).
- Chord is modifier-state-sensitive: uiohook's keydown event carries live
  modifier flags (`key-observer.ts:11-17`); the native replacement must read
  flags per-event, not from a tracked modifier set, or fast Cmd-release between
  presses flips detection.
- Event taps can be disabled by the system (tap-timeout behavior is an Apple
  docs dependency to verify); a re-arm path is needed or the shortcut dies
  silently after sleep/wake.

## b. Linux key observation

Findings (in-repo):
1. The same passive uiohook observer runs on Linux today; the app assumes no
   permission is needed there (`spec:266`). In-repo this is only true for
   whatever libuiohook does on X11; the repo has no Wayland path.
2. Honest-capability rule applies: unsupported state must be visible
   (`spec:265`); the tray already documents an honest-degradation precedent in
   code (`tray.ts:82-85`).
3. `MAP.md:81` explicitly defers "Linux global shortcut on Wayland" to this
   file; this file cannot close it with primary sources - it converts it to the
   verification plan below.

Findings (external): not found in this run. Dependencies to verify (one source
each, before coding):
- X11: XRecord extension and XInput2 raw-event selection as non-consuming
  observers; X keyboard grabs as the consuming alternative to reject. Which of
  XRecord/XI2 raw gives modifier flags per event (needed by
  `key-observer.ts:60-74`-equivalent logic).
- Wayland: what a normal (non-privileged) client can observe of input sent to
  other clients (expected answer to verify: nothing).
- xdg-desktop-portal `GlobalShortcuts` interface: which GNOME Shell and KDE
  Plasma versions implement it in their portal backends, the binding string
  format, and delivery semantics. Also verify whether it can express "C pressed
  twice while Ctrl is held" - the interface models one keybinding triggering one
  signal, so the double-tap window is app-side and the binding itself would be a
  single `Ctrl+C` press; that is a *different* gesture than today's, because a
  `Ctrl+C` binding would also fire on a normal copy.
- evdev (`/dev/input`) reading: the group membership / udev rules it needs, and
  whether that counts as a "user-granted permission" (it contradicts `spec:266`
  if so).

Capability matrix (honest, current evidence only; `verify` = no primary source
opened this run):

| Session            | Passive observe other apps' keys | Express `Ctrl+C+C` double-tap | Permission needed        | Evidence |
|--------------------|----------------------------------|-------------------------------|--------------------------|----------|
| X11                | yes (today, via libuiohook)      | yes (app-side window)         | none per `spec:266`      | code `key-observer.ts:43`, `spec:247,266` |
| X11 native (no X)  | XRecord / XI2 raw - verify       | verify                        | verify                   | not found |
| GNOME Wayland      | verify (expect: portal or none)  | verify (portal shape)         | portal: none; evdev: yes | not found |
| KDE Wayland        | verify (portal backend?)         | verify                        | verify                   | not found |
| evdev fallback     | verify (raw device access)       | app-side, same chord          | input group / udev       | not found |

Recommendation:
- Ship X11 observation natively (XRecord or XI2 raw, whichever docs verify as
  non-consuming with per-event modifiers). Never use a keyboard grab: a grab
  consumes, violating `spec:247`.
- On Wayland, implement only what the portal verification supports. If the
  GlobalShortcuts portal exists on the target GNOME/KDE versions but cannot
  distinguish the gesture, do not bind plain `Ctrl+C` (it fires on every copy -
  wrong trigger). In that case quick translate's chord is **unsupported on that
  session**: settings shows the shortcut disabled with a visible reason naming
  the session type, exactly the honest-disabled pattern already in copy
  (`quick-translate-messages.ts:22-31`).
- Keep evdev as a documented, opt-in power-user fallback only if its
  permission model verifies acceptably; do not auto-install udev rules.
- Put a `ChordCapability` enum (`native-passive`, `portal-single`, `none`) in
  the core's capability model so the renderer-side equivalent in both native UIs
  reads one source, matching the project capability-gate rule.

Traps:
- libuiohook on Wayland: today's app silently has no chord there; reproducing
  that silence violates the product's honesty rule even though Electron does it
  today. Name the state explicitly.
- The chord is not one keybinding. Any single-binding mechanism (portal or
  otherwise) changes semantics to "every copy opens quick translate" - that is a
  product violation of `spec:246` ("Single copy does nothing"), not a port
  detail.
- Portal shortcuts fire on the session's compositor policy (press vs release) -
  verify before writing chord code, or the `elapsed > 0` double-tap math
  (`chord-detector.ts:34`) misfires.
- `spec:266` ("Linux ... do not require ... permission") will likely need an
  amendment once portal/evdev realities verify; flag to owner rather than
  silently carrying the claim.

## c. Clipboard read after the gesture

Findings (in-repo):
1. Read happens strictly after the gesture (`spec:248`, ADR-010
   `DECISIONS.md:55`), delayed a fixed `CLIPBOARD_READ_DELAY_MS: number = 100`
   (`quick-translate-controller.ts:40,90-94`) to let the copy land. The comment
   history is only the constant; the timing rationale is in the brief's concern:
   the copy may complete after the second press.
2. Reader injected as `(): Promise<string> => clipboard.readText()`
   (`electron/main/index.ts:85`); failures log and yield empty string
   (`quick-translate-controller.ts:66-74`); empty/whitespace text is a silent
   no-op (`quick-translate-controller.ts:79-81`). That silent no-op is a parity
   detail: the parity harness must record it (an empty clipboard after chord
   produces no window message).
3. Trim semantics: `(await readClipboardText()).trim()`
   (`quick-translate-controller.ts:68`) - exact input to the orchestrator is the
   trimmed text (`electron/services/quick-translate/service.ts:30`).

Findings (external): not found in this run. Dependencies to verify:
- macOS: `NSPasteboard.changeCount` semantics - does it bump once per copy or
  per item write; the right way to wait for a bump rather than sleep.
- Wayland: `GdkClipboard` read behavior for an unfocused client (GTK docs /
  wayland-protocols); `wlr-data-control` vs `ext-data-control` status and
  adoption; `wl-clipboard`'s mechanism and what it needs from the compositor.
- X11: CLIPBOARD selection ownership - reading another client's selection
  requires that owner still be alive; the chord fires ~independently of that.
- Rust crates: `arboard` current platform support matrix (notably Wayland),
  and any maintained data-control alternative worth verifying (name search
  only; no crate docs could be opened here).

Recommendation:
- Keep the clipboard reader on the UI side behind the same injected-function
  seam the Electron controller uses today (`quick-translate-controller.ts:21`);
  the Rust core stays OS-agnostic. macOS: Swift reads `NSPasteboard`. Linux: the
  gtk4-rs app (or a small Rust helper) reads via whatever X11/Wayland split the
  docs verify.
- Replace the fixed `100` ms sleep on macOS with a `changeCount` poll: capture
  `changeCount` at chord time, wait for it to change (cap, say, the same 100 ms
  grace plus a retry window), fall back to reading current contents if it never
  changes (covers "user hit the chord without a fresh copy"). Verify
  `changeCount` behavior first.
- Parity note: keep the `100` ms figure in the port as the *fallback* timing so
  the contract harness can reproduce Electron's clock behavior; record it in the
  scenario layer (ADR-003).
- On Wayland, if unfocused `GdkClipboard` reads verify as blocked, route the
  read through the data-control portal/binary path (`wl-clipboard`-equivalent
  check against `ext-data-control` adoption in target compositors) and treat
  "no clipboard read while unfocused" as another capability-gated state rather
  than a hang or a focus-steal.

Traps:
- Reading clipboard *before* focus changes matter: today's main-window path
  (`index.ts:86-95`) focuses the window after the read (`CLIPBOARD_READ_DELAY_MS`
  timeout runs before `sendTextToMainWindow`), so no focus race exists on
  X11; a native overlay that takes focus *first* would poison a Wayland read.
  Order matters: read, then present.
- Fixed 100 ms is a guess that already leaks: slow copies (large text) will
  race. `changeCount` polling removes the guess on macOS; on Linux there may be
  no bump-notification equivalent - verify per backend.
- Some apps write the clipboard in two stages (text then HTML flavors); a
  changeCount hit on the first write may still return stale text. One more
  bounded re-read, not an infinite loop.
- Empty clipboard today = no UI at all; do not "improve" this into a toast
  during the parity run or the scenario list diverges (ADR-003 comparison is
  exact).

## d. Overlay above the active app

Findings (in-repo):
1. The runtime today has **no overlay**. `createOverlayWindowOptions`
   (`electron/main/overlay-window.ts:14-38`) is consumed only by
   `tests/unit/electron/overlay-window.test.ts:4,7`; the live chord path and the
   tray path bring the main window forward and fill the editor
   (`electron/main/index.ts:86-95,119-127`, `app/pages/index.vue:42-44`).
   Spec 10.2 items 4-6 ("appears above the active application", overlay fields,
   `Esc` close) are spec intent, not shipped behavior; there is no Esc handler
   because there is no overlay to close.
2. Shipped intent of the overlay shape: `480x320`, frameless,
   `alwaysOnTop: true`, `skipTaskbar: true`, `center: true`
   (`overlay-window.ts:18-27`).
3. The overlay's own IPC (`quick-translate:open-full`, `quick-translate:close`,
   `electron/preload/index.ts:143-145`) has no main-side handlers - the
   Rust FFI surface should not copy these dead channels.
4. Service seam exists: `QuickTranslateService.translate(clipboardText,
   targetLanguage)` returns the six-field result shape
   (`electron/services/quick-translate/service.ts:4-10,26-52`) and is unit
   tested but unwired - good port target for RN-19.

Findings (external): not found in this run. Dependencies to verify:
- macOS: `NSPanel` nonactivating style mask; window level options that keep a
  panel above the active app without stealing key focus; `collectionBehavior`
  flags for all-Spaces and full-screen overlays (Apple docs).
- Linux: GTK4's position-on-Wayland story (expected: clients cannot position);
  `gtk4-layer-shell` crate and the layer-shell protocol's scope - which
  compositors implement it (expected: KDE, wlroots-based; GNOME: no, to verify);
  X11 positioning behavior in GTK4 (expected: works, to verify).

Recommendation:
- macOS: implement the overlay as a nonactivating `NSPanel` so the focused app
  keeps its selection and caret (spec:249 says "above the active application" -
  an activating window would stop being "above" after focus loss). Level,
  collection behavior chosen after Apple-docs verification. Esc closes it; the
  panel must accept key input without activating (verify nonactivating + key
  window combination in docs).
- Linux: per session type. X11: GTK4 window, positioned centered like today's
  `center: true` intent. Wayland: if layer-shell verifies on the session, use
  `gtk4-layer-shell` as a top-layer overlay; the compositor decides placement
  (center via margins if the protocol allows - verify). If layer-shell is not
  available (e.g. GNOME, pending verification), fall back to today's real
  behavior - restore the main window and fill the editor - and label quick
  translate as "reduced: opens the app window on this desktop" in settings.
  Never promise "overlay above your app" where it cannot hold.
- Port the overlay as its own milestone (RN-24 / RN-28), after RN-19 ports the
  chord-to-main-window path exactly. That keeps the parity matrix green on
  behavior that ships, and the overlay is then a visible addition rather than a
  silent spec upgrade inside a port.

Traps:
- Building the overlay "because the spec says so" while Electron never shows it
  breaks the parity bar (ADR-003) unless the Electron oracle is run first.
  Sequence: port exact today-behavior, add overlay later, amend spec notes.
- A nonactivating panel that cannot receive the Esc key is useless; the combo
  (nonactivating + key) must verify on Apple docs and in a spike before UI
  exists.
- Wayland positioning: any "centered floating card" assumption from X11/Electron
  is a client-side fiction on plain xdg-toplevel; do not implement a
  move-the-window hack, it will silently no-op.
- `skipTaskbar: true` has no Wayland equivalent a client controls; taskbar
  behavior is compositor policy (dependency: verify per compositor, or accept
  divergence honestly).
- Full-screen Space (macOS video/game modes): overlays need explicit
  full-screen auxiliary behavior or they vanish; verify flag names in docs.

## e. Menu bar / tray and overlay interaction

Findings (in-repo):
1. Tray contract to reproduce: tooltip `OpenTranslate Desktop`; menu
   `Open OpenTranslate` / `Quick Translate` / separator / `Quit`
   (`tray.ts:21-24`); click and double-click both open the main window
   (`tray.ts:100-106`); `Quick Translate` item triggers the same
   focus-main-window + forward-clipboard flow as the chord
   (`index.ts:119-127`); visibility is settable (`setVisible`, `tray.ts:117`),
   icons per platform incl. macOS template mode (`tray.ts:26-47`).
2. In-repo honest degradation for Linux trays already documented
   (`tray.ts:82-85`).

Findings (external): not found in this run. Dependencies to verify:
- Apple docs: `MenuBarExtra` (SwiftUI) styles vs `NSStatusItem` control;
  whether `MenuBarExtra` supports a click-to-action (not only menu) and
  template images; any macOS 26 menu-bar behavior changes for third-party
  extras.
- freedesktop StatusNotifierItem spec: item registration, activate vs context
  menu semantics (the tray's click-vs-double-click behavior depends on this);
  which Rust SNI client libraries exist and their maintenance status; GNOME
  extension reality vs `tray.ts:82-85`.

Recommendation:
- macOS: choose after docs verification, default lean: `NSStatusItem` via
  AppKit inside the Swift app, because the shipped contract needs click and
  double-click actions (`tray.ts:100-106`) plus a context menu, and
  `MenuBarExtra`'s menu style may not give click actions. Keep
  `trayTemplate@2x.png` semantics (template image) so light/dark menu bars
  re-tint as today (`tray.ts:42-44`).
- Linux: implement StatusNotifierItem (verify a maintained Rust crate or
  libayatana bindings). Where no SNI host exists, degrade exactly as today's
  comment describes: no icon, app still works (`tray.ts:82-85`); do not spawn a
  second window as a tray substitute.
- Overlay interaction: keep tray/menu `Quick Translate` and the chord on one
  core entry point (today both call `forwardClipboardText`,
  `index.ts:125` / `quick-translate-controller.ts:76-88`), so menu-bar, chord
  and (later) overlay are three transports of one core flow. On Wayland,
  SNI-activated actions may run unfocused; read the clipboard before presenting
  (section c order trap).

Traps:
- macOS click semantics: Electron gives `click` + `double-click` as separate
  events; NSStatusItem button actions and SNI `Activate` differ - a naive port
  may double-open (both handlers firing) as it could here already. Pin the
  behavior in scenario tests.
- GNOME without SNI extension shows nothing; settings should then say the tray
  is unavailable on this desktop instead of pretending the menu exists.
- `MenuBarExtra` chosen for "SwiftUI native" purity risks losing the shipped
  click-to-open behavior; parity beats idiom here.

## Capability matrix (target design, honest version)

Legend: `yes-code` = shipped today, evidenced in repo; `verify` = plausible but
no primary source opened this run; `gate` = must ship as visible
disabled-with-reason state; `n/a` = not applicable.

| Capability | macOS 14/15/26 | Linux X11 | GNOME Wayland | KDE Wayland |
|---|---|---|---|---|
| Passive chord observe, copy untouched | yes-code today (libuiohook); native: verify tap API + permission class | yes-code today; native: verify XI2/XRecord | verify (portal?) | verify (portal?) |
| Double-tap gesture expressible | yes (app-side 500 ms window) | yes (app-side) | gate until verified | gate until verified |
| Permission UX + settings deep link | yes-code (`accessibility.ts`), native port with verified URL | none needed | verify portal prompt | verify portal prompt |
| Clipboard read while unfocused, after chord | yes-code (100 ms delay) | yes-code | verify (focus requirement) | verify |
| Overlay above active app, centered | verify (NSPanel + level) | yes-intent (Electron opts; factory unused) - native verify GTK4 X11 move | layer-shell verify; fallback = main-window (today) | layer-shell verify; likely better than GNOME |
| Tray/menu-bar item | yes-code (`tray.ts`) | verify SNI host | gate (`tray.ts:82-85` in-repo note) | verify SNI host |
| Esc closes overlay | n/a today (no live overlay) | n/a today | n/a today | n/a today |

## Per-platform recommendation (short)

- macOS: Swift owns CGEventTap-or-monitor (chosen after docs) + NSPasteboard
  changeCount read + NSPanel overlay + NSStatusItem; Rust core owns parse, chord
  window, quick-translate service, capability enum, settings. Deepest parity
  risk: permission class and nonactivating-panel details - spike both before
  UI work.
- Linux X11: native passive observer (XRecord/XI2 raw after docs), same core
  chord code, GTK4 positioned window for the overlay, SNI tray after host
  checks. Everything today's app does is reproducible here.
- Linux Wayland: portal-gated. Verify GlobalShortcuts backend coverage on
  target GNOME/KDE versions first; until verified, ship the chord as
  unsupported-with-visible-reason (never the wrong single-`Ctrl+C` trigger),
  attempt clipboard via data-control path, use layer-shell overlay only where
  verified, fall back to the shipped main-window path (today's real behavior)
  everywhere else.

## Open questions for the owner

1. macOS: should the Rust core sit behind an input-observer FFI trait with
   Swift implementing it, or should Swift own the whole key path and call the
   core only after the chord fires? Recommended: Swift owns the OS tap; core
   receives "chord pressed" events; keeps core testable and matches the
   injected-factory shape today (`quick-translate-controller.ts:50-64`).
2. Wayland: when the double-tap cannot be delivered, offer a single-press
   alternative shortcut (clearly labeled as a different, single-press
   capability), or keep quick translate strictly off there? Recommended: offer a
   separate, explicitly labeled single-press binding; never silently reinterpret
   `Ctrl+C+C` as one press.
3. Overlay sequencing: land the exact current behavior (chord fills main window,
   RN-19) first and add the overlay as a later feature milestone (RN-24/28), or
   build the native overlay during the port? Recommended: port exact behavior
   first; the overlay is a spec feature Electron never shipped, and folding it
   into parity work muddies the matrix.
4. Clipboard timing: replace the fixed `100` ms with a bounded
   `changeCount`-style poll on macOS (with 100 ms kept as recorded fallback
   constant for parity runs)? Recommended: yes, poll with cap; keep the constant
   documented for the harness.
5. Tray API: `NSStatusItem` (behavior parity incl. click + double-click) vs
   `MenuBarExtra` (idiomatic SwiftUI, click-action support unverified)?
   Recommended: `NSStatusItem` until docs prove `MenuBarExtra` covers the
   shipped click contract.
6. Spec amendment: `spec:266` claims Linux needs no permission for the
   shortcut; portal/evdev verification will likely contradict that for parts of
   Wayland. Amend the spec when the matrix closes? Recommended: yes, amend
   `spec` 10.3 prerequisites with per-session rows driven by the verified matrix.
7. GNOME Wayland tray: accept "no tray icon, honest note in settings" as final
   (matches `tray.ts:82-85`), or invest in an SNI-extension-free story?
   Recommended: accept; the repo already chose this degradation for Electron.

## Brief corrections

1. The brief (and spec 10.2) describe the overlay, Esc-close and "above the
   active app" as today's behavior. They are not wired at runtime.
   `createOverlayWindowOptions` is used only by
   `tests/unit/electron/overlay-window.test.ts:4,7`; searching
   `electron/` for `createOverlayWindowOptions` returns only the factory
   (`electron/main/overlay-window.ts:14`). The live flow sends clipboard text to
   the main window (`electron/main/index.ts:86-95`,
   `electron/preload/index.ts:146-150`, `app/pages/index.vue:42-44`). Tray
   `Quick Translate` also focuses the main window
   (`electron/main/index.ts:119-127`). No Esc handling exists in the live path.
2. `quick-translate:open-full` and `quick-translate:close` are invoked by
   preload (`electron/preload/index.ts:143-145`) with no main-side handler and
   no entry in `electron/ipc/channels.ts`; `quick-translate:text` is likewise
   absent from the channels registry (`electron/main/index.ts:94`). Treat these
   as dead channels; do not port them into the FFI surface.
3. `createQuickTranslateService` (`electron/services/quick-translate/service.ts:23`)
   is unit-test-only (`tests/unit/electron/quick-translate.test.ts:50`); overlay
   translate flow never runs in main today.
4. The brief's defaults match code (`CommandOrControl+C+C` ->
   `Command + C + C` on darwin, `Ctrl + C + C` elsewhere,
   `shared/shortcuts/quick-translate.ts:51,57-59`), but the brief omitted the
   shipped timing constants: chord window `500` ms
   (`chord-detector.ts:20`, `quick-translate-controller.ts:41`) and clipboard
   read delay `100` ms (`quick-translate-controller.ts:40`). Windows targets are
   out of scope for the rewrite (`rust/DECISIONS.md` ADR-002, lines 11-16), so
   only darwin/linux resolution matters to the native apps.
5. The brief's phrase "remembers the last target language" is satisfied in code
   by persisted provider selection (`shared/schemas/settings.ts:48,72`,
   `app/stores/providers.ts:35,52,64`), not by an overlay-local memory (there is
   no overlay to remember anything).
6. Spec line `266` ("Windows and Linux do not require an equivalent
   user-granted permission") is kept as an unverified X11-era claim; flagged for
   amendment in open question 6.

## Dependency list (named, digging stopped per brief rule 7)

- macOS TCC: Accessibility/Input Monitoring classes for tap creation; pane URL
  stability across 14/15/26; tap re-arm and disable semantics. (Apple docs.)
- libuiohook/uiohook-napi native quirks (today's observer; stop-throws
  `key-observer.ts:93-98`). Not ported - only cited for current behavior.
- Electron `clipboard.readText` internals (today's reader).
- xdg-desktop-portal `GlobalShortcuts` backend coverage per GNOME/KDE release.
  (freedesktop/portal + distro docs.)
- Wayland: xdg-toplevel placement rules; `wlr-data-control` vs
  `ext-data-control` adoption; layer-shell implementation matrix.
  (wayland-protocols, compositor docs.)
- GTK4: clipboard focus requirements; window positioning rules per backend;
  gtk4-layer-shell scope. (docs.rs / GNOME docs.)
- `arboard` (or successor) platform matrix for the Rust clipboard seam.
  (crate docs/repo.)
- StatusNotifierItem host behavior: activate/context-menu split per desktop;
  GNOME extension dependence. (freedesktop spec.)
