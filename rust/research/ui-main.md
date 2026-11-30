# UI inventory: main translation window and quick-translate overlay

Baseline: branch `rn/ui-main`, HEAD `c37fa58`. Every claim below cites `path:line` in code read during this run. Strings in backticks are verbatim from the code. Vue renders whitespace in text nodes by collapsing newlines to single spaces; quoted template copy is given as it renders.

Scope: `app/pages/index.vue` (main window) and `app/pages/overlay.vue` (quick-translate overlay), plus the main-process behavior those pages depend on (quick-translate delivery, close flow, provider switch handler, orchestrator cancel).

Reading order note: the main window is `index.vue`. It is wrapped in `<UApp>` (`app/pages/index.vue:140`), which is what makes toasts from `useHandleError` visible (`app/composables/useHandleError.ts:13-19`).

---

## 1. Screen regions and controls

### 1.1 Top bar (`app/components/TopBar.vue`, composed into `app/pages/index.vue:142-153`)

Layout left to right: provider selector, source language selector, swap button, target language selector (all via `ProviderLanguageControls.vue`, `app/components/ProviderLanguageControls.vue:17-35`), then right-aligned nav menu (History, Documents, Settings) and a color-mode button (`app/components/TopBar.vue:51-56`).

| Control | Role | Accessible name / label (verbatim) | Enabled when | Disabled when (reason) | Calls (through useApi → IPC) |
|---|---|---|---|---|---|
| Provider selector | select (`USelect`, `app/components/ProviderSelector.vue:37-44`) | `aria-label="Translation provider"` (`ProviderSelector.vue:41`), placeholder `Select provider` (`ProviderSelector.vue:40`), selected value = active provider `displayName` or `''` (`ProviderSelector.vue:21-25`) | always rendered; items = enabled providers' displayNames (`index.vue:143`, `providers.ts:44-45`) | no provider configured: no items, value empty | choosing an item → emit `switch` → `useTranslation().switchProvider` → `api.providers.switch({ providerId })` → channel `provider:switch` (`useTranslation.ts:173`; `electron/ipc/channels.ts:59,155-167`) |
| Source language selector | select-menu (`USelectMenu`, `app/components/LanguageSelector.vue:142-158`) | `aria-label="Source language"` (`ProviderLanguageControls.vue:25` → `LanguageSelector.vue:147`), placeholder `Auto Detect` (`LanguageSelector.vue:99-105`) | languages present | `languages.length === 0`: `:disabled="isEmpty"` and tooltip/title `Active provider returned no languages - pick another provider in Settings`, placeholder `Provider has no languages` (`LanguageSelector.vue:99-119,138-148`) | pick → emit `source-change` → `changeSource` (no IPC) → `persistSelection()` → `api.settings.update({ app: { activeProvider: snapshot } })` → `settings:update` + triggers `scheduleTranslate` (`index.vue:96-99`, `useLanguagePair.ts:52-55`, `useSelectionPersistence.ts:13-23`) |
| Swap button | button (`UButton`, `TopBar.vue:41-48`) | `aria-label="Swap languages"` (`TopBar.vue:45`); text-less icon button | `sourceSelection.mode === 'explicit'` | `sourceSelection.mode === 'auto'` → `:disabled` (`TopBar.vue:16-18`); no tooltip, no reason text exists | click → `swapLanguages` (index.vue:106-129) + `persistSelection` (settings:update activeProvider) + `scheduleTranslate` |
| Target language selector | select-menu | `aria-label="Target language"` (`ProviderLanguageControls.vue:33`), placeholder `Select language` when empty-selection (`LanguageSelector.vue:104`) | languages present | same empty-catalog disabled state + tooltip as source | pick → `onTargetLanguageChange` → `changeTarget` → `api.settings.update({ app: { targetHistory: next } })` (`useLanguagePair.ts:57-63`) then `persistSelection()` (activeProvider) then `scheduleTranslate` (`index.vue:101-104`) |
| History link | nav link | `History`, icon `i-fluent-history-24-regular`, to `/history` (`TopBar.vue:21`) | always | never | route change (out of scope screen) |
| Documents link | nav link | `Documents`, to `/documents` (`TopBar.vue:22`) | always | never | route change |
| Settings link | nav link | `Settings`, to `/settings` (`TopBar.vue:23`) | always | never | route change |
| Color-mode button | toggle button (`UColorModeButton`, `TopBar.vue:56`) | label not defined in app code - provided by Nuxt UI library default (dependency, not verifiable in repo) | always | never | theme preference (library-managed) |

Language selector list rules (`LanguageSelector.vue`):
- Source list = catalog languages with `supportsSource === true`; target list = `supportsTarget === true` (`providers.ts:40-41`).
- Item label = `language.name`, value = `language.code` (`LanguageSelector.vue:36-42`).
- Source list has a pinned first item `Auto Detect` with sentinel value `__auto__` (`LanguageSelector.vue:17-18,30-34,44-50`); selecting it emits model `null` → store selection `{ mode: 'auto' }` (`LanguageSelector.vue:121-129`, `useLanguagePair.ts:52-55` via `applySourceChange` `shared/translation/language-pair.ts:14-19`).
- Search box: placeholder `Search languages...`; disabled entirely (search input `false`) when the catalog is empty (`LanguageSelector.vue:113-119`). Filtering is case-insensitive substring on name or code; while filtering, the list is prefixed with `Auto Detect` (source only) then the currently-selected item (`LanguageSelector.vue:60-89`).

