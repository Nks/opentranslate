# RN-03: Desktop integration research - quick-translate, clipboard, overlay, tray

Task: how the native apps reproduce the quick-translate shortcut, clipboard read,
overlay and tray on macOS and Linux. Map rows: `rust/MAP.md:19` (RN-03),
related `rust/MAP.md:46` (RN-19), `rust/MAP.md:56` (RN-24), `rust/MAP.md:65` (RN-28),
`rust/MAP.md:81` ("Linux global shortcut on Wayland: after
`research/desktop-integration.md`.").

## Method and evidence limits (read first)

- Every in-repo claim below cites `path:line`. Constants are quoted verbatim.
- External claims: all re-checked in a verification pass, 2026-11-30. Each was
  settled from primary documentation via read-only fetches
  (`curl -sS --max-time 30 -A 'docs-lookup' <url>`, GET only, output narrowed
  with read-only grep/sed filters). Settled findings carry their source URL in
  the section below; items that stayed open say `unsettled` and why. Full
  fetch list: "Verification log" at the end of this file.
- One caveat the pass surfaced: Apple docs metadata read here reports a
  current platform version of `15.4` (kAXTrustedCheckOptionPrompt page), so
  macOS 26 behavior is not doc-confirmable from this endpoint and stays a
  hardware-verification item (see a.).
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

Findings (external) - settled 2026-11-30 from Apple documentation (JSON data
endpoints; same content as the browsable pages):
- `CGEventTapOptions` (listen-only question): "A passive listener receives
  events but cannot modify or divert them. An active filter may pass an event
  through unmodified, modify an event, or discard an event."
  (https://developer.apple.com/tutorials/data/documentation/coregraphics/cgeventtapoptions.json)
  `CGEventTapCallBack`: "If the event tap is an passive listener, your callback
  function may return the event that is passed in, or [nil]. In either case,
  the event stream is not affected." (quotation keeps the doc's own
  "an passive"). So a listen-only tap cannot divert the stream; the docs stop
  short of a delivery *guarantee* to the focused app - acceptance must still
  assert a real copy.
  (https://developer.apple.com/tutorials/data/documentation/coregraphics/cgeventtapcallback.json)
- Permission class: the tapCreate (CGEventTapCreate) Discussion names the
  Accessibility-family gate: "Event taps receive key up and key down events if
  one of the following conditions is true: The current process is running as
  the root user. Access for assistive devices is enabled." It also states
  "Only processes running as the root user may locate an event tap at the point
  where HID events enter the window server", and the silent-partial behavior:
  "If the event tap is not permitted to monitor one or more of the events
  specified in the [eventsOfInterest] parameter, then the appropriate bits in
  the mask are cleared. If that action results in an empty mask, this function
  returns [nil]."
  (https://developer.apple.com/tutorials/data/documentation/coregraphics/cgevent/tapcreate(tap:place:options:eventsofinterest:callback:userinfo:).json)
  "Input Monitoring" is **not named** on any Apple page opened this pass; the
  documented keyboard gate for session-level taps is accessibility trust.
- `NSEvent.addGlobalMonitorForEvents(matching:handler:)`: "Installs an event
  monitor that receives copies of events the system posts to other
  applications." / "Events are delivered asynchronously to your app and you
  can only observe the event; you cannot modify or otherwise prevent the event
  from being delivered to its original target application." / "Key-related
  events may only be monitored if accessibility is enabled or if your
  application is trusted for accessibility access (see AXIsProcessTrusted)." /
  "Note that your handler will not be called for events that are sent to your
  own application."
  (https://developer.apple.com/tutorials/data/documentation/appkit/nsevent/addGlobalMonitorForEvents(matching:handler:).json)
  Both candidate observation paths are now doc-verified as observe-only behind
  the Accessibility gate.
- `AXIsProcessTrustedWithOptions`: "Returns whether the current process is a
  trusted accessibility client."
  (https://developer.apple.com/tutorials/data/documentation/applicationservices/1459186-axisprocesstrustedwithoptions.json)
  `kAXTrustedCheckOptionPrompt` is documented as a global variable (introduced
  10.9; docs-current `15.4`) but the page carries no description prose
  (https://developer.apple.com/tutorials/data/documentation/applicationservices/kaxtrustedcheckoptionprompt.json)
  -> prompt wording: **unsettled** (docs silent). Whether a mid-session grant
  re-enables a tap created earlier: **unsettled** (no page opened this pass
  says; today's "then relaunch the app" copy,
  `quick-translate-messages.ts:40-43`, stays safe either way).
- Per-event modifier flags (needed by the `key-observer.ts:60-74` equivalent):
  `CGEventFlags` is "Constants that indicate the modifier key state at the
  time an event is created, as well as other event-related states." (reference
  list on the tapCreate page). Unsettled only for the NSEvent monitor's flag
  equivalence - spike question.
- System Settings deep link `x-apple.systempreferences:...Privacy_Accessibility`
  (`accessibility.ts:6-7`): **unsettled** - the URL scheme is not documented on
  developer.apple.com at all, so no primary source exists here to check
  14/15/26 against; keep shipping the string and verify the pane opens on
  hardware (and on macOS 26, per the Method caveat).
- Tap timeout / system-disable: **unsettled**. `tapIsEnabled` only says
  "Returns a Boolean value indicating whether an event tap is enabled."
  (https://developer.apple.com/tutorials/data/documentation/coregraphics/cgevent/tapisenabled(tap:).json)
  None of the tap pages opened this pass documents a disable-on-timeout rule;
  the re-arm path stays a spike requirement, not a doc fact.

Recommendation (updated after the 2026-11-30 docs pass):
- The Swift/AppKit layer owns the OS input observer. The docs settle the
  choice's safety, not its coverage: both `addGlobalMonitorForEvents` and a
  listen-only `tapCreate` are documented as observe-only behind the
  Accessibility gate, so start with `addGlobalMonitorForEvents(matching:handler:)`
  (smallest surface) and fall back to the listen-only tap only if a spike shows
  the monitor misses keydowns that today's libuiohook path sees (docs do not
  describe per-source event coverage for either; spike question). The Rust core
  owns everything between "key pressed" and "text ready": chord window, parse,
  gate, clipboard-agnostic orchestration. This mirrors the current
  dependency-injection shape exactly - the controller already injects
  `createObserver` and `readClipboardText`
  (`quick-translate-controller.ts:19-31,50-64`) - so port RN-19 unchanged and
  keep the 500 ms chord logic pure Rust for the parity harness (ADR-003).
- Keep the trust-poll idea, now with named APIs: poll `AXIsProcessTrusted` /
  `AXIsProcessTrustedWithOptions` (both documented; pass nil or omit the prompt
  option) and re-create the observer when the grant lands, replacing today's
  relaunch instruction. Re-enabling a pre-grant tap is doc-unstated, so
  re-creating is the safe route either way. Keep the link button; pane URL
  still needs the hardware check.

Traps:
- Listen-only vs default-tap confusion: a default (consuming) tap that swallows
  the first Cmd+C replicates the old "infinite feedback loop" bug
  (`key-observer.ts:6-8`). Acceptance must assert the focused app still copies.
- A tap created without permission may deliver nothing silently rather than
  error - now doc-confirmed for the tap path: "If the event tap is not
  permitted to monitor one or more of the events ... the appropriate bits in
  the mask are cleared" (see Findings). The UI state must come from the trust
  check, not from event flow (matches `accessibility.ts` pattern: gate first,
  then register).
- TCC databases, prompt style and pane URLs shift across macOS major versions;
  the docs endpoint read this pass only shows `15.4` as current, so pin the
  verification to 14, 15, 26 as separate hardware checks (docs cannot settle
  26 from here).
- Chord is modifier-state-sensitive: uiohook's keydown event carries live
  modifier flags (`key-observer.ts:11-17`); the native replacement must read
  flags per-event, not from a tracked modifier set, or fast Cmd-release between
  presses flips detection.
- Event taps can be disabled by the system (tap-timeout behavior: **unsettled**
  - no Apple page opened this pass documents it; `tapIsEnabled` merely reports
  the state); a re-arm path is needed or the shortcut dies silently after
  sleep/wake.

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

Findings (external) - settled 2026-11-30:
- X11 XRecord is a copy path: "XRecordEnableContext enables data transfer
  between the recording client and the X server. All core and extension
  protocol received from or sent to targeted clients that the recording client
  has expressed interest in will be recorded and reported to the recording
  client." The target clients keep their traffic; nothing is consumed.
  (https://www.x.org/releases/current/doc/libXtst/recordlib.txt)
- X11 XInput2 raw events: "A RawEvent provides the information provided by
  the driver to the client." / "RawEvents are sent exclusively to all root
  windows." / "Clients supporting XI 2.1 or later receive raw events at all
  times, even when the device is grabbed by another client." (and v2.1
  changelog: "RawEvents are sent regardless of the grab state.") The raw
  event's fields are detail/sourceid/flags/valuators/axisvalues - no
  modifier-state member; the non-raw `Device` event carries
  `mods: MODIFIERINFO` (`base_mods`, `latched_mods`, `locked_mods`,
  `effective_mods`). Answer to the modifier question: XRecord (protocol copy)
  and XI2 DeviceEvents carry per-event state; XI2 RawEvents do not.
  (https://www.x.org/releases/current/doc/inputproto/XI2proto.txt)
- X11 grabs as the consuming alternative: the same input docs center on
  `XGrabDevice`/`XGrabKeyboard` where events "are reported only to the
  grabbing client" - the consuming model to avoid.
  (https://www.x.org/releases/current/doc/libXi/inputlib.txt)
- Maintained-crate context (not a spec, but it is the primary source of its
  own matrix): `global-hotkey` (tauri-apps), 0.10.0 updated 2026-11-09, lists
  platforms as "- Windows - macOS - Linux (X11 Only)" - i.e. current Rust
  shortcut tooling assumes X11 observation is the only non-Wayland option.
  (https://raw.githubusercontent.com/tauri-apps/global-hotkey/dev/README.md,
  https://crates.io/api/v1/crates/global-hotkey)
- Wayland, normal client: confirmed "nothing". Core protocol: "A seat
  typically has a pointer and maintains a keyboard focus and a pointer
  focus." and `wl_keyboard` enter/leave exist only for the focused surface
  ("enter event Notification that this seat's keyboard focus is on a certain
  surface."). No client-side API observes input delivered to other clients.
  (https://wayland.app/protocols/wayland)
- xdg-desktop-portal `GlobalShortcuts` (portal doc page): "This portal lets
  applications create global shortcuts sessions, and register shortcuts to
  them. These shortcuts are activated regardless of the focused state of the
  application window." / "BindShortcuts() ... This will typically result in
  the portal presenting a dialog showing the shortcuts and allowing users to
  configure the shortcuts. An application can only attempt to bind shortcuts
  of a session once." / "The Activated and Deactivated signals are emitted,
  respectively, whenever a shortcut is activated and deactivated." The
  trigger is one string per shortcut: "The preferred shortcut trigger,
  defined as described by the shortcuts XDG specification." So the earlier
  reading is confirmed: one keybinding, one signal; "C pressed twice" is NOT
  expressible, and a single `Ctrl+C` binding would fire on every copy -
  rejected per `spec:246`.
  (https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
- GlobalShortcuts backend coverage: GNOME - settled: xdg-desktop-portal-gnome
  NEWS, "Changes in 48.rc ... - Add global shortcuts portal backend" (plus
  later fix lines "Improvements to the Global Shortcuts portal", "Properly
  send the Global Shortcut activation token to the portal frontend", "Various
  fixed to the Global Shortcuts portal").
  (https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/raw/main/NEWS)
  KDE - **unsettled**: neither the GitLab raw NEWS (`master` and `HEAD` paths)
  nor the GitHub mirror's NEWS produced readable changelog text in this pass
  (two routes, multiple tries); portal-kde's GlobalShortcuts support and
  version remain to be checked at implementation time.
- Press-vs-release delivery detail: **unsettled** - the portal doc names the
  `Activated`/`Deactivated` signals but says nothing about press vs release
  timing.
- evdev (`/dev/input`) permission model: **unsettled** - the group
  membership/udev rules policy is shipped by systemd/udev, whose sources are
  not in this run's allowed primary-source list. Whether that counts against
  `spec:266` therefore stays open (it clearly is not "nothing to configure",
  but no citable source was opened here).

Capability matrix (honest, current evidence only; updated by the 2026-11-30
verification pass; `verify` below now means "still no primary source"):

| Session            | Passive observe other apps' keys | Express `Ctrl+C+C` double-tap | Permission needed        | Evidence |
|--------------------|----------------------------------|-------------------------------|--------------------------|----------|
| X11                | yes (today, via libuiohook)      | yes (app-side window)         | none per `spec:266`      | code `key-observer.ts:43`, `spec:247,266` |
| X11 native (no X)  | yes: XRecord protocol copy; XI2 raw also non-consuming | yes (app-side window) | none named in the X specs | recordlib.txt + XI2proto.txt (b.) |
| GNOME Wayland      | client: none; portal: yes (backend since portal-gnome 48.rc) | no - portal trigger is one keybinding | portal: user binds via dialog (not TCC-style) | wayland.app core page + GlobalShortcuts doc + portal-gnome NEWS |
| KDE Wayland        | client: none; portal backend coverage unsettled | no (same portal shape) | unsettled (backend) | GlobalShortcuts doc; portal-kde changelog unread |
| evdev fallback     | raw device access (outside X/Wayland) | app-side, same chord    | input group / udev: unsettled | no allowed source opened |

Recommendation (updated after the docs pass):
- Ship X11 observation natively; docs settled both routes as non-consuming.
  Prefer XRecord: it copies the full protocol stream ("All core and extension
  protocol received from or sent to targeted clients ... will be recorded and
  reported to the recording client"), matching uiohook's per-event state
  fidelity; use XI2 raw (plus app-side modifier tracking, since raw events
  carry no mods) only if a spike shows gaps in XRecord delivery. Never use a
  keyboard grab: a grab consumes ("Events ... are reported only to the
  grabbing client", inputlib.txt), violating `spec:247`.
- On Wayland, verification is done and closes the question: normal clients
  observe nothing (core protocol, b.), and the GlobalShortcuts portal defines
  exactly one trigger string per shortcut ("defined as described by the
  shortcuts XDG specification"), so the double-tap is NOT expressible; a
  `Ctrl+C` binding would fire on every copy (wrong trigger, `spec:246`).
  The chord is therefore **unsupported on Wayland sessions** (GNOME backend
  exists since portal-gnome 48.rc but cannot model the gesture; KDE backend
  status irrelevant for the chord): settings shows the shortcut disabled with
  a visible reason naming the session type, exactly the honest-disabled
  pattern already in copy (`quick-translate-messages.ts:22-31`). A portal
  single-press alternative is a separate product decision - see open
  question 2, which docs now inform.
- Keep evdev only as a documented, opt-in power-user fallback; its permission
  model stayed **unsettled** (systemd/udev policy is outside this run's
  allowed sources), so do not auto-install udev rules and do not advertise
  evdev until someone reads the real policy.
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
- Portal shortcuts fire on the session's compositor policy (press vs release):
  the portal doc names `Activated`/`Deactivated` but is silent on timing -
  **unsettled**; verify before wiring any portal-driven trigger, or the
  `elapsed > 0` double-tap math (`chord-detector.ts:34`) misfires.
- `spec:266` ("Linux ... do not require ... permission") is now partly
  settled: for the X11 path the X specs name no permission (claim holds on
  X11); on Wayland the portal requires a user-configuration dialog ("allowing
  users to configure the shortcuts") - not a runtime grant, but not "no user
  step" either; evdev unsettled. Amend the spec (open question 6) rather than
  silently carrying the blanket claim.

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

Findings (external) - settled 2026-11-30:
- macOS `NSPasteboard.changeCount`: "The change count starts at zero when a
  client creates the receiver and becomes the first owner. The change count
  subsequently increments each time the pasteboard ownership changes." The
  same page shows `clearContents()` and `declareTypes(_:owner:)` return the
  new count. It tracks ownership changes, not individual item writes - one
  copy, one bump.
  (https://developer.apple.com/tutorials/data/documentation/appkit/nspasteboard/changecount.json)
- Wayland core protocol, clipboard follows focus: "The selection event is
  sent to a client immediately before receiving keyboard focus and when a new
  selection is set while the client has keyboard focus." and "The data_offer
  is valid until a new data_offer or NULL is received or until the client
  loses keyboard focus." An unfocused client holds no valid offer on plain
  Wayland - the earlier focus concern is confirmed by the protocol itself.
  (https://wayland.app/protocols/wayland)
- `ext-data-control-v1` (staging, wayland-protocols): "This protocol allows a
  privileged client to control data devices. In particular, the client will be
  able to manage the current selection and take the role of a clipboard
  manager." Its `selection` event arrives "when a new selection is set" with
  no focus condition, and `receive` has no focus precondition either -
  unfocused reads are what this protocol exists for. Compositor table: KWin
  6.7, Sway 1.11, Hyprland 0.57.2, labwc, niri, river, Qtile implemented;
  Mutter 51 and Weston 15.0.1 not implemented (so GNOME Wayland, as
  published, supports neither data-control protocol).
  (https://wayland.app/protocols/ext-data-control-v1)
- `wlr-data-control-unstable-v1`: "This protocol is deprecated and not
  intended for production use." - and its table shows KWin 6.7 not
  implemented (KDE is on ext), while Sway/Hyprland still carry it. Use ext,
  treat wlr- as legacy fallback for wlroots-only stragglers if ever needed.
  (https://wayland.app/protocols/wlr-data-control-unstable-v1)
- X11 selection ownership: the `arboard` README states the mechanism plainly:
  "X11 and Wayland put the responsibility for answering paste requests and
  serving data on the application which originally copied it onto the
  clipboard." and "A clipboard manager can make contents available even after
  a process previously owning it exits." Reading after the chord is racing the
  source app's lifetime unless a clipboard manager (default on major desktops)
  has retained the copy - matches today's 100 ms-delay reality.
  (https://raw.githubusercontent.com/1Password/arboard/master/README.md)
- Rust clipboard crates (crates.io API, fields `max_stable_version` /
  `updated_at`): `arboard` 3.7.0 (2026-10-15) - README: default Linux backend
  "supports X11 (or XWayland implementations)"; Wayland needs the
  `wayland-data-control` feature, which "relies on the data-control protocol
  extension(s), which _are not_ supported by all Wayland compositors", and
  otherwise "arboard won't function in a pure Wayland environment".
  Alternatives verified: `wl-clipboard-rs` 0.9.5 (2026-10-26), "Access to the
  Wayland clipboard for terminal and other window-less applications.";
  `smithay-clipboard` 0.7.3 (2025-11-02).
  (https://crates.io/api/v1/crates/arboard,
  https://crates.io/api/v1/crates/wl-clipboard-rs,
  https://crates.io/api/v1/crates/smithay-clipboard)
- Unsettled: gtk4 `GdkClipboard` prose on unfocused reads - the docs.rs page
  text would not extract through the curl filters in this pass; the core
  protocol quotes above carry the Wayland focus rule regardless. The
  `wl-clipboard` tool's own mechanism: **unsettled** - its repository is not
  in this run's allowed primary-source list.

Recommendation (updated after the docs pass):
- Keep the clipboard reader on the UI side behind the same injected-function
  seam the Electron controller uses today (`quick-translate-controller.ts:21`);
  the Rust core stays OS-agnostic. macOS: Swift reads `NSPasteboard`. Linux:
  the docs settle the split - X11: GTK4 clipboard or `arboard` (3.7.0, X11
  default backend); Wayland: read through the data-control protocol where the
  compositor implements it (`arboard` with `wayland-data-control`, or
  `wl-clipboard-rs` 0.9.5 / `smithay-clipboard` 0.7.3); plain-GTK unfocused
  reads do not satisfy the protocol's focus rule.
- Replace the fixed `100` ms sleep on macOS with a `changeCount` poll: capture
  `changeCount` at chord time, wait for it to change (cap, say, the same 100 ms
  grace plus a retry window), fall back to reading current contents if it never
  changes (covers "user hit the chord without a fresh copy"). Docs pass done:
  the count bumps "each time the pasteboard ownership changes", so a poll on
  ownership change is exactly the right primitive.
- Parity note: keep the `100` ms figure in the port as the *fallback* timing so
  the contract harness can reproduce Electron's clock behavior; record it in the
  scenario layer (ADR-003).
- On Wayland the block is confirmed by the core protocol (offers die when the
  client loses focus, c.), so route the unfocused read through
  `ext-data-control` where the compositor implements it (KWin 6.7, Sway,
  Hyprland per the wayland.app tables) and treat "no clipboard read while
  unfocused" as another capability-gated state rather than a hang or a
  focus-steal. Published support marks Mutter 51 as implementing neither
  data-control protocol, so on GNOME Wayland the unfocused read is expected
  blocked; that expectation rides on one secondary aggregator page and still
  wants one on-machine check before the settings copy is written.

Traps:
- Reading clipboard *before* focus changes matter: today's main-window path
  (`index.ts:86-95`) focuses the window after the read (`CLIPBOARD_READ_DELAY_MS`
  timeout runs before `sendTextToMainWindow`), so no focus race exists on
  X11; a native overlay that takes focus *first* would poison a Wayland read.
  Order matters: read, then present.
- Fixed 100 ms is a guess that already leaks: slow copies (large text) will
  race. `changeCount` polling removes the guess on macOS. On Linux: X11 has no
  documented bump event in the sources opened (ownership rules in the arboard
  README, c.); on Wayland where data-control is available the `selection`
  event ("sent to a client when a new selection is set") is the
  bump-notification to wait on instead of sleeping.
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

Findings (external) - settled 2026-11-30:
- macOS panel: `NSPanel` is "A special kind of window that typically performs
  a function that is auxiliary to the main window."
  (https://developer.apple.com/tutorials/data/documentation/appkit/nspanel.json)
  `NSWindow.StyleMask.nonactivatingPanel`: "The window is a panel or a subclass
  of [NSWindow] that does not activate the owning app."
  (https://developer.apple.com/tutorials/data/documentation/appkit/nswindow/stylemask-swift.struct/nonactivatingpanel.json)
  `NSPanel.becomesKeyOnlyIfNeeded`: "A Boolean value that indicates whether the
  receiver becomes the key window only when needed."
  (https://developer.apple.com/tutorials/data/documentation/appkit/nspanel/becomeskeyonlyifneeded.json)
  Levels: "The standard window levels in macOS." / "The stacking of levels
  takes precedence over the stacking of windows within each level. That is,
  even the bottom window in a level will obscure the top window of the next
  level down." `floating` is "Useful for floating palettes."
  (https://developer.apple.com/tutorials/data/documentation/appkit/nswindow/level-swift.struct.json)
  Collection behavior: `canJoinAllSpaces` - "The window can appear in all
  spaces."; `fullScreenAuxiliary` - "The window displays on the same space as
  the full screen window." (the full-screen flag the trap asked for).
  (https://developer.apple.com/tutorials/data/documentation/appkit/nswindow/collectionbehavior-swift.struct/canjoinallspaces.json,
  https://developer.apple.com/tutorials/data/documentation/appkit/nswindow/collectionbehavior-swift.struct/fullscreenauxiliary.json)
  Nonactivating + Esc-key delivery is not addressed on these pages: still a
  spike gate.
- Wayland placement: xdg-toplevel has no programmatic move - the request doc
  says "Start an interactive, user-driven move of the surface." and "This
  request must be used in response to some sort of user action like a button
  press, key press, or touch down event." The earlier "clients cannot
  position" expectation is confirmed by the protocol.
  (https://gitlab.freedesktop.org/wayland/wayland-protocols/-/raw/main/stable/xdg-shell/xdg-shell.xml)
- layer-shell scope, per the gtk4-layer-shell README: "Layer shell __is
  supported__ on: - wlroots based compositors (such as __Sway__) - Smithay
  based compositors (such as __COSMIC__) - __Mir__ based compositors (some may
  not enable the protocol by default ...) - __KDE Plasma__ on wayland"; "Layer
  shell __is not supported__ on: - Gnome-on-Wayland - Any X11 desktop". The
  crate the plan can use: README points at crates.io `gtk4-layer-shell`
  (safe Rust bindings by @pentamassiv): 0.9.0, updated 2026-11-21, active.
  (https://raw.githubusercontent.com/wmww/gtk4-layer-shell/main/README.md,
  https://crates.io/api/v1/crates/gtk4-layer-shell)
- The protocol page agrees on scope: `zwlr_layer_shell_v1` "create surfaces
  that are layers of the desktop", layers `background/bottom/top/overlay`;
  the support table lists KWin 6.7, Sway 1.11, Hyprland 0.57.2, labwc, niri,
  river (protocol v3-v5) implemented and Mutter 51 / Weston 15.0.1 not.
  (https://wayland.app/protocols/wlr-layer-shell-unstable-v1)
- X11 positioning in GTK4: **unsettled**. The docs.rs `WindowExt` page exposes
  a `move_` method token, but its descriptive prose never extracted through
  the curl filters in several tries; the "works on X11" expectation stays
  unverified. The `ext-layer-shell-v1` wayland.app page also gave no
  extractable body (two tries) - immaterial here, since wlr-layer-shell plus
  the library README already settle the usable scope.

Recommendation (updated after the docs pass):
- macOS: implement the overlay as a nonactivating `NSPanel` so the focused app
  keeps its selection and caret (spec:249 says "above the active application" -
  an activating window would stop being "above" after focus loss). The flags
  are now named from docs: `nonactivatingPanel` mask, a `Level` above normal
  windows, `canJoinAllSpaces` + `fullScreenAuxiliary` collection behavior.
  Esc closes it; the nonactivating + key-window combination is not doc-stated
  and must pass the spike before UI exists.
- Linux: per session type. X11: GTK4 window centered like today's `center:
  true` intent - but note the GTK4 positioning prose stayed **unsettled**
  above, and the layer-shell README says layer shell works only on Wayland
  ("Layer shell __is not supported__ on: ... Any X11 desktop"), so the X11
  centering needs the spike as well. Wayland: on layer-shell sessions
  (KDE Plasma, wlroots/Smithay/Mir per the verified list) use the
  `gtk4-layer-shell` crate (0.9.0, active) as a top or overlay layer; the
  compositor decides placement (anchor/margin rules in the protocol). On
  GNOME the absence is now verified (README + support table), so fall back to
  today's real behavior - restore the main window and fill the editor - and
  label quick translate as "reduced: opens the app window on this desktop" in
  settings. Never promise "overlay above your app" where it cannot hold.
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
- Wayland positioning: settled as feared - xdg-toplevel's only move is
  "interactive, user-driven" and "must be used in response to some sort of
  user action" (d. Findings). Any "centered floating card" assumption from
  X11/Electron is a client-side fiction on plain xdg-toplevel; do not
  implement a move-the-window hack, it will silently no-op.
- `skipTaskbar: true` has no Wayland equivalent a client controls; taskbar
  behavior is compositor policy (dependency: verify per compositor, or accept
  divergence honestly).
- Full-screen Space (macOS video/game modes): settled - the flag exists and is
  documented: `fullScreenAuxiliary`, "The window displays on the same space as
  the full screen window." (d. Findings).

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

Findings (external) - settled 2026-11-30:
- `MenuBarExtra`: "A scene that renders itself as a persistent control in the
  system menu bar." / "Use a [MenuBarExtra] when you want to provide access to
  commonly used functionality, even when your app is not active."
  (https://developer.apple.com/tutorials/data/documentation/swiftui/menubarextra.json)
  Styles are a protocol `MenuBarExtraStyle` ("A specification for the
  appearance and behavior of a menu bar extra scene.") with a default
  (`AutomaticMenuBarExtraStyle`, "The default menu bar extra style.") and a
  `window` style: "A menu bar extra style that renders its contents in a
  popover-like window."
  (https://developer.apple.com/tutorials/data/documentation/swiftui/menubarextrastyle.json,
  https://developer.apple.com/tutorials/data/documentation/swiftui/menubarextrastyle/window.json)
  The pages opened document menu/popover content styles, not an arbitrary
  click handler; template-image handling is not described on them. macOS 26
  menu-bar behavior for third-party extras: **unsettled** - the docs metadata
  this pass only shows current `15.4` (Method).
- `NSStatusItem`: "An individual element displayed in the system menu bar.";
  created via `NSStatusBar.system.statusItem(withLength:)`; "Use the [button]
  property to customize the appearance and behavior of the status item." The
  button-property + menu shape matches the shipped contract (icon, menu,
  click actions), but the page does not enumerate click vs double-click
  event delivery - that stays a spike item, as today's Electron contract has
  both (`tray.ts:100-106`).
  (https://developer.apple.com/tutorials/data/documentation/appkit/nsstatusitem.json)
- freedesktop StatusNotifierItem spec: **unsettled** - the SNI spec lives on
  infrastructure outside this run's allowed source list, so activate vs
  context-menu semantics were not opened; the tray's click-vs-double-click
  porting question stays pinned to a scenario test.
- Rust SNI/tray option, settled: crate `tray-icon` 0.27.0, updated 2026-11-25,
  "Create tray icons for desktop applications"
  (https://crates.io/api/v1/crates/tray-icon); its docs.rs page references a
  "Linux/BSD AppIndicator backend, an event loop must be running on the
  thread." plus "libappindicator" and a "Linux StatusNotifierItem status."
  section (https://docs.rs/tray-icon/latest/tray_icon/index.html). GNOME
  extension reality behind `tray.ts:82-85`: **unsettled** (extensions site
  not an allowed source); the in-repo note stands.

Recommendation:
- macOS: `NSStatusItem` via AppKit inside the Swift app, and the docs pass
  leaves that lean standing: the documented `MenuBarExtra` surface is a
  persistent control with menu or popover-like content styles, with no
  documented click-action hook, while `NSStatusItem` exposes a customizable
  `button` + menu (quotes above) - the shape the shipped contract needs
  (`tray.ts:100-106`). Template-image behavior is not doc-verified on these
  pages, so keep `trayTemplate@2x.png` semantics (`tray.ts:42-44`) and confirm
  re-tinting in the spike.
- Linux: implement StatusNotifierItem with `tray-icon` (0.27.0, updated
  2026-11-25; its docs describe the AppIndicator backend and an SNI status
  section) - a maintained Rust option now verified, so no libayatana bindings
  need writing. Where no SNI host exists, degrade exactly as today's comment
  describes: no icon, app still works (`tray.ts:82-85`); do not spawn a second
  window as a tray substitute.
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

Legend: `yes-code` = shipped today, evidenced in repo; `verified` = primary
source opened in the 2026-11-30 pass (URLs in the sections); `verify` = still
no primary source; `gate` = must ship as visible disabled-with-reason state;
`n/a` = not applicable.

| Capability | macOS 14/15/26 | Linux X11 | GNOME Wayland | KDE Wayland |
|---|---|---|---|---|
| Passive chord observe, copy untouched | yes-code today (libuiohook); native: verified both tap options observe-only, Accessibility gate (a.) | yes-code today; native verified: XRecord protocol copy / XI2 raw (b.) | client: none (core protocol); portal: yes (backend since 48.rc) | client: none; portal backend coverage unsettled |
| Double-tap gesture expressible | yes (app-side 500 ms window) | yes (app-side) | no - portal trigger is one keybinding (b.); gate | no (same portal shape); gate |
| Permission UX + settings deep link | yes-code (`accessibility.ts`); pane URL hardware-check (a.) | none named in X docs | portal needs user binding via dialog (not TCC-style) | unsettled (backend) |
| Clipboard read while unfocused, after chord | yes-code (100 ms delay); `changeCount` documented | yes-code; X11 ownership rules in arboard README | blocked: focus rule in core protocol; neither data-control listed for Mutter (c.; one on-machine check left) | possible via ext-data-control (KWin 6.7 listed) |
| Overlay above active app, centered | verified flag names: nonactivatingPanel + Level + fullScreenAuxiliary (d.; Esc spike open) | yes-intent (Electron opts; factory unused) - GTK4 move prose unsettled (d.) | no layer-shell (verified) -> fallback = main-window (today's path) | layer-shell v5 on KWin (d.) |
| Tray/menu-bar item | yes-code (`tray.ts`); NSStatusItem/MenuBarExtra documented (e.) | `tray-icon` 0.27.0 available; host reality per desktop open | gate (`tray.ts:82-85` in-repo note) | `tray-icon` available; SNI spec unsettled |
| Esc closes overlay | n/a today (no live overlay) | n/a today | n/a today | n/a today |

## Per-platform recommendation (short)

- macOS: Swift owns the observer (global monitor first, listen-only tap as the
  documented fallback; both verified observe-only behind Accessibility) +
  NSPasteboard changeCount read + NSPanel overlay + NSStatusItem; Rust core
  owns parse, chord window, quick-translate service, capability enum,
  settings. Deepest risks after the pass: pane-URL + macOS 26 behavior
  (docs current `15.4`), nonactivating-panel Esc delivery, tap timeout/re-arm
  - all spike/hardware items, none doc-answerable from here.
- Linux X11: native passive observer (XRecord preferred; XI2 raw as the
  no-modifier-state alternative - both docs-verified non-consuming), same core
  chord code, GTK4 window for the overlay pending a positioning spike,
  `tray-icon`-based SNI tray after on-desktop host checks. Everything today's
  app does is reproducible here.
- Linux Wayland: portal-gated, and the gate is now known: the chord is not
  expressible through GlobalShortcuts (one keybinding per shortcut, docs), so
  ship it unsupported-with-visible-reason (never the wrong single-`Ctrl+C`
  trigger); clipboard via ext-data-control where the compositor lists support
  (KWin yes, Mutter not per wayland.app); layer-shell overlay only on
  layer-shell sessions (KDE/wlroots verified); GNOME falls back to the shipped
  main-window path (today's real behavior), which the verification confirmed
  as the only honest GNOME answer.

## Open questions for the owner

1. macOS: should the Rust core sit behind an input-observer FFI trait with
   Swift implementing it, or should Swift own the whole key path and call the
   core only after the chord fires? Recommended: Swift owns the OS tap; core
   receives "chord pressed" events; keeps core testable and matches the
   injected-factory shape today (`quick-translate-controller.ts:50-64`).
   Update 2026-11-30: docs pass settled the API question underneath this one
   (both candidate APIs observe-only behind Accessibility, a.); recommendation
   unchanged.
2. Wayland: when the double-tap cannot be delivered, offer a single-press
   alternative shortcut (clearly labeled as a different, single-press
   capability), or keep quick translate strictly off there? Recommended: offer a
   separate, explicitly labeled single-press binding; never silently reinterpret
   `Ctrl+C+C` as one press.
   Update 2026-11-30: confirmed the double-tap is not expressible - the portal
   defines one trigger string per shortcut and the chord needs two identical
   presses; a single-press option would be a GlobalShortcuts binding, approved
   by the user through the bind dialog; GNOME backend exists since
   portal-gnome 48.rc, KDE's is unsettled. Recommendation stands.
3. Overlay sequencing: land the exact current behavior (chord fills main window,
   RN-19) first and add the overlay as a later feature milestone (RN-24/28), or
   build the native overlay during the port? Recommended: port exact behavior
   first; the overlay is a spec feature Electron never shipped, and folding it
   into parity work muddies the matrix.
   Update 2026-11-30: no docs evidence changes this; the pass adds one fact
   for the later milestone - a Wayland overlay is only possible on
   layer-shell compositors (GNOME verified impossible, d.), which makes the
   deferred-overlay plan even safer.
4. Clipboard timing: replace the fixed `100` ms with a bounded
   `changeCount`-style poll on macOS (with 100 ms kept as recorded fallback
   constant for parity runs)? Recommended: yes, poll with cap; keep the constant
   documented for the harness.
   Update 2026-11-30: `changeCount` documented - increments "each time the
   pasteboard ownership changes", so the poll is sound. On Wayland where
   ext-data-control exists, the `selection` event is the equivalent wait
   primitive; on GNOME neither is available (c.). Recommendation stands.
5. Tray API: `NSStatusItem` (behavior parity incl. click + double-click) vs
   `MenuBarExtra` (idiomatic SwiftUI, click-action support unverified)?
   Recommended: `NSStatusItem` until docs prove `MenuBarExtra` covers the
   shipped click contract.
   Update 2026-11-30: docs show only menu/popover-like content styles for
   `MenuBarExtra`, no click-action API; `NSStatusItem` documents a customizable
   `button`. No proof `MenuBarExtra` covers the click contract, so the
   `NSStatusItem` recommendation stands (double-click delivery still to be
   spiked).
6. Spec amendment: `spec:266` claims Linux needs no permission for the
   shortcut; portal/evdev verification will likely contradict that for parts of
   Wayland. Amend the spec when the matrix closes? Recommended: yes, amend
   `spec` 10.3 prerequisites with per-session rows driven by the verified matrix.
   Update 2026-11-30: partially settled - the X specs name no permission for
   the X11 path (claim survives there); the portal inserts a user bind/config
   dialog on Wayland; evdev unsettled. The amendment now has quotable primary
   text for each row.
7. GNOME Wayland tray: accept "no tray icon, honest note in settings" as final
   (matches `tray.ts:82-85`), or invest in an SNI-extension-free story?
   Recommended: accept; the repo already chose this degradation for Electron.
   Update 2026-11-30: SNI spec text and GNOME-extension reality stayed outside
   the allowed sources (unsettled); what was settled is that `tray-icon` 0.27.0
   is a maintained Rust option where a host does exist. Recommendation stands.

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

## Dependency list (named, statuses from the 2026-11-30 pass)

- macOS TCC: Accessibility/Input Monitoring classes for tap creation; pane URL
  stability across 14/15/26; tap re-arm and disable semantics. (Apple docs.)
  Settled: docs name "Access for assistive devices"/accessibility trust for
  keyboard taps; Input Monitoring never appears on the pages opened.
  Unsettled: pane URL, macOS 26, mid-session grant/re-arm, timeout/disable.
- libuiohook/uiohook-napi native quirks (today's observer; stop-throws
  `key-observer.ts:93-98`). Not ported - only cited for current behavior.
- Electron `clipboard.readText` internals (today's reader). Replaced as
  research target by the NSPasteboard/protocol docs quoted in c.; no longer
  blocking.
- xdg-desktop-portal `GlobalShortcuts` backend coverage per GNOME/KDE release.
  Settled GNOME side: portal-gnome NEWS adds the backend at 48.rc. Unsettled
  KDE side: portal-kde changelog would not render for the fetcher.
- Wayland: xdg-toplevel placement rules; `wlr-data-control` vs
  `ext-data-control` adoption; layer-shell implementation matrix. All settled
  with protocol text plus the wayland.app tables (c., d.); one on-machine
  spot-check left for the Mutter data-control row before copy is written.
- GTK4: clipboard focus requirements; window positioning rules per backend;
  gtk4-layer-shell scope. Scope settled via the library README + crate
  status; clipboard focus settled from the core protocol, not GdkClipboard
  (page prose unextractable here); GTK4 X11 positioning prose unsettled.
- `arboard` (or successor) platform matrix for the Rust clipboard seam.
  Settled: 3.7.0, X11 default, `wayland-data-control` feature; alternatives
  `wl-clipboard-rs` 0.9.5, `smithay-clipboard` 0.7.3 (dates in c.).
- StatusNotifierItem host behavior: activate/context-menu split per desktop;
  GNOME extension dependence. (freedesktop spec.) Unsettled - spec host and
  GNOME extensions site are outside this run's allowed sources; the Rust
  crate option is settled (`tray-icon` 0.27.0).

## Verification log (2026-11-30; one line per URL fetched)

Apple docs JSON (prefix `https://developer.apple.com/tutorials/data/documentation/` omitted):

- `appkit/nspasteboard/changecount.json` - settled: changeCount increments on
  pasteboard ownership change; clearContents/declareTypes return the new count (c.).
- `coregraphics/ceventtapcreate.json` - 404 probe; wrong slug.
- `appkit/nsevent/addglobalmonitor.json` - 404 probe; wrong slug.
- `coregraphics/1558426-cgeventtapcreate.json` - 404 probe.
- `appkit/nsevent/addglobalmonitor(matching:handler:).json` - 404 probe;
  lowercase slug rejected.
- `coregraphics/CGEventTapCreate.json` - 404 probe.
- `coregraphics.json` - framework index probe; no tap path under this key form.
- `appkit/nsevent.json` - index probe; found the exact-case global-monitor slug.
- `appkit/nsevent/addGlobalMonitorForEvents(matching:handler:).json` - settled:
  observe-only monitor; keys need accessibility; own-app events excluded (a.).
- `coregraphics/quartz-event-services.json` - settled: located tapCreate/options/
  callback slugs; "Event taps make it possible to monitor and filter input
  events ... prior to their delivery to a foreground application."
- `coregraphics/cgevent/tapcreate(tap:place:options:eventsofinterest:callback:userinfo:).json` -
  settled: root-only HID tap; accessibility condition for key events; silent
  mask-clearing when unpermitted (a.).
- `coregraphics/cgeventtapoptions.json` - settled: passive listener "cannot
  modify or divert" vs active filter (a.).
- `coregraphics/working-with-event-taps.json` - 404 probe.
- `applicationservices/1460720-axisprocesstrusted.json` - settled: trust-check
  page + reference to the WithOptions slug (a.).
- `applicationservices/AXIsProcessTrustedWithOptions.json` - 404 probe.
- `applicationservices/1459186-axisprocesstrustedwithoptions.json` - settled:
  WithOptions blurb (a.).
- `coregraphics/cgeventtapcallback.json` - settled: passive listener return
  "the event stream is not affected" (a.).
- `applicationservices/kaxtrustedcheckoptionprompt.json` - partial: constant
  exists (10.9+, docs-current `15.4`); no prompt-behavior prose (a.).
- `appkit/nspanel.json` (twice: text, then reference grep) - settled: panel
  definition; located becomesKeyOnlyIfNeeded (d.).
- `appkit/nswindow/stylemask-swift.struct/nonactivatingpanel.json` - settled
  (d.).
- `appkit/nswindow/collectionbehavior-swift.struct/fullscreenauxiliary.json` -
  settled (d.).
- `appkit/nswindow/collectionbehavior-swift.struct/canjoinallspaces.json` -
  settled (d.).
- `appkit/nswindow/level-swift.struct.json` - settled: level stacking quote (d.).
- `appkit/nsstatusitem.json` - settled: status-item + button contract (e.).
- `swiftui/menubarextra.json` - settled: persistent menu-bar control (e.).
- `swiftui/menubarextrastyle.json` - settled: style protocol + default (e.).
- `swiftui/menubarextrastyle/window.json` - settled: "popover-like window" (e.).
- `appkit/nspanel/becomeskeyonlyifneeded.json` - settled (d.).
- `coregraphics/cgevent/tapisenabled(tap:).json` - settled API line; timeout
  semantics absent (a.).

Other sources:

- `https://www.x.org/releases/current/doc/record/record.txt` - 404 probe (moved).
- `https://www.x.org/releases/current/doc/` + `https://www.x.org/archive/current/doc/` -
  index probes; located recordlib/inputlib/XI2proto paths.
- `https://www.x.org/releases/current/doc/libXtst/recordlib.txt` - settled:
  XRecord copies all protocol to the recorder; nothing consumed (b., c.).
- `https://www.x.org/releases/current/doc/libXi/inputlib.txt` - settled: grab
  semantics "reported only to the grabbing client" (b.).
- `https://www.x.org/releases/current/doc/inputproto/XI2proto.txt` - settled:
  RawEvent driver-copy semantics; raw survives other clients' grabs (XI2.1);
  mods on DeviceEvent not RawEvent (b.).
- `https://flatpak.github.io/xdg-desktop-portal/` and
  `https://flatpak.github.io/xdg-desktop-portal/page-docs/` +
  `.../page-docs/generated/interface-org.freedesktop.portal.GlobalShortcuts.html` -
  probes; old generated-page path dead.
- `https://flatpak.github.io/xdg-desktop-portal/docs/` - index probe; found the
  `doc-*.html` naming.
- `https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html` -
  settled: focus-independent activation, bind dialog, Activated/Deactivated,
  single XDG-spec trigger string per shortcut (b.).
- `https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/raw/main/NEWS` -
  settled: "Add global shortcuts portal backend" in 48.rc (b.).
- `https://invent.kde.org/linux/xdg-desktop-portal-kde/-/raw/master/NEWS` and
  `.../-/raw/HEAD/NEWS` - unsettled: GitLab raw paths returned HTML, no
  changelog text.
- `https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/NEWS` -
  unsettled: mirror path produced no shortcut lines.
- `https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/README.md` -
  probe; no per-backend support matrix present.
- `https://wayland.app/protocols/wayland` - settled: seat focus model; core
  clipboard offer requires/loses keyboard focus (b., c.).
- `https://wayland.app/protocols/ext-data-control-v1` - settled: staging
  status, clipboard-manager role, compositor table incl. KWin yes / Mutter no (c.).
- `https://wayland.app/protocols/wlr-data-control-unstable-v1` - settled:
  "deprecated and not intended for production use"; KWin 6.7 not listed (c.).
- `https://wayland.app/protocols/ext-layer-shell-v1` - unsettled: page body not
  extractable (two probes).
- `https://wayland.app/protocols/wlr-layer-shell-unstable-v1` - settled: layer
  definitions; support table incl. KWin v5, Mutter 51 not (d.).
- `https://gitlab.freedesktop.org/wayland/wayland-protocols/-/raw/main/stable/xdg-shell/xdg-shell.xml` -
  settled: move is "interactive, user-driven" only (d.).
- `https://raw.githubusercontent.com/tauri-apps/global-hotkey/dev/README.md` -
  settled: "Linux (X11 Only)" platform list (b.).
- `https://crates.io/api/v1/crates/global-hotkey` - settled: 0.10.0, 2026-11-09 (b.).
- `https://raw.githubusercontent.com/1Password/arboard/master/README.md` -
  settled: X11-default backend, wayland-data-control feature, selection
  ownership rules (c.).
- `https://crates.io/api/v1/crates/arboard` - settled: 3.7.0, 2026-10-15 (c.).
- `https://raw.githubusercontent.com/wmww/gtk4-layer-shell/main/README.md` -
  settled: layer-shell supported on wlroots/Smithay/Mir/KDE, not GNOME/X11;
  crate pointer (d.).
- `https://crates.io/api/v1/crates/gtk4-layer-shell` - settled: 0.9.0,
  2026-11-21 (d.).
- `https://crates.io/api/v1/crates/wl-clipboard-rs` - settled: 0.9.5,
  2026-10-26, Wayland clipboard summary (c.).
- `https://crates.io/api/v1/crates/smithay-clipboard` - settled: 0.7.3,
  2025-11-02 (c.).
- `https://crates.io/api/v1/crates/tray-icon` - settled: 0.27.0, 2026-11-25 (e.).
- `https://docs.rs/tray-icon/latest/tray_icon/index.html` - settled:
  AppIndicator backend + SNI status mentions (e.).
- `https://docs.rs/gtk4/latest/gtk4/prelude/trait.WindowExt.html` - unsettled:
  method list loads, move description never extracted (multiple greps).
- `https://docs.rs/gtk4/latest/gtk4/struct.Window.html` - partial: `move_`
  token present; prose unextractable (d.).
- `https://docs.rs/gtk4/latest/gtk4/struct.GdkClipboard.html` - unsettled: no
  extractable text.