### 1.2 Input pane (left column, `app/pages/index.vue:159-166`, `TranslationInput.vue`)

Rendered only when at least one enabled provider exists: `hasConfiguredProvider = activeDescriptors.length > 0` (`index.vue:83-85,156,177`).

| Control | Role | Accessible name (verbatim) | Behavior |
|---|---|---|---|
| Source textarea | multiline text input (`UTextarea`, `TranslationInput.vue:27-37`) | `aria-label="Source text"` (`:32`) | placeholder `Type or paste text here...` when enabled; `Configure a provider to translate` when disabled (`:17-19`). `disabled` AND `readonly` when `!providersStore.canTranslate` (`:29-31`, `index.vue:87-89,162`; `providers.ts:46-47`). Whole pane gets `opacity-60` class when disabled (`:23-26`). `autofocus` attribute on launch (`:33`). |
| Character counter | static text | `{{ charCount }} characters` (`:39`), e.g. `5 characters`; counts untrimmed `model.value.length` (`:16`) | updates as you type |
| Clear button | button | text `Clear`, `aria-label="Clear input"` (`:40-48`) | visible only when input text is non-empty AND not disabled (`:41`). Click → `clearInput` (`useTranslation.ts:139-146`): clears source, translation, detected language, error, errorDetail; cancels the pending debounced call; calls `api.translation.cancel()` → channel `translation:cancel` (`:127-137`). |

Every keystroke → `onSourceInput` (`index.vue:91-94`) → store `sourceText` + `scheduleTranslate()` (debounced, section 3).

What it calls on translate: `api.translation.translate({ text, source, targetLanguage })` → channel `translation:translate`, request type `TranslationInput` = `{ text: string; source: SourceLanguageSelection; targetLanguage: string; format?: 'text'; timeoutMs?: number }` (`useTranslation.ts:49-53`; `shared/types/translation.ts:12-18`; `electron/ipc/channels.ts:66,218-221`). `targetLanguage` is `providersStore.targetLanguage ?? 'en'` (`useTranslation.ts:52`) - the fallback literal `'en'` is in code (brief corrections, section 9).

### 1.3 Output pane (right column, `app/pages/index.vue:167-175`, `TranslationOutput.vue`)

| Control | Role | Accessible name (verbatim) | Conditions |
|---|---|---|---|
| Output textarea | read-only multiline text (`:42-51`) | `aria-label="Translated text"` (`:47`) | `readonly` always; `disabled` + placeholder `Configure a provider to translate` when input disabled (`:21-23,43-46`); value = `translationStore.translatedText` |
| Loading spinner | icon overlay `i-fluent-arrow-sync-24-regular` (`:52-60`) | none | shown while `loading` |
| Provider badge | static text | `providersStore.activeProviderId` - the raw id string, e.g. `libretranslate`, `google` (`index.vue:170`; `electron/providers/google/descriptor.ts:16`, `electron/providers/libretranslate/descriptor.ts:16`) | shown when provider non-null (`:63-65`) |
| Copy button | button | text `Copy` → `Copied` for 2000 ms (`copiedDuring: 2000`); `aria-label="Copy translation"` → `Translation copied` while copied; icon `i-fluent-copy-24-regular` → `i-fluent-checkmark-24-regular` (`:19,25-28,66-75`) | visible only when `text.length > 0 && !disabled` (`:67`). Click copies `text` to clipboard (renderer-side, `useClipboard`); also emits `copy`, which `index.vue` wires to `noopCopy` - an empty function (`index.vue:135,173`). No IPC. |

The spec's Output Pane "replace input with output button" and "last translated timestamp" (`docs/opentranslate-desktop-spec.md:210-211`) are not implemented here; swap lives in the top bar. See section 9.

### 1.4 Empty provider state (`app/components/EmptyProviderState.vue`, shown at `index.vue:177` instead of both panes)

Shown when no provider is enabled (`index.vue:83-85,156`). Top bar still renders with empty catalogs, so both language selectors show the disabled state from 1.1.

| Element | Verbatim copy |
|---|---|
| Heading | `Configure a provider to start translating` (`:9`) |
| Body | `OpenTranslate Desktop needs a configured translation provider before it can translate text. Open Settings to enable Google Cloud Translation or LibreTranslate.` (`:11-15`) |
| Button | text `Open Settings`, `aria-label="Open provider settings"`, routes to `/settings` (`:16-22`) |

At startup this state shows for the moment before `providers:list` resolves, because the store starts with empty descriptors (`providers.ts:27`, `useProviderCatalog.ts:14-35`).

### 1.5 Provider error banner (`app/components/ProviderErrorBanner.vue`, `index.vue:179-182`)

Shown only when `providersStore.error` is non-null. That error is set by provider switching, never by text translation (translation errors go to the status bar).

| Element | Verbatim |
|---|---|
| Error text | `{{ error }}` in a `pre` block with warning icon `i-fluent-warning-24-regular` (`:20-24`) |
| Dismiss button | text `Dismiss`, `aria-label="Dismiss error"` (`:25-32`); click sets `providersStore.error = null` (`index.vue:131-133`), no IPC |

Two sources of the banner text:
1. Switch succeeded but the provider connection failed: main returns `error` = the raw thrown message string (handlers catch keeps `err.message` verbatim, `electron/services/translation/handlers.ts:117-122`); renderer stores it as-is (`useTranslation.ts:191-193`).
2. The switch call itself rejected (e.g. unknown provider id → main throws `unknown provider "<id>"`, `handlers.ts:74-79`): renderer stores `formatErrorMessage(err).short` (`useTranslation.ts:203-207`; see 2.3 for category copy). In this path it also clears `capabilities` and `languages` (`:205-206`).

While a failed switch left `capabilities = null` or `textTranslation !== true`, `canTranslate` is false (`providers.ts:46-47`), so both panes render disabled with placeholder `Configure a provider to translate` and the swap button state is unchanged (mode-based).

### 1.6 Status bar (`app/components/StatusBar.vue`, `index.vue:184-189`)

| Element | Verbatim | Conditions |
|---|---|---|
| Spinner icon | `i-fluent-arrow-sync-24-regular`, no label (`:35-39`) | `loading = translationStore.loading || providersStore.loading` (`index.vue:185`) |
| Error summary | `{{ error }}` (`:40-45`) = `translationStore.error` | shown when translation errored |
| Show/hide details button | text `Show details` / `Hide details`; `aria-label="Show error details"` / `Hide error details`; `aria-expanded` boolean (`:46-56`) | only when error AND errorDetail present |
| Retry button | text `Retry`, `aria-label="Retry translation"` (`:57-65`) | shown when error present; click → `scheduleTranslate` (debounced re-run, `index.vue:188`) |
| Ready label | text `Ready` (`:66-71`) | shown when `!loading && !error` |
| Details panel | `pre` with `aria-label="Full error detail"` = raw stripped message (`:73-80`); copy button text `Copy`/`Copied`, `aria-label="Copy error detail"`, 2000 ms copied window (`:19,82-90`) | opened only while error + detail + toggled open |

Copy in details/errors: spec §15 rule 2 says raw details are collapsed by default (`docs/opentranslate-desktop-spec.md:538`) - this panel is the collapsed raw detail.

### 1.7 Close dialog (`app/components/ConfirmCloseDialog.vue`, `index.vue:191-194`)

The renderer only shows this dialog when main sends event `window:close-request` (`index.vue:48-52`; preload `electron/preload/index.ts:152-161`). Main sends it when the window close button is pressed AND the tray is active AND `closeBehavior === 'ask'` (default `'ask'`, `shared/schemas/settings.ts:92`); `hide` hides without asking, `quit` quits, and no tray skips the whole gate (`electron/main/main-window-close.ts:29-58`).

Dialog content (`ConfirmCloseDialog.vue`):

| Element | Verbatim |
|---|---|
| Modal title | `Hide to tray or quit?` (`:60`) |
| Body | `OpenTranslate keeps a system-tray icon for quick access. Closing the window can either keep the app running in the tray or quit entirely.` (`:66-70`) |
| Checkbox | label `Remember this choice`, default unchecked (`:15,71-74`) |
| Hide button | text `Hide to tray`, `aria-label="Hide window to tray"` (`:79-86`) |
| Quit button | text `Quit`, `aria-label="Quit OpenTranslate"`, error color (`:87-94`) |

Choice handling (`index.vue:66-75`; `electron/main/index.ts:181-210`):
- Button click: `remember && choice !== 'cancel'` → `api.settings.update({ app: { closeBehavior: choice } })` (channel `settings:update`) BEFORE `api.window.respondClose({ choice, remember })` (event `window:close-response`, `ipcRenderer.send`).
- Main on response: `quit` → app quit; `cancel` → do nothing (window stays visible); otherwise → `window.hide()` (`electron/main/index.ts:188-207`).
- Esc or backdrop dismissal (no button click) emits `{ choice: 'cancel', remember: false }` and does not persist (`ConfirmCloseDialog.vue:34-54`). The comment at `ConfirmCloseDialog.vue:48-49` is a WHY note in the source; the behavior is cancel.

### 1.8 Quick-translate delivery into the main window (current implementation)

Global shortcut default accelerator constant: `'CommandOrControl+C+C'` (`shared/shortcuts/quick-translate.ts:51`; spec says macOS `Command + C + C`, Linux/Windows `Ctrl + C + C`, `docs/opentranslate-desktop-spec.md:238-242`). Behavior in main: chord detected → wait `CLIPBOARD_READ_DELAY_MS` → read clipboard → trim → if non-empty, focus + show the MAIN window and send event `quick-translate:text` (`electron/main/quick-translate-controller.ts:40,66-94`; `electron/main/index.ts:86-95`). The renderer receives it and sets the input, then schedules translation: `translationStore.sourceText = text; scheduleTranslate()` (`index.vue:36-46`; preload listener `electron/preload/index.ts:146-150`).

Tray menu "quick translate" entry invokes the same `forwardClipboardText` (`electron/main/index.ts:119-127`; tray label strings live in the tray service, out of this document's window scope).

Clipboard is read only after the chord (`forwardClipboardText` is the sole reader path here; spec §10.2 rule 3, `docs/opentranslate-desktop-spec.md:248`).

### 1.9 Overlay page (`app/pages/overlay.vue`)

As written, the page is self-contained and does no translation:

| Element | Verbatim / behavior |
|---|---|
| Header left | `{{ detectedLanguage }}` or `Auto` when null, then ` → ` + `{{ targetLanguage }}` (`:54-58`). All three refs start empty/null and are NEVER assigned (`:7-11`), so the header statically renders `Auto → ` (target empty). |
| Header right | `{{ provider }}` (`:59`) - provider ref starts `''` and is never assigned. |
| Content | while `loading` (initial value `true` `:12`) a spinner icon `i-fluent-arrow-sync-24-regular` (`:63-72`); `onMounted` immediately sets `loading = false` (`:42-44`); since `error` is never assigned, the page renders `{{ translatedText }}` which is always `''` (`:79-84`). |
| Copy button | text `Copy`, `aria-label="Copy translation"`, `:disabled="!translatedText"` - disabled forever since translated text is always empty (`:92-100`). Copies `''` when enabled (never in practice). |
| Open Full button | text `Open Full`, `aria-label="Open in full application"` (`:101-108`) → `api.quickTranslate.openFull()` → invoke `quick-translate:open-full` (`:23-29`). That channel is NOT in the preload allowlist (`electron/preload/index.ts:50,141-145`; registry `electron/ipc/channels.ts:55-81`) and has no `ipcMain` handler (no `open-full` registration anywhere in `electron/`). The invoke rejects with `preload: channel "quick-translate:open-full" is not registered` as an unhandled promise rejection; the sync `try/catch` at `:24-28` cannot catch it. |
| Close button | text `Close`, `aria-label="Close overlay"` (`:109-116`) → `api.quickTranslate.close()` → same unregistered-channel failure; `window.close()` fallback also does not run because the throw is async (`:31-38`). |
| Esc key | `onKeyStroke('Escape', closeOverlay)` (`:40`) - same broken close path. |
| Window chrome | the page itself sets nothing; a 480x320 frameless always-on-top option factory exists (`electron/main/overlay-window.ts:14-38`) but NOTHING in the main process calls it - the only other reference is its unit test (`tests/unit/electron/overlay-window.test.ts:4`). The overlay window is never created in the current app. |

See section 9 for the spec/code divergence this creates.

---

## 2. States and copy

### 2.1 Startup / loading

- Status area shows `Ready` while stores settle, spinner while `translationStore.loading || providersStore.loading` (`index.vue:184-189`, `StatusBar.vue:35-71`).
- `providersStore.loading` is true only inside `switchProvider` around the `provider:switch` call (`useTranslation.ts:166,209`), so the boot hydration (which ends in a switch) shows the spinner during provider language load.
- Boot order (onMounted): register quick-translate listener, register close listener, then `hydrateProviderSession`: `providers:list` + `settings:get` in parallel (`useProviderCatalog.ts:16-22`), a second `settings:get` to restore app settings + saved selection (`useSelectionPersistence.ts:25-33`; called via `useProviderSession.ts:12-24`), then bootstrap: if the restored provider id is a known descriptor switch to it, else switch to the FIRST enabled descriptor; with no enabled provider, do nothing (`useProviderBootstrap.ts:9-26`).
- During the failed/hydrating window, input shows placeholder `Configure a provider to translate` (disabled) or the whole pane area is replaced by the empty-provider state (1.4).

### 2.2 Empty

- Empty/whitespace-only input: no request; the debounced run itself clears output, error, detail and returns (`useTranslation.ts:34-42`; spec §10.1 rules 4-5, `docs/opentranslate-desktop-spec.md:226-227`). Note the request, when made, sends the UNTRIMMED text (`useTranslation.ts:50`).
- Empty translation result never blanks a previous output by itself: `result` null (abandoned/cancelled request) leaves state untouched (`useTranslation.ts:55-61`; orchestrator returns `null` for superseded/aborted calls, `electron/services/translation/orchestrator.ts:50-62`).

### 2.3 Error states (all verbatim from `shared/errors/format.ts`)

Status-bar `error` for text translation = `formatErrorMessage(err).short`; `errorDetail` = the raw message stripped of the IPC wrapper (`useTranslation.ts:62-66`, `format.ts:79-103`). `short` = friendly sentence + optional provider hint (hint is text after ` ` appended after a space, `format.ts:95-96` + `HINT_RE` `format.ts:47`). Friendly sentences (`format.ts:5-26`):

| Category id | Status-bar friendly text | Banner/label text (`format.ts:28-41`) |
|---|---|---|
| `network_unavailable` | `No network connection. Check your internet and try again.` | `Network unavailable` |
| `endpoint_unreachable` | `Could not reach the translation provider. Check the endpoint URL in Settings.` | `Endpoint unreachable` |
| `tls_error` | `TLS certificate problem with the provider. Verify the certificate or enable self-signed TLS for this provider.` | `TLS certificate error` |
| `authentication_failure` | `Provider rejected the credentials. Check Settings → Providers.` | `Authentication failed` |
| `unsupported_language` | `The selected language is not supported by this provider.` | `Unsupported language` |
| `unsupported_document_type` | `This file type is not supported for translation.` | `Unsupported document type` |
| `quota_exceeded` | `Translation quota exceeded for this provider.` | `Quota exceeded` |
| `rate_limited` | `Provider rate-limited the request. Wait a moment and retry.` | `Rate limited` |
| `invalid_provider_response` | `Provider returned an unexpected response.` | `Invalid provider response` |
| `internal_app_error` | `Something went wrong. See details for the underlying error.` | `Internal app error` |
| unknown | `Something went wrong. See details for the underlying error.` (same as internal) | `Unknown error` (`format.ts:41,91-93`) |

Failed text translation does NOT clear the previous `translatedText` (no assignment on the catch path, `useTranslation.ts:62-68`) - spec §15 rule 3.

A failed request never blocks a later one: each new translate cancels the previous in-flight (orchestrator `cancel()` then a sequence number guards results, `orchestrator.ts:33-69`). Cancel from the renderer: `translation:cancel` + debounce cancel (1.2 Clear; also `switchProvider` cancels the debounce first, `useTranslation.ts:162-164`).

### 2.4 Success

- Output textarea value = `result.translatedText`; provider badge shows the raw provider id; a `history:add` fires with `{ sourceText, translatedText, sourceLanguageCode, targetLanguageCode, provider }` where `sourceLanguageCode` = detected ?? explicit code ?? `'auto'`, `targetLanguageCode` = target ?? `'en'`, `provider` = active id ?? `'unknown'` (`useTranslation.ts:55-61,105-120`; payload shape `electron/ipc/channels.ts:280-286`). The renderer always adds; enablement gating of history is a main-process concern outside this window's UI.

### 2.5 Toasts (Nuxt UI via `useHandleError`)

Every surfaced catch becomes a toast: title `Error`, description = `err.message` if an Error else `String(err)`, color `error` (`useHandleError.ts:13-19`). Toasts appear for: settings persistence failures (`useSelectionPersistence.ts:17-22`, `useLanguagePair.ts:45-49`), `history:add` failures (`useTranslation.ts:119`), translation cancel failures (`useTranslation.ts:133-136`), close-behavior persistence failure (`index.vue:61-63`), catalog/settings load failure (`useProviderCatalog.ts:32-34`, `useSelectionPersistence.ts:30-32`).

Native OS dialogs (not toasts, outside the app window - see dependencies): quick-translate registration warnings and the macOS accessibility prompt, copy verbatim in `electron/main/quick-translate-messages.ts:21-47` - titles `Quick Translate unavailable`, `Quick Translate shortcut not applied`, `Accessibility permission required`; messages `Quick translate shortcut could not be registered`, `The new quick-translate shortcut could not be registered`, `Enable the quick translate shortcut`; detail texts at `:25-44`; buttons `Open System Settings` / `Later` (`:44-45`), OK for warnings (`electron/main/index.ts:101-107`).

---

## 3. Timing constants

| Constant | Value | path:line |
|---|---|---|
| Default debounce | `350` | `shared/schemas/settings.ts:88` (`debounceMs: 350`) |
| Debounce schema clamp | min `0`, max `5_000` | `shared/schemas/settings.ts:73` |
| Debounce actually used | the number `settingsStore.app.debounceMs` evaluated when `useTranslation()` is called in page setup: `useDebounceFn(executeTranslate, settingsStore.app.debounceMs)` | `useTranslation.ts:122-125`, called at `app/pages/index.vue:22-27`. Setup runs before `onMounted` hydration replaces the store object (`index.vue:77-81`; `useSelectionPersistence.ts:27-29`), so on a cold start the live window always debounces at the default 350 even if settings persist another value; the value applies when the page is re-entered (remount) after hydration. |
| Clipboard read delay after chord | `100` | `electron/main/quick-translate-controller.ts:40` (`CLIPBOARD_READ_DELAY_MS`) |
| Chord detection window | `500` | `electron/main/quick-translate-controller.ts:41` (`CHORD_WINDOW_MS`) |
| "Copied" button label window (output + status detail) | `2000` | `TranslationOutput.vue:19`, `StatusBar.vue:19` (`copiedDuring: 2000`) |

---

## 4. Persistence and selection reconcile

### 4.1 What is remembered (all under `settings:update` patch `{ app: ... }`, file `settings.json` in userData, `electron/services/settings/store.ts:20`)

| Settings key | Written from | Content |
|---|---|---|
| `app.activeProvider` | `persistSelection()` on: source change, target change, swap, provider switch, auto-switch (`index.vue:127`, `useLanguagePair.ts:54,62`, `useTranslation.ts:101,195`) | `{ providerId, sourceSelection: { mode:'auto' } or { mode:'explicit', code }, targetLanguage }` (`providers.ts:48-54`, `shared/types/settings.ts:19-23`) |
| `app.targetHistory` | every explicit target change (deduped, newest first, max `TARGET_HISTORY_MAX = 5`, `useLanguagePair.ts:32-50`; `shared/types/settings.ts:25`; schema also dedups+caps at load, `shared/schemas/settings.ts:51-67`) | `string[]` |
| `app.closeBehavior` | close dialog with "Remember this choice" checked (`index.vue:54-64`) | `'ask' \| 'hide' \| 'quit'` |
| `app.debounceMs` | settings page only; read at page setup (section 3) | number |

Not persisted: source text, translated text, detected language, status-bar error, provider-error banner, the details-open state (`translation.ts:5-13` store is memory-only).

### 4.2 Restore at startup

`settings:get` → `settingsStore.app = result.app`; `providersStore.hydrateFromSelection(result.app.activeProvider)` (`useSelectionPersistence.ts:25-33`). The saved provider id is dropped to `null` if not among current descriptors (`providers.ts:57-65`). Bootstrap then switches: restored+known id wins, else the first enabled descriptor (`useProviderBootstrap.ts:9-26`).

### 4.3 Reconcile on provider switch (`useTranslation.switchProvider`, `useTranslation.ts:161-211`)

1. Cancel pending debounced translation.
2. `provider:switch` returns `{ languages, capabilities, selection, error }` (`electron/ipc/channels.ts:159-167`); the main-process `selection` is `revalidateSelection(main-side current, languages)`: explicit source no longer supported → `{ mode: 'auto' }`; target no longer supported → first target-capable language code, else `null` (`electron/services/language-catalog/catalog.ts:41-71`).
3. Renderer keeps the previous choice when still supported against the new catalog, otherwise falls back to main's `selection`: `reconcileSource` (explicit + `supportsSource` check), `reconcileTarget` (target + `supportsTarget` check) (`useSelectionReconcile.ts:4-34`, used at `useTranslation.ts:178-188`).
4. If reconcile yields `null` target, auto-pick the first language with `supportsTarget` (`pickFirstSupportedTarget`, `useTranslation.ts:148-159,189`).
5. Persist the reconciled selection; re-translate only if `canTranslate` and the input is non-blank (`useTranslation.ts:195-202`).
6. Switch failure: capabilities `null`, languages `[]`, banner error (1.5).

### 4.4 Auto-switch of the target (`maybeAutoSwitchTarget`)

After a successful translation, when: detected source `!== null`, the source selection is still `auto`, a target is set, and the detected language equals the current target - pick the first entry from `app.targetHistory` that differs from both the detected code and the current target; set it, persist, and re-translate (`useTranslation.ts:71-103`, `useSelectionReconcile.ts:36-51`). No candidate → target unchanged.

### 4.5 Conflict rules inside the pair (language-pair module)

- Pick source = current target (explicit): source becomes the pick, target becomes the previous explicit source code or `null` if source was auto (`shared/translation/language-pair.ts:20-43`).
- Pick target = current source (explicit): target becomes the pick, source becomes the old target if set, else `{ mode: 'auto' }` (`shared/translation/language-pair.ts:57-77`).
- Picking `Auto Detect` on source: `{ mode: 'auto' }`, target untouched (`:14-18`). Picking a "null" target is impossible in the target selector UI (no null item exists; the target list never contains Auto Detect).

---

## 5. Keyboard and focus

- Main window: the ONLY explicit focus control is `autofocus` on the Source text textarea (`TranslationInput.vue:33`; spec §10.1 "keyboard focus on launch", `docs/opentranslate-desktop-spec.md:204`). No renderer key shortcuts are bound on the main window (`git grep` for `onKeyStroke|useKeyStroke|keydown` over `app/` shows none in the main-window tree). Tab order = DOM order: top-bar controls (provider, source, swap, target, nav links, theme), source textarea, Clear, output Copy, provider banner Dismiss (when present), status-bar Show details / Retry (when present).
- Overlay page: `Esc` → `closeOverlay` (`overlay.vue:40`), which currently fails as described (1.9).
- Close dialog: `Esc` / backdrop dismiss = choice `cancel` (`ConfirmCloseDialog.vue:34-54`).
- Global (OS-level): the quick-translate chord `CommandOrControl+C+C` by default (`shared/shortcuts/quick-translate.ts:51`); the first `C` press must pass through untouched (passive observation, spec §10.2 rule 2 `docs/opentranslate-desktop-spec.md:247`); second `C` within 500 ms completes the chord, clipboard read after 100 ms (section 3).
- Settings defaults also define an "open main" shortcut `CommandOrControl+Shift+T` (`shared/schemas/settings.ts:95`); registration happens in main (`electron/main/ipc-setup.ts:152-155` applies it live), outside this window's renderer code.

---

## 6. Layer-3 scenarios (accessibility-observable)

All: fake provider, no real network. Names refer to accessible names / visible text above. Spec sections: §10.1 = `docs/opentranslate-desktop-spec.md:184-235`, §10.2 = `:236-266`, §13 = `:446-499`, §15 = `:518-542`, §18 = `:560-569`.

1. §10.1 Given no enabled provider, When the app opens, Then no `Source text` element exists and heading `Configure a provider to start translating` and button `Open provider settings` are visible.
2. §10.1 §18 Given an enabled fake LibreTranslate, When the app finishes loading, Then `Translation provider` has value `LibreTranslate`, `Source language` has value `Auto Detect`, `Target language` shows placeholder `Select language`, and the focused element is `Source text`.
3. §10.1 Given a translated result showing, When the user types into `Source text`, Then `Translated text` keeps the stale value during the debounce window and ends as the fake translation of the final text.
4. §10.1 Given `Source text` value `"  "` (whitespace only), When the user waits past the debounce, Then `Translated text` stays empty and the fake provider records zero translate requests.
5. §10.1 Given `Source text` value `Hello`, When the user looks below the input, Then counter text matches `N characters` where N = 5, and button `Clear input` is visible.
6. §10.1 Given text and a translation, When the user activates `Clear input`, Then `Source text` is empty, `Translated text` is empty, `Clear input` no longer exists, and the status area shows `Ready` (no error).
7. §10.1 Given source `Auto Detect`, When the user reads the swap button, Then the element with accessible name `Swap languages` is disabled; no reason text is exposed.
8. §10.1 Given source set to explicit `English` and target `German`, When the user activates `Swap languages`, Then `Source language` shows `German`, `Target language` shows `English`, `Source text` now contains the previous `Translated text` value, and a new translation lands in `Translated text`.
9. §10.1 Given source auto-detect and a translation whose detected language equals the current target, When the result arrives, Then `Target language` switches to the most recent target-history entry that differs from the detected language, and a fresh translation appears.
10. §10.1 Given source `Auto Detect`, When the user opens `Source language`, Then the first item is `Auto Detect` and selecting it returns the control to value `Auto Detect`.
11. §10.1 Given explicit source and target equal to `Spanish`, When the user sets `Source language` to `Spanish`, Then `Target language` becomes the previous explicit source (no two identical explicit codes).
12. §13.1 Given the `Target language` list open with search box `Search languages...`, When the user types `fr`, Then items matching name or code contain French entries and codes matching `fr`; when the search box is cleared, the full list returns.
13. §10.1 Given the active provider returns zero languages, When the user reads both selectors, Then `Source language` and `Target language` are disabled, show `Provider has no languages`, and expose title text `Active provider returned no languages - pick another provider in Settings`.
14. §10.1 Given one enabled provider, When the user opens `Translation provider`, Then the items are exactly the enabled providers' display names (`Google Cloud Translation` / `LibreTranslate` for stock descriptors).
15. §10.1 Given provider A active with non-empty input, When the user selects provider B whose catalog loads, Then `Translated text` is replaced only by a result from B (the pending A request is abandoned) and the status spinner clears to `Ready`.
16. §15 Given the user selects provider B whose endpoint is unreachable, When the switch completes, Then the banner shows `Could not reach the translation provider. Check the endpoint URL in Settings.` or the raw main error message, button `Dismiss error` is present, and `Source text` is disabled with placeholder `Configure a provider to translate`.
17. §15 Given the banner from 16, When the user activates `Dismiss error`, Then the banner disappears while `Source text` stays disabled (capabilities still false).
18. §15 Given a failed translate (fake 429), When the error surfaces, Then the status area shows `Provider rate-limited the request. Wait a moment and retry.`, buttons `Retry translation` and `Show error details` are present, and `Ready` is absent.
19. §15 §18 Given 18, When the user activates `Show details`, Then an element named `Full error detail` with the raw message becomes visible, the toggle now reads `Hide details` with `aria-expanded=true`, and button `Copy error detail` is present.
20. §15 Given a previous successful `Translated text`, When a subsequent request fails, Then `Translated text` still holds the previous translation.
21. §13 Given `Translated text` non-empty, When the user activates `Copy translation`, Then the label becomes `Copied` with accessible name `Translation copied` for about 2 seconds, then reverts to `Copy`.
22. §15 Given the fake provider fails `history:add`, When a translation succeeds, Then a toast titled `Error` with the raw failure text as description is visible and `Translated text` still updated.
23. §15 §18 Given 18, When the user activates `Retry` while the fake endpoint is fixed, Then the status returns to `Ready`, error text disappears, and `Translated text` updates.
24. §10.1 §18 Given text typed and focus lost, When the user tabs from the top bar, Then focus order is provider → `Source language` → `Swap languages` → `Target language` → nav links → theme toggle → `Source text` → `Clear input` → `Translated text` → copy (skipping controls not rendered in the current state).
25. §10.1 Given a restart after an explicit pair `French → German` on provider B, When the app reopens, Then `Translation provider` shows B's display name, `Source language` shows `French`, `Target language` shows `German`, and `Source text` is empty (text never persists).
26. §10.1 Given the saved provider id no longer exists in the registry, When the app opens, Then the first enabled provider is selected and the pair reconciles to what its catalog supports (unsupported explicit source → `Auto Detect`).
27. §10.1 §18 Given `closeBehavior` default and the window close control activated, When main sends the request, Then a dialog named by title `Hide to tray or quit?` appears with checkbox `Remember this choice`, buttons `Hide window to tray` and `Quit OpenTranslate`.
28. §18 Given 27, When the user presses Esc, Then the dialog closes and the window stays visible (cancel path; no settings write).
29. §13 Given 27, When the user checks `Remember this choice` and activates `Hide window to tray`, Then the window hides with the app still running, and a second close attempt no longer shows the dialog.
30. §10.2 Given clipboard holds `Bonjour`, When the user performs the C+C chord, Then the main window gains focus, `Source text` contains `Bonjour`, and after the debounce `Translated text` shows the fake translation.
31. §10.2 Given the clipboard text is only whitespace, When the user performs the C+C chord, Then `Source text` is unchanged (trimmed empty text sends nothing).
32. §10.2 Given a single copy keystroke, When the user presses the modifier plus `C` once, Then nothing beyond normal copy happens: `Source text` unchanged, and the source app's own copy still succeeds (keystroke not intercepted).
33. §10.2 Given `Source text` already filled, When the chord fires with new clipboard text `Hola`, Then `Source text` is replaced by `Hola` (last delivery wins, no append) and translation re-runs.
34. §18 Given the app at rest on the main window, When the user operates every visible control using only the keyboard, Then each action from scenarios 5-13 and 16-23 completes (no pointer-only control exists in the main window).

Overlay-page-specific accessibility scenarios are omitted: in the current Electron build no code path opens `/overlay` (1.9), so Playwright cannot reach it through the app. A native rebuild targeting spec §10.2 must add its own scenarios for detected language display, translated text, retry, and Esc-close per `docs/opentranslate-desktop-spec.md:249-257`.

---

## 7. External dependencies (named, not investigated)

- Electron window/tray chrome: system tray presence gates the close dialog (`electron/main/main-window-close.ts:38-40`); tray icon/menu are Electron `Tray`.
- macOS Accessibility permission gate for the global key observer (`electron/main/accessibility.ts:9-41`); `uiohook-napi` passive key observation (`electron/main/quick-translate-controller.ts:194-199`).
- Nuxt UI component internals (USelect/USelectMenu/UButton/UTextarea/UModal/UNavigationMenu/UColorModeButton) supply the concrete DOM roles, tooltip behavior, focus trapping, and the color-mode button's own label; the Rust UIs must reproduce the accessible names recorded above, not the Nuxt DOM.
- VueUse `useDebounceFn` / `useClipboard` / `onKeyStroke` semantics (clipboard via browser Clipboard API).
- OS clipboard, system dialogs (`dialog.showMessageBox`), route navigation to History/Documents/Settings (out-of-scope screens).

---

## 8. Verified against tests (behavior confirmation)

- Swap semantics: `tests/unit/app/pages/index-swap.test.ts` (codes exchange, output moves to input, no-op on auto, null-target case keeps source, sets target to old source).
- Status bar show/hide details, Ready, Retry: `tests/unit/app/components/StatusBar.test.ts`.
- LanguageSelector empty-state placeholder/disabled, Auto Detect pinning and search behavior: `tests/unit/app/components/LanguageSelector.test.ts:66-415`.
- Target history ordering/cap: `tests/unit/app/composables/useLanguagePair.test.ts:71-141`.
- Overlay window options exist only as a factory consumed by `tests/unit/electron/overlay-window.test.ts` (1.9).

---

## 9. Brief corrections (code wins)

1. Brief lists spec "518-542 (error UI rules)". Actual: §15 Error Handling starts at line 518; the "UI Rules" subsection is lines 535-541.
2. Brief calls `overlay.vue` the quick-translate overlay. Code: the overlay window is never opened (`createOverlayWindowOptions` defined at `electron/main/overlay-window.ts:14` and referenced only from its own unit test, `tests/unit/electron/overlay-window.test.ts:4`). The chord path delivers text into the MAIN window instead (`electron/main/index.ts:86-95`, `app/pages/index.vue:36-46`).
3. `overlay.vue` never calls `translation:translate` and never populates its refs (`app/pages/overlay.vue:7-12,19-44`); its footer buttons invoke preload channels absent from the allowlist and with no main handler (`electron/preload/index.ts:50,141-145` vs `electron/ipc/channels.ts:55-81`), so both reject as unhandled promise rejections. Spec §10.2 (detected language, translated text, retry action, Esc-close) is aspirational relative to this file.
4. Spec §10.1 Output Pane lists a "replace input with output button" and "last translated timestamp" (`docs/opentranslate-desktop-spec.md:210-211`); neither exists in the main window (only Copy + provider id badge).
5. Spec §10.1 rule 7 says target must always be explicitly selected; code sends `targetLanguage: 'en'` to `translation:translate` when no target is set (`useTranslation.ts:52`), so translation runs without an explicit target.
6. Spec §10.1 rule 2 says debounce is configurable; the live main window uses the number captured at page setup - the default `350` on cold start (`useTranslation.ts:122-125` + `app/pages/index.vue:22-27` vs `shared/schemas/settings.ts:88`), see section 3.
7. Brief says the output has an active provider "badge"; the text shown is the raw provider id (`libretranslate`, `google`), not the display name (`app/pages/index.vue:170`).
8. The swap button exposes no disabled-reason text (brief asks for verbatim reason where present; here none is present in code).
9. `TranslationOutput`'s `copy` emit is wired to an empty function `noopCopy` (`app/pages/index.vue:135,173`); the real copy happens inside the component.

---

## 10. Glossary

| Term | Meaning here |
|---|---|
| Main window | the Electron `BrowserWindow` running `app/pages/index.vue`: two-pane translator |
| Overlay | `app/pages/overlay.vue` - a frameless compact window per spec §10.2; orphaned in current code (1.9) |
| Quick translate | global C+C chord → clipboard → text into the main window (current implementation) |
| Chord | two-key-in-window gesture (modifier + `C`, then `C` within 500 ms) detected passively |
| Descriptor | provider registry entry with `id` and `displayName` (`electron/providers/google/descriptor.ts:16-17`) |
| Active descriptor | descriptor whose provider settings have `enabled === true` (`app/stores/providers.ts:44-45`) |
| canTranslate | active provider id set AND `capabilities.textTranslation === true` (`providers.ts:46-47`) |
| Source selection | `{ mode: 'auto' }` or `{ mode: 'explicit', code }` (`shared/types/translation.ts:5-10`) |
| Pair | current `{ source, target }` selection managed by `useLanguagePair` + `shared/translation/language-pair.ts` |
| Target history | newest-first deduped list of up to 5 explicit target codes (`app/types` via `shared/types/settings.ts:25`) |
| Reconcile | keeping previous language on provider switch only if the new catalog still supports it (`useSelectionReconcile.ts`) |
| Auto-switch | replacing the target with a history candidate when auto-detection says it is the source's own language (`useTranslation.ts:71-103`) |
| Debounce | trailing timer restarting on every input change before one `translation:translate` fires |
| Banner | provider-switch error strip with `Dismiss` (`ProviderErrorBanner.vue`) |
| Status bar | bottom strip: `Ready`, spinner, error summary, `Show details`, `Retry` (`StatusBar.vue`) |
| Details panel | collapsed-by-default raw error text with its own copy button (`StatusBar.vue:73-92`) |
| Safe handler | main wraps IPC handlers so rejections reach the renderer as messages, and preload prefixes `[channel] ` (stripped by `stripIpcWrapper`, `shared/errors/format.ts:57-59`) |
| Parity matrix | DECISIONS ADR-003 layer-3 scenario comparison (context for section 6) |
