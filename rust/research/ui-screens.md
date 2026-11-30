# UI screens - history, settings, documents

Behavior spec for rebuilding the three screens natively (SwiftUI, GTK4) and testing them through accessibility. Derived from the Electron/Nuxt implementation at HEAD c37fa58, branch `rn/ui-screens`. Every string is copied from the cited file; nothing is paraphrased.

## 0. Conventions

- Citations are `path:line`.
- Strings in backticks are verbatim, including their special characters: `→` (U+2192), `·` (U+00B7), `-` (U+2014 em dash), `…` (U+2026 ellipsis). The rewrite must reproduce these characters, not ASCII substitutes.
- Vue template text collapses source line breaks to single spaces. Where a source string spans template lines (reset dialog body, empty-provider body), the single-line rendered form is quoted.
- "Accessible name" = `aria-label` attribute; where none is set, the visible label or form-field label.
- `${...}` marks a runtime interpolation.
- IPC = Electron here; in the Rust port these map to the core API surface (rust/DECISIONS.md ADR-001: "The core's public API takes the place of the IPC channel registry").

## 1. Screen: History

Route `/history` (`app/pages/history.vue`).

### 1.1 Controls

| Control | Role | Visible label | Accessible name | Other | Source |
|---|---|---|---|---|---|
| Back button | button | `Translate` | `Back to translate` | navigates to `/` | app/pages/history.vue:42-49 |
| Page title | heading | `History` | - | h1 | app/pages/history.vue:50-52 |
| Clear all button | button | `Clear All` | `Clear all history` | only rendered when `historyStore.hasEntries` (entries.length > 0); red ghost | app/pages/history.vue:54-63, app/stores/history.ts:13 |
| Search input | textbox | - | `Search history` | placeholder `Search history...`; value bound to `historyStore.searchQuery` | app/pages/history.vue:66-72 |
| Entry card | group | per-entry, see 1.3 | - | one per entry | app/components/HistoryEntry.vue:22 |
| Open button | button | `Open` | `Reopen in editor` | per entry | app/components/HistoryEntry.vue:38-45 |
| Delete button | button | `Delete` | `Delete entry` | per entry, red ghost | app/components/HistoryEntry.vue:46-54 |

### 1.2 Behavior

- On mount: load entries (`app/pages/history.vue:17-19`). If `searchQuery.trim().length > 0` call search, else list (`app/composables/useHistory.ts:22-26`).
- Search: `SEARCH_DEBOUNCE_MS = 300` (`app/composables/useHistory.ts:5`). Each keystroke updates the store and schedules a debounced reload; the request fires 300 ms after typing stops. Whitespace-only query reloads the full list (`app/composables/useHistory.ts:22`).
- Delete: calls delete, then filters the row out of local state (`app/composables/useHistory.ts:36-43`). No confirmation.
- Clear all: calls clear, then empties local list (`app/composables/useHistory.ts:45-52`). No confirmation dialog and no confirmation copy exist (brief correction BC-1).
- Reopen into editor (`app/pages/history.vue:21-34`): sets editor source text = `entry.sourceText`, translated text = `entry.translatedText`; when `entry.sourceLanguageCode` is truthy sets source selection to `{ mode: 'explicit', code: entry.sourceLanguageCode }`; sets target = `entry.targetLanguageCode`; navigates to `/`. No IPC. Quirk (code wins): auto-detected entries are stored with `sourceLanguageCode` `'auto'` (`app/composables/useTranslation.ts:106-109`), so reopening one sets `mode: 'explicit', code: 'auto'`, which is not a real language code.
- Disable history: there is no control on this screen. The toggle lives in Settings > General > `Translation history` (section 3.2). A `history:toggle` channel exists in preload (`electron/preload/index.ts:118`) but no renderer code calls it (grep over `app/` finds no use).

### 1.3 Entry row rendering

Meta line: `${entry.sourceLanguageCode} → ${entry.targetLanguageCode} · ${entry.provider} · ${formatDate(entry.createdAt)}` (`app/components/HistoryEntry.vue:26-28`). `formatDate` = `new Date(iso).toLocaleString()` (`app/components/HistoryEntry.vue:16-18`) - OS-locale dependent (dependency DE-1). Then source text line and translated text line, both single-line truncated (class `truncate`; pixel detail, not observable via a11y) (`app/components/HistoryEntry.vue:30-35`).

Entry fields: `id, sourceText, translatedText, sourceLanguageCode, targetLanguageCode, provider, createdAt` (`shared/types/history.ts:5-13`).

### 1.4 States (mutually exclusive, in this order, `app/pages/history.vue:75-114`)

| State | Condition | Copy / visual |
|---|---|---|
| Loading | `historyStore.loading` | spinning sync icon only, no text |
| Error | `historyStore.error` | the error message string, red text |
| Empty + query | no entries and `searchQuery` set | `No results for "`${historyStore.searchQuery}`` `"` |
| Empty | no entries, no query | `No translation history yet` |
| List | entries present | cards |

Errors are stored as `err.message` (`app/composables/useHistory.ts:28`); an IPC failure message arrives wrapped as `[history:list] ...` by preload (`electron/preload/index.ts:69`).

### 1.5 IPC

| Action | useApi call | Channel | Payload |
|---|---|---|---|
| load | `api.history.list({})` | `history:list` | `{ limit?, offset? }`; renderer omits both, main defaults `limit 50, offset 0`, `ORDER BY created_at DESC` (`electron/services/history/store.ts:131-138`) |
| search | `api.history.search({ query })` | `history:search` | `{ query, limit? }`; SQL `source_text LIKE %query% OR translated_text LIKE %query%`, default `limit 50`, created DESC (`electron/services/history/store.ts:140-148`; sqlite LIKE is case-insensitive for ASCII only - parity note PN-1) |
| delete | `api.history.delete({ id })` | `history:delete` | `{ id: string }` |
| clear | `api.history.clear()` | `history:clear` | void |

`channel:request/response` shapes: `electron/ipc/channels.ts:234-257`.

## 2. Screen: Settings

Route `/settings` (`app/pages/settings.vue`). On mount: `settings:get`, `providers:list`, `app:get-platform` (`app/pages/settings.vue:45-49` → `app/composables/useSettingsPage.ts:30-62`).

### 2.1 Shell

| Control | Role | Label / accessible name | Source |
|---|---|---|---|
| Back button | button | visible `Translate`, name `Back to translate` | app/pages/settings.vue:56-63 |
| Title | heading | `Settings` | app/pages/settings.vue:64-66 |
| Save message | static text, header right | see below | app/pages/settings.vue:67-74 |
| Tab rail | tablist, vertical | tabs `General`, `Providers`, `Shortcuts`, `Advanced`, `About` in that order; default active = `general` | app/pages/settings.vue:27-35, 77-85 |

Save message (`app/composables/useSettingsPage.ts:64-79`): after any field change the page saves the whole settings slice. Success: `Saved`, green, auto-clears after `SAVE_MESSAGE_TTL_MS = 2_000` ms (`app/composables/useSettingsPage.ts:11,70-73`). Failure: `Error: ${err.message}`, red, persists until next save (`app/composables/useSettingsPage.ts:75`). App-slice validation failure message template from main: `Invalid settings update at app.${path}: ${issue.message}` (`electron/services/settings/store.ts:321`); the `${issue.message}` text is produced by zod and is zod-version dependent (dependency DE-5).

Payload shapes: general/shortcuts/advanced change → `settings:update` with `{ app: { ...entireAppSettings, [key]: value } }` (`app/composables/useSettingsPage.ts:81-88`); provider field → `{ providers: { [providerId]: updated } }` (`app/composables/useSettingsPage.ts:90-114`); secret → `secrets:set` (section 2.3.4).

## 3. Settings tabs

### 3.1 General tab (`app/components/SettingsGeneralTab.vue`)

| Control | Role | Label | Accessible name | Values / options | Source |
|---|---|---|---|---|---|
| Theme | combobox | `Theme` | `Theme` | `System`, `Light`, `Dark` (values `system`, `light`, `dark`); default `system` | :39-48, :20-24; shared/schemas/settings.ts:85 |
| Debounce | spinbutton (number input) | `Translation debounce (ms)` | `Debounce milliseconds` | integer, 0..5000 (`shared/schemas/settings.ts:73`); default 350 (`shared/schemas/settings.ts:87`); emits `Number(value)` | :50-57 |
| History switch | switch | `Translation history` | (no aria-label; label association only) | boolean, default true | :59-64, shared/schemas/settings.ts:89 |
| Retention | combobox | `History retention` | `History retention mode` | `Keep forever`, `Last 30 days`, `Last 100 entries` (values `forever`, `last-30-days`, `last-100-entries`); default `forever` | :66-75, :26-31, shared/schemas/settings.ts:90 |

Retention semantics (main side, for parity of history contents): on each add, `last-30-days` deletes rows older than 30 days, `last-100-entries` keeps newest 100 (`electron/services/history/store.ts:88-95`). `historyEnabled: false` makes `history:add` return null without inserting (`electron/services/history/store.ts:102-104`).

Not in this tab although spec 13.3 lists them: launch at startup, default target language (brief correction BC-2). They exist in the settings schema with defaults (`shared/schemas/settings.ts:85-92`: `launchAtStartup: false`, `showTray: true`, `closeBehavior: 'ask'`) but have no control.

### 3.2 Providers tab (`app/components/SettingsProvidersTab.vue`)

For each provider descriptor (order: `Google Cloud Translation`, then `LibreTranslate`; `electron/providers/index.ts:32-35`):

| Control | Role | Text | Source |
|---|---|---|---|
| Provider heading | heading | `${descriptor.displayName}` | :27-29 |
| Provider description | static text | `${descriptor.description}` | :30-32 |
| Settings form | see 3.3 | - | :33-40 |
| Test button | button | visible `Test Connection`, name `Test ${descriptor.displayName} connection`, shows loading while this provider is being tested | :42-51 |
| Test result | static text | `${providerTestResult[descriptor.id]}`, green when it starts with `OK`, red otherwise | :52-58 |

Empty state: when the descriptor list is empty, single text `No providers registered.` (`:61-66`).

Google description (verbatim): `Official Google Cloud Translation API. Supports Basic (v2) and Advanced (v3) editions; Advanced is required for document translation. Authentication is either a service-account JSON key or a v2 API key.` (`electron/providers/google/descriptor.ts:18-21`).
LibreTranslate description (verbatim): `Open-source translation API. Works with the public libretranslate.com endpoint, a private deployment, or a local self-hosted instance.` (`electron/providers/libretranslate/descriptor.ts:18-20`).

### 3.3 Provider settings form (`app/components/ProviderSettingsForm.vue`)

Generic renderer over descriptor fields (`shared/providers/descriptor.ts:53-76`). Sections render in order General (`h3` text `General`, :147), Credentials (`h3` text `Credentials`, :217-219), Advanced (`h3` text `Advanced`, :253-255); a section renders only when it has visible fields. A field with `dependsOn { key, equals }` is hidden unless the current stored value of `key` equals `equals` (`:40-46`). Each field: form label = `field.label`, description = `field.description`, aria-label = `field.label`; control per type: `boolean` → switch, `enum` → combobox over `enumOptions`, `number` → spinbutton, `file-path` → readonly textbox + `Browse…` button, anything else (string/url/text) → textbox, placeholder = `field.placeholder` (:154-208, :260-284).

Field changes emit `update:field` → save `settings:update` + if that provider is the active one, `provider:switch { providerId }` re-runs (errors → toast, section 6) (`app/composables/useSettingsPage.ts:90-114`).

#### 3.3.1 Google fields (`electron/providers/google/descriptor.ts:24-116`)

| key | label | control | options / placeholder / description (verbatim) | group | dependsOn | default (`shared/schemas/provider-settings.ts:36-45`) |
|---|---|---|---|---|---|---|
| `enabled` | `Enable Google Cloud Translation` | switch | - | general | - | `false` |
| `authMode` | `Authentication` | combobox | `Service account JSON` (`service-account`), `API key (Basic / v2 only)` (`api-key`); description `How to authenticate with the Cloud Translation API. Service-account unlocks Basic + Advanced; API key is v2 Basic only.` | general | - | `service-account` |
| `projectId` | `Google Cloud project ID` | textbox | placeholder `my-gcp-project`; description `The GCP project that owns the Translation API usage.` | general | - | `''` |
| `credentialsJsonPath` | `Service account credentials (JSON file)` | readonly textbox + `Browse…`; placeholder default `No file selected`; description `Path to a service account JSON key file on this machine. The file is read only in the main process and never sent to the renderer.` | general | `authMode == service-account` | `''` |
| `edition` | `API edition` | combobox | `Basic (v2)` (`basic`), `Advanced (v3) - required for documents` (`advanced`) | general | `authMode == service-account` | `basic` |
| `location` | `Location (Advanced only)` | textbox | description `The GCP location for Advanced API calls, e.g. "us-central1".` | general | `edition == advanced` | `null` |
| `requestTimeoutMs` | `Request timeout (milliseconds)` | spinbutton | - | advanced | - | `15000` |

#### 3.3.2 LibreTranslate fields (`electron/providers/libretranslate/descriptor.ts:23-57`)

| key | label | control | options / placeholder / description (verbatim) | group | default (`shared/schemas/provider-settings.ts:47-53`) |
|---|---|---|---|---|---|
| `enabled` | `Enable LibreTranslate` | switch | - | general | `false` |
| `endpoint` | `Endpoint URL` | textbox | placeholder `https://libretranslate.com`; description `The base URL of the LibreTranslate instance to use.` | general | `https://libretranslate.com` |
| `requestTimeoutMs` | `Request timeout (milliseconds)` | spinbutton | - | advanced | `15000` |
| `allowSelfSignedTls` | `Allow self-signed TLS certificates` | switch | description `Enable only for local/self-hosted deployments with a self-signed certificate. Leave off for public or private production endpoints.` | advanced | `false` |

Endpoint schema rejects non-URL strings (zod `.url()`, zod message is DE-5) and non-http(s) schemes with the explicit message `endpoint must use http or https` (`shared/schemas/provider-settings.ts:23-34`). This is enforced when the adapter is built (on `provider:switch`), not on `settings:update`; an invalid endpoint on the active provider surfaces as a toast (section 6).

#### 3.3.3 file-path validation (Google credentials file)

`Browse…` → `settings:pick-file` with `{ filters: [{ name: 'JSON', extensions: ['json'] }], validate: 'google-service-account' }` (`app/components/ProviderSettingsForm.vue:33-38,99-103`). Canceled dialog → nothing changes (`:105-107`). Validation verdict `{ ok, error? }` shown as the field's error text; ok or absent → path stored via `update:field` (`:79-91`). Possible error strings:

| Source | String |
|---|---|
| `electron/main/pick-file.ts:26-29` (opaque codes) | `permission-denied`, `not-a-file`, `unreadable`, `too-large` (too-large threshold 1 MB, `electron/main/pick-file.ts:11`) |
| `electron/services/settings/credentials-validator.ts:41-68` | `File is not valid JSON.`, `JSON root must be an object.`, `Missing required key: ${keys}.` / `Missing required keys: ${keys}.` (required keys `client_email`, `private_key`, `project_id`, comma-joined) |
| renderer fallback | `File validation failed.` (`app/components/ProviderSettingsForm.vue:88`) |

A rejected file is not stored in the field (`:108-112`). `Browse…` is disabled while its own pick is in flight (`:195`).

#### 3.3.4 Secret fields (both providers, one each)

Rendering (`app/components/ProviderSettingsForm.vue:228-243`): password textbox (type=`password`) with aria-label = field label; placeholder = field placeholder, generic fallback `Enter secret...` (`:232`); next to it, green text `Stored` shown only when the presence probe says a secret exists.

Fields:
- Google (`electron/providers/google/descriptor.ts:117-127`): key `apiKey`, label `Google Cloud API key`, placeholder `AIza…`, description `Only used when Authentication is set to "API key". Basic/v2 only - document translation is unavailable in this mode.`
- LibreTranslate (`electron/providers/libretranslate/descriptor.ts:58-68`): key `apiKey`, label `API key`, placeholder `Leave empty for anonymous access`, description `Optional. LibreTranslate public and self-hosted deployments may run without an API key; leave empty in that case.`

Write-only: the value is never fetched (there is no get-secret channel; ADR-010 / `electron/ipc/channels.ts:50-52`). Every keystroke emits `update:secret` → `secrets:set` with `{ providerId, secret: <full current text> }` (`app/components/ProviderSettingsForm.vue:56-59`, `app/composables/useSettingsPage.ts:116-129`). Setting errors go to the toast. The `{ stored, ephemeral }` response is ignored by the UI (`electron/ipc/channels.ts:141-144`).

Presence probe: at mount, when the provider declares secret fields, call `secrets:test { providerId }` and show `Stored` when `present` (`app/components/ProviderSettingsForm.vue:120-137`). A probe failure is deliberately swallowed (no error shown) (`:124-130`).

Registry rule: at most one secret field per provider (`electron/providers/registry.ts:29-35`).

#### 3.3.5 Test connection (`app/composables/useSettingsPage.ts:131-144`)

1. Click → `testingProvider = providerId` (button loading), previous result text cleared.
2. Calls `providers:switch` with `{ providerId }` - this actually activates the provider (not a dry run).
3. Success text: when the response carries `error`, that string is shown; otherwise `OK - ${result.languages.length} languages loaded` (em dash `-`) (`:137-138`).
4. Rejection: the thrown message is shown (arrives wrapped `[provider:switch] ...` per `electron/preload/index.ts:69`).
5. Color: green iff the text starts with `OK` (`app/components/SettingsProvidersTab.vue:52-58`).

### 3.4 Shortcuts tab (`app/components/SettingsShortcutsTab.vue`)

| Control | Role | Label | Accessible name | Source |
|---|---|---|---|---|
| Shortcut recorder | see section 4 | `Quick translate shortcut`, help text `Click the field, then press the key combo you want. The chord pattern (same key pressed twice) is fixed.` | `Quick translate shortcut` | :46-57 |
| Enable switch | switch | `Enable quick translate` | (label association only) | :59-64 |

Accepted empty-string rule: an empty value from the recorder is refused with an error toast `Shortcut cannot be empty. Record a new combo or keep the current one.` and nothing is saved (`:20-30`). Recorder parse errors are re-raised as toasts carrying the message verbatim (`:39-41`). Both emits save `{ app: {...shortcuts: {...}} }` via `settings:update`; main re-applies the global hook on save (`electron/main/ipc-setup.ts:149-160`) - actual global-keyboard behavior is outside these screens (dependency DE-4).

Stored default: `CommandOrControl+C+C` (`shared/shortcuts/quick-translate.ts:51`, `shared/schemas/settings.ts:93-97`), rendered platform-formatted: macOS `⌘+C+C`, other platforms `Ctrl+C+C` (`shared/shortcuts/quick-translate.ts:29-49,208-223`; platform from `app:get-platform`, `unknown` renders as non-macOS). `openMain: 'CommandOrControl+Shift+T'` and `quickTranslateEnabled: true` exist in settings; only quickTranslate + the enable switch have UI (BC-2).

Schema guard (`shared/schemas/settings.ts:17-23`): `quickTranslate` must parse (validated against the linux profile) or the whole save is rejected with `Invalid quick-translate shortcut accelerator` inside the save-error message.

### 3.5 Advanced tab (`app/components/SettingsAdvancedTab.vue`)

| Control | Role | Label | Accessible name | Source |
|---|---|---|---|---|
| Timeout | spinbutton (number input) | `Request timeout (ms)` | `Request timeout` | :45-52; default 15000, int positive (`shared/schemas/settings.ts:31-33,98-100`) |
| Reset button | button, red | `Reset Local Data` | `Reset all local data` | :55-63 |
| Reset helper text | static text | `Clears stored settings and the renderer cache. Translation history and credentials in the OS keychain are not affected.` | - | :64-68 |

The spec's diagnostic logs viewer has no control (BC-2). LibreTranslate TLS control lives in the provider form (3.3.2).

### 3.6 About tab (`app/components/SettingsAboutTab.vue`)

Static text only: heading `OpenTranslate Desktop`; `MIT-licensed desktop translator with a two-pane workflow.`; `Built with Electron, Nuxt 4, and Nuxt UI.`; `License: MIT` (:6-17). No version string is shown on this screen (BC-3). In the rewrite the Electron/Nuxt line must be replaced; treat the rest as the parity copy.

## 4. Shortcut recorder (`app/components/ShortcutRecorder.vue`)

Plain button whose accessible name is the passed `aria-label` (here `Quick translate shortcut`); it opens with no focus outline styling differences that matter.

### 4.1 Button content by state

| State | Content | Source |
|---|---|---|
| Recording | `Press shortcut… (Esc to cancel)` (ellipsis `…`) plus a side button `Cancel` (name `Cancel recording`) | :168-186 |
| Not recording, value set | platform-formatted combo, e.g. `⌘+C+C` or `Ctrl+C+C`; parsing failure falls back to raw stored string | :171-173, :26-34 |
| Not recording, value empty | `(not set - click to record)` | :174-176 |
| Not recording, value set | side button `Clear` (name `Clear shortcut`) | :187-195 |

Click toggles recording; clicking again (or `Cancel`, or pressing Escape while recording) cancels without change (:86-92, :106-110, :166, :178-186). External model changes always drop out of recording (:147-152).

### 4.2 Recording flow (keydown captured at window level while recording, :99-145)

1. Any keydown while recording is consumed (preventDefault + stopPropagation).
2. Escape → cancel.
3. Accepted trigger keys: a single letter or digit (case-insensitive) or `F1`..`F24` (`normalizeEventKey`, :36-46). Any other key (space, punctuation, modifiers alone) is ignored silently, recording continues.
4. Modifiers read from event flags in fixed order: meta, ctrl, alt, shift (:48-68).
5. No modifier held → emit error `Shortcut must include at least one modifier (Ctrl/⌘/Alt/Shift)`; recording continues (:120-124).
6. Otherwise the accelerator is built as `${modifiers}+${KEY}+${KEY}` (tokens `Meta`, `Ctrl`, `Alt`, `Shift`; the same key is always repeated twice, chord fixed; :70-84) and validated with `parseQuickTranslateShortcut` for the current platform (:126-134). Validation message failures are emitted verbatim and recording continues.
7. On pass: recording stops and the value is committed (:136-137).

### 4.3 Accepted / rejected combos, verbatim messages

Accepted: at least one of `Meta`/`Win`/`Ctrl`/`Alt`/`Shift` (or `CommandOrControl`/`CmdOrCtrl` when parsing stored values) + one letter/digit/F1-F24 pressed twice, e.g. `Meta+K+K`, `Ctrl+Shift+C+C`. Parse aliases: `cmd/command/meta/super/win` → meta; `ctrl/control` → ctrl; `alt/option/opt` → alt; `shift` (`shared/shortcuts/quick-translate.ts:13-25`).

Parse-level rejections (thrown by `parseQuickTranslateShortcut`, `shared/shortcuts/quick-translate.ts:109-174`; shown via toast titled `Error`):

| Message | Condition |
|---|---|
| `Shortcut accelerator must be a non-empty string` | empty/whitespace value |
| `Shortcut must include at least one modifier and one key` | fewer than 2 tokens |
| `Shortcut must include at least one modifier` | no modifier tokens |
| `Shortcut must include a non-modifier key` | only modifiers |
| `Shortcut supports at most two trailing key presses` | 3+ non-modifier tokens |
| `Chord shortcut must repeat the same key twice (e.g. C+C)` | two different trailing keys |
| `Unknown modifier "${token}"` | unrecognized modifier word |
| `Shortcut key segment is empty` | empty key segment |

The recorder itself always produces repeat-twice accelerators, so lines 5-6 are reachable only from stored/edited values, not fresh recording.

Clear button: sets the model to empty; the parent tab refuses empty (error toast `Shortcut cannot be empty. Record a new combo or keep the current one.`, `app/components/SettingsShortcutsTab.vue:20-24`), so the old combo stays displayed. Clearing a shortcut through the UI is impossible (behavior of record; BC-4).

## 5. Reset local data

Trigger: Settings > Advanced > `Reset Local Data` (name `Reset all local data`) opens a modal dialog (`app/components/SettingsAdvancedTab.vue:55-75`, `app/components/ResetDataConfirmDialog.vue`).

| Element | Text (verbatim) | Source |
|---|---|---|
| Dialog title | `Reset all local data?` | ResetDataConfirmDialog.vue:28 |
| Dialog body | `This will erase stored settings and the renderer cache (cached languages, last-used provider). Translation history and provider credentials in the OS keychain are not affected.` (source wraps over 4 lines) | :34-41 |
| Cancel button | visible `Cancel`, name `Cancel reset`; disabled while loading | :44-51 |
| Confirm button | visible `Confirm`, name `Confirm reset local data`; loading while in flight | :52-59 |
| While loading | dialog not dismissible, close button disabled (`:29-33`) | |

Confirm → `settings:reset` (void payload). Result: the settings file is rewritten to defaults (app + provider sections); the history DB and stored secrets are untouched (`electron/services/settings/store.ts:334-344`, `electron/services/settings/handlers.ts:68-75`, `electron/main/ipc-setup.ts:174-179`); "renderer cache" in the copy corresponds to the persisted settings (`activeProvider` selection lives in the settings JSON; the main language cache is in-memory per process, `electron/services/language-catalog/catalog.ts:27,74`). On success: dialog closes, page reloads settings (`reset-complete` → `loadSettings`, settings.vue:116), toast (section 6) title `Local data reset` description `Stored settings cleared. History and keychain credentials were not affected.` On failure: dialog stays open, toast title `Reset failed`, description = error message (`app/composables/useResetLocalData.ts:10-30`).

## 6. Shared toast surface (`app/composables/useHandleError.ts:9-20`)

Every `handleError` path (settings load failures, provider-switch rejections from field changes, secret-set failures, document status failures, target-history failures, shortcut errors) shows a toast: title `Error`, description = the error message verbatim, error color. Reset toasts per section 5.

## 7. Screen: Documents

Route `/documents` (`app/pages/documents.vue`).

### 7.1 Mount + hydration

On mount: if no descriptors cached, `hydrateProviderSession` = `providers:list` + `settings:get` in parallel (`app/composables/useProviderCatalog.ts:14-35`), restore active selection from settings (`app/composables/useSelectionPersistence.ts:25-33`), then `provider:switch` for the restored (or first enabled) provider (`app/composables/useProviderBootstrap.ts:6-26`); then `document:status` (`app/pages/documents.vue:84-87`). If at least one provider has `enabled: true` (`providersStore.activeDescriptors`, `app/stores/providers.ts:44-45`) the workspace renders; otherwise the empty-provider state (7.6) replaces it (`app/pages/documents.vue:49-51,112-147`).

### 7.2 Header controls (`app/components/DocumentsHeader.vue` → `ProviderLanguageControls`, `ProviderSelector`, `LanguageSelector`)

| Control | Role | Accessible name | Details | Source |
|---|---|---|---|---|
| Back button | button | `Back to translate`, visible `Translate` | to `/` | DocumentsHeader.vue:13-20 |
| Title | heading | `Documents` | h1 | :21-23 |
| Provider select | combobox | `Translation provider` | items = display names of enabled providers; placeholder `Select provider`; selecting emits switch → `provider:switch { providerId }` + reset of document state (`app/pages/documents.vue:75-78`) | ProviderSelector.vue:37-44 |
| Source select | combobox | `Source language` | has the `Auto Detect` option; placeholder `Select language`, or `Provider has no languages` when list empty (then disabled); menu search placeholder `Search languages...`; when empty, tooltip/title text `Active provider returned no languages - pick another provider in Settings` | LanguageSelector.vue:17-18,99-119,142-158 |
| Arrow icon | - | - | decorative `→` icon between selectors | DocumentsHeader.vue:35-40 |
| Target select | combobox | `Target language` | no auto option | LanguageSelector.vue |

Selecting `Auto Detect` emits source `null` (= `mode: 'auto'`). Language changes update the store and persist `{ app: { activeProvider: snapshot } }` via `settings:update`; target changes also push `targetHistory` (`settings:update { app: { targetHistory } }`) (`app/composables/useLanguagePair.ts:32-63`). No provider call happens on language change.

### 7.3 Capability indicator (`app/components/DocumentCapability.vue`, message from `app/composables/useDocumentTranslation.ts:43-62`)

Container: `role="status"`, `aria-live="polite"`, name `Document capability`. Format list: name `Supported formats`, one badge per format string (`.pdf` etc.), shown only when supported and formats non-empty (:31, :52-68).

| State | Message (verbatim) | Tone |
|---|---|---|
| Checking (`document:status` in flight) | `Checking provider capability...` | muted, spinner icon |
| Status call failed | friendly short of the formatted error, else `Unable to check document support` (unknown-category or null status) | warning |
| Supported | provider message else `Document translation available` | success |
| Not supported | provider message else `Document translation not supported by the active provider` | warning |

Main-process status messages (`electron/services/documents/service.ts:57-67,105-129`): `No provider selected`, `Document translation not supported by this provider` (note: differs from the renderer fallback wording; both exist, code wins), `Document translation available`. `formats` = provider-reported extensions normalized to lowercase `.ext` (`shared/documents/formats.ts:13-18`), at most 64 (formats.ts:4).

### 7.4 Drop zone and picker (`app/components/DocumentDropZone.vue`, `app/pages/documents.vue:42-47`)

Zone name `Document drop zone`, `aria-disabled` mirrors disabled state. Disabled iff `!supported || translating` (`app/pages/documents.vue:122-127`). While disabled: hint `Document translation is unavailable`, Choose button disabled; otherwise hint `Drop a document here`. After a selection, the hint is replaced by the file name (name `Selected document`) and the button label becomes `Choose another file` (always name `Choose file`).

The whole page body is a drop zone (VueUse `useDropZone`, unhandled file drops prevented) (`app/pages/documents.vue:42-47`).

- `Choose file` → `document:pick` (void). Main opens the OS dialog filtered to `Supported documents` (`Supported documents` filter name from formats, plus `All Files`; `electron/services/documents/handlers.ts:64-81`) - native dialog text is an OS dependency (DE-2). Canceled → null → nothing changes (`app/composables/useDocumentTranslation.ts:133-138`). Picked/dropped files are validated in main before the renderer learns the name: open errors are AppErrors surfaced in the error panel (7.7 table; `electron/services/documents/source-file.ts:60-168`), and a not-in-formats extension throws `document: unsupported file type "${ext}" - Supported formats: ${formats.join(', ')}` (`source-file.ts:155-169`).
- Drop handling (`app/composables/useDocumentTranslation.ts:144-177`): while translating, ignored; while unsupported, error panel with the current status message as text (category `UnsupportedDocumentType`); 0 or 2+ files → error `Drop exactly one file.`; a path-less File (preload resolves via `webUtils.getPathForFile` → empty) → error `The dropped item is not a file. Drop a file from your computer.` (channel `document:drop { filePath }`, `electron/preload/index.ts:130-138`).
- Any successful selection clears a previous result path and error (`app/composables/useDocumentTranslation.ts:100-104`).

### 7.5 Translate action, progress, result (`app/components/DocumentTranslateAction.vue`, `app/components/DocumentResult.vue`)

Button: name `Translate document`; label `Translate to ${targetLabel}` when a target is selected, else `Translate`. `targetLabel` = display name of the target language, or its code, or none (`app/pages/documents.vue:53-65`). Enabled iff `canTranslate` = no blocked reason and not translating (`app/composables/useDocumentTranslation.ts:68-90`).

Blocked reason line (below button, when idle): shown when disabled, text one of (`app/composables/useDocumentTranslation.ts:68-88`):

| Condition | Text |
|---|---|
| Not supported | the capability status message (7.3) |
| No file selected | `Choose or drop a document first.` |
| Extension not in formats | `This provider does not accept ${ext} files. Supported formats: ${formats.join(', ')}`; for no extension: `This provider does not accept files without an extension. Supported formats: ...` |
| No target language | `Select a target language.` |

Translating: button loading; `UProgress` name `Translating document` (indeterminate carousel; there is no percent or stage text - BC-5); status line `role="status"` `Translating ${fileName} to ${targetLabel ?? 'the target language'}…` (`DocumentTranslateAction.vue:23-25,39-55`).

Translate call: `document:translate` with `{ filePath, sourceLanguage: { mode: 'auto' } | { mode: 'explicit', code }, targetLanguage }` (`app/composables/useDocumentTranslation.ts:191-195`, shapes `electron/ipc/document-shapes.ts:21-25`). Errors → panel (7.7). Success → result panel when `result` non-null; response `{ outputPath, provider }`.

Result panel (`DocumentResult.vue`, rendered only when `outputPath` set): name `Translated document`; line `Translation saved`; path text (the absolute output path); button `Show in folder` (name `Show in folder`) → `document:reveal` (void; reveals the last output; a reveal with no prior output errors `document:reveal: no translated file to show yet`, `electron/services/documents/handlers.ts:172-181`); button `Copy path`, becomes `Copied` for 2000 ms after click (name `Copy output path`; clipboard write is a UI-toolkit behavior). Output filename rule: `<name>.<targetLang>.translated<ext>` next to the source (`electron/services/documents/service.ts:69-78`; matches spec line 316-317).

### 7.6 Empty provider state + provider error banner

`EmptyProviderState` (no enabled providers, `app/components/EmptyProviderState.vue`): heading `Configure a provider to start translating`; body `OpenTranslate Desktop needs a configured translation provider before it can translate text. Open Settings to enable Google Cloud Translation or LibreTranslate.`; button visible `Open Settings`, name `Open provider settings`, links to `/settings`.

`ProviderErrorBanner` (`app/components/ProviderErrorBanner.vue`, rendered on this page whenever `providersStore.error` non-null, `app/pages/documents.vue:149-152`): warning icon, the error text, `Dismiss` button (name `Dismiss error`) clearing `providersStore.error`. Error text is set by `switchProvider`: the response's `error`, or the friendly short of a thrown error (`app/composables/useTranslation.ts:161-211`).

### 7.7 Error panel (`app/components/DocumentErrorPanel.vue`)

Rendered only while `error` set (`app/pages/documents.vue:141-145`). Root `role="alert"`. Contains: `error.short` (friendly line), category label under name `Error category`, dismiss icon-button (name `Dismiss error`), toggle `Show details` / `Hide details` (names `Show error details` / `Hide error details`, `aria-expanded` bound), while open: `Copy` / `Copied` button (name `Copy error details`, 2000 ms) and the raw detail text under name `Full error detail`. Pressing Escape anywhere on the page dismisses the error (`app/pages/documents.vue:89-91`).

`short` and category label come from `formatErrorMessage` (`shared/errors/format.ts`): strip the IPC wrapper (`Error invoking remote method '...':`), read a leading `[category]` prefix, then `short = friendly + optional provider hint after " - "`, `detail` = stripped message (:57-103). Friendly lines (:5-26):

| Category (`shared/types/errors.ts:1-12`) | Label | Friendly short |
|---|---|---|
| `network_unavailable` | `Network unavailable` | `No network connection. Check your internet and try again.` |
| `endpoint_unreachable` | `Endpoint unreachable` | `Could not reach the translation provider. Check the endpoint URL in Settings.` |
| `tls_error` | `TLS certificate error` | `TLS certificate problem with the provider. Verify the certificate or enable self-signed TLS for this provider.` |
| `authentication_failure` | `Authentication failed` | `Provider rejected the credentials. Check Settings → Providers.` |
| `unsupported_language` | `Unsupported language` | `The selected language is not supported by this provider.` |
| `unsupported_document_type` | `Unsupported document type` | `This file type is not supported for translation.` |
| `quota_exceeded` | `Quota exceeded` | `Translation quota exceeded for this provider.` |
| `rate_limited` | `Rate limited` | `Provider rate-limited the request. Wait a moment and retry.` |
| `invalid_provider_response` | `Invalid provider response` | `Provider returned an unexpected response.` |
| `internal_app_error` | `Internal app error` | `Something went wrong. See details for the underlying error.` |
| (none) | `Unknown error` | friendly = internal-app line |

Document main-side error lines that produce those panels (all `electron/services/documents/...`, via safe-handler prefix `[${category}] ${name}: ${message}`, `electron/services/ipc/safe-handler.ts:22-42`):

| Message | Category |
|---|---|
| `document: file could not be opened - Pick the file again.` | internal_app_error (`source-file.ts:60-66`) |
| `document: file is too large - Maximum size is 50 MiB.` (`50 MiB` from `MAX_DOCUMENT_UPLOAD_BYTES = 50 * 1024 * 1024`, `shared/documents/limits.ts:4`) | unsupported_document_type (`source-file.ts:68-73`) |
| `document: network paths are not supported - Copy the file to a local folder.` | unsupported_document_type (`source-file.ts:75-81`) |
| `document: file changed while it was being opened - Pick the file again.` | internal_app_error (`source-file.ts:88-99`) |
| `document: not a regular file - Pick a document file.` | unsupported_document_type (`source-file.ts:101-108`) |
| `document: file is empty - Pick a non-empty document.` | unsupported_document_type (`source-file.ts:109-114`) |
| `document: file path must be absolute` | internal_app_error (`source-file.ts:84`) |
| `document: unsupported file type ".png" - Supported formats: .pdf, .docx` (example shape; extension quoted or `without extension`) | unsupported_document_type (`source-file.ts:155-169`) |
| `document: translation failed unexpectedly` | internal_app_error (`service.ts:94-100`) |
| `no active provider adapter` | internal_app_error (`service.ts:139-153`) |
| `provider "${id}" does not support document translation` | unsupported_document_type (`service.ts:87-92`) |
| `${channel}: invalid request payload` | internal_app_error (`handlers.ts:83-85`) |
| `document:translate: file was not selected through the document picker` | internal_app_error (`handlers.ts:118-124`) |
| `document:select: the provider changed while the file was being checked - Select the file again.` / `document:translate: the provider changed since the file was selected - Select the file again.` | internal_app_error (`handlers.ts:91-96,102-104,126-128`) |

Request payload guards (`shared/schemas/document-request.ts:5-30`): language codes max 35 chars matching `^[A-Za-z]{2,8}(?:-[A-Za-z0-9]{1,8}){0,3}$`; file path 1..4096 chars, no NUL (message `filePath must not contain NUL bytes`).

Provider switch while a file is selected resets selection + result + error and re-checks status (`app/composables/useDocumentTranslation.ts:121-126`).

### 7.8 IPC summary (documents + settings screens)

| useApi call | Channel | Request | Response (selected) |
|---|---|---|---|
| `api.documents.status()` | `document:status` | void | `{ supported, formats?, message? }` (`electron/ipc/document-shapes.ts:32-36`) |
| `api.documents.pick()` | `document:pick` | void | `{ filePath, fileName, extension }` or null |
| `api.documents.selectDroppedFile(file)` | `document:drop` | `{ filePath }` (path from preload webUtils) | pick shape |
| `api.documents.translate(input)` | `document:translate` | `{ filePath, sourceLanguage, targetLanguage }` | `{ outputPath, provider }` or null |
| `api.documents.reveal()` | `document:reveal` | void | void |
| `api.settings.get/update/reset` | `settings:get/update/reset` | void / `{ app?, providers? }` / void | `{ app, providers }` |
| `api.settings.pickFile(input)` | `settings:pick-file` | `{ filters?, validate? }` | `{ filePath, validation? }` |
| `api.secrets.set/test` | `secrets:set/test` | `{ providerId, secret }` / `{ providerId }` | `{ stored, ephemeral }` / `{ present, lastUpdated }` |
| `api.providers.list/switch` | `providers:list` / `provider:switch` | void / `{ providerId }` | descriptor DTOs / `{ languages, capabilities, selection, error }` |
| `api.getPlatform()` | `app:get-platform` | void | platform string |

All shapes: `electron/ipc/channels.ts:106-296`, `electron/preload/index.ts:75-140`.

## 8. Scenario list (layer 3, fake provider)

Given/When/Then by accessible name only. Tags reference `docs/opentranslate-desktop-spec.md` sections.

History:
1. (10.3) Given history contains rows When opening History Then rows show `Open` and `Delete entry` buttons and each row's meta line contains the pair `→`.
2. (10.3) Given an empty history When opening History Then text `No translation history yet` is visible and `Clear all history` is absent.
3. (10.3) Given one row matching `cat` When typing `cat` into `Search history` Then after 300 ms of no typing the request `history:search { query: "cat" }` fires once and the row remains.
4. (10.3) Given no rows match `zzz` When searching `zzz` Then text `No results for "zzz"` is visible.
5. (10.3) Given one row When clicking its `Delete entry` Then the row disappears and it is gone after reopening History.
6. (10.3) Given rows When clicking `Clear all history` Then all rows disappear with no confirmation step and `Clear all history` becomes absent.
7. (10.3) Given an explicit-source row "Hello"/"Hola" When clicking `Reopen in editor` Then the app shows the translate screen and (via its panes) the text and language pair of the entry.
8. (10.3) Given a history read error (harness: fail `history:list`) When opening History Then the error text is visible and no card is rendered.

Settings:
9. (13.3) Given app launch When opening Settings Then the tab list contains `General`, `Providers`, `Shortcuts`, `Advanced`, `About` and General content is active.
10. (13.3) Given General tab When choosing `Dark` in `Theme` Then text `Saved` appears and after app restart the combo shows `Dark`.
11. (13.3) Given General tab When typing `6000` into `Debounce milliseconds` Then red text starting `Error: ` appears in the header (message embeds `Invalid settings update at app.debounceMs`).
12. (13.3) Given General tab When toggling `Translation history` off Then `Saved` appears and a later successful text translation adds no history row.
13. (13.3) Given Providers tab Then the heading `Google Cloud Translation` precedes `LibreTranslate` and both descriptions (section 3.2) are visible.
14. (13.3) Given Google `Authentication` = `Service account JSON` Then `Service account credentials (JSON file)` and `API edition` are present; When switching to `API key (Basic / v2 only)` Then both disappear.
15. (13.3) Given `API edition` = `Advanced (v3) - required for documents` Then `Location (Advanced only)` is present; with `Basic (v2)` it is absent.
16. (13.3) Given the credentials field When browsing to a non-JSON file Then the field shows error `File is not valid JSON.` and the path is not stored.
17. (13.3) Given the credentials field When browsing to a JSON missing `project_id` Then the error contains `Missing required key: project_id.`.
18. (13.3) Given Google API key already stored When opening the Providers tab Then text `Stored` appears beside the `Google Cloud API key` field and the field is a password box; Then no control ever reveals the value.
19. (13.3) Given an empty API key field When typing 5 characters Then the fake secret store receives 5 sets and shows the last value.
20. (13.3) Given fake Google healthy When clicking `Test Google Cloud Translation connection` Then the button shows a busy state, and afterwards green text `OK - ` followed by ` languages loaded`.
21. (13.3) Given fake Google rejecting (bad key) When clicking its test Then red text shows the error and the app's active provider is unchanged in effect on this screen (result text only).
22. (13.3) Given Shortcuts tab Then help text `Click the field, then press the key combo you want. The chord pattern (same key pressed twice) is fixed.` is visible and the recorder shows `⌘+C+C` on macOS / `Ctrl+C+C` elsewhere.
23. (13.3) Given Shortcuts tab When activating the recorder Then text `Press shortcut… (Esc to cancel)` and button `Cancel recording` appear.
24. (13.3) Given recording When pressing Ctrl+Shift+K twice Then recording ends, the button shows `Ctrl+Shift+K+K` (Linux) and `Saved` appears.
25. (13.3) Given recording When pressing plain `K` Then a toast titled `Error` with description `Shortcut must include at least one modifier (Ctrl/⌘/Alt/Shift)` appears and recording continues.
26. (13.3) Given a set combo When clicking `Clear shortcut` Then toast `Error` with `Shortcut cannot be empty. Record a new combo or keep the current one.` and the combo is still displayed.
27. (13.3) Given Advanced tab When setting `Request timeout` to `0` Then red `Error: ` text appears (positive-int rule).
28. (13.3) Given Advanced tab When clicking `Reset all local data` Then dialog titled `Reset all local data?` shows the body text of section 5 with `Cancel` and `Confirm reset local data`.
29. (13.3) Given that dialog When confirming Then toast `Local data reset` / `Stored settings cleared. History and keychain credentials were not affected.` appears, the dialog closes, and General tab values return to defaults (`System`, `350`, history on, `Keep forever`).
30. (13.3) Given the About tab Then heading `OpenTranslate Desktop` and text `License: MIT` are visible.

Documents:
31. (10.4) Given zero enabled providers When opening Documents Then `Configure a provider to start translating` and button `Open provider settings` are visible and no drop zone.
32. (10.4) Given fake provider with document support and format list When opening Documents Then status region `Document capability` reads `Document translation available`, format badges show `.docx` etc., drop zone `Document drop zone` is not disabled.
33. (10.4) Given the supported provider with no file When inspecting Then `Translate document` is disabled and reason `Choose or drop a document first.` is shown.
34. (10.4) Given a target chosen and a supported file selected When clicking `Translate to <target name>` Then `Translating document` progress and `Translating `...` to `...`…` status appear, then `Translation saved` with the output path and buttons `Show in folder`, `Copy output path`.
35. (10.4) Given an unsupported fake provider Then the capability region shows `Document translation not supported by this provider`, the drop zone is `aria-disabled` with text `Document translation is unavailable`, and `Translate document` is disabled with the same reason text.
36. (10.4) Given the unsupported provider When dropping one file Then role alert shows `This file type is not supported for translation.` with category `Unsupported document type`.
37. (10.4) Given supported provider When dropping two files at once Then the alert reads `Drop exactly one file.`.
38. (10.4) Given any shown alert on Documents When pressing Escape Then the alert disappears.
39. (10.4) Given a failed `document:status` call (fake endpoint down) Then the capability region shows `Unable to check document support` and a toast titled `Error` appears; the drop zone stays disabled.
40. (10.4) Given a selection and a provider switch When picking another provider in `Translation provider` Then the selected-document name and the `Translated document` result disappear and the capability region returns to `Checking provider capability...` before re-rendering.

## 9. Brief corrections (code wins)

- BC-1: brief asks for history "clear (confirmation copy)". None exists: `Clear All` fires `history:clear` immediately (`app/pages/history.vue:60`, `app/composables/useHistory.ts:45-52`). The only confirmation copy in these screens is the reset dialog (section 5).
- BC-2: spec 13.3 lists launch-at-startup and default-target-language under General, open-main-window shortcut under Shortcuts, and a diagnostic logs viewer under Advanced. None has a control (`app/components/SettingsGeneralTab.vue`, `SettingsShortcutsTab.vue`, `SettingsAdvancedTab.vue`). TLS control exists inside the LibreTranslate provider form only.
- BC-3: spec 10.3 rules 5-6 (copy source / copy translated) have no buttons in the history UI (`app/components/HistoryEntry.vue`); About tab shows no version string.
- BC-4: recorder `Clear shortcut` cannot actually clear: the tab rejects the empty value with a toast and the old value stays (`app/components/SettingsShortcutsTab.vue:20-24`).
- BC-5: brief lists document "progress" - implementation is an indeterminate carousel + one status line; no percentage, stage, or cancel control exists.
- BC-6: spec says the history toggle needs "user can disable"; UI does it via `settings:update` (`historyEnabled`), never via the `history:toggle` channel (no app call sites).

## 10. External dependencies (named, not dug)

- DE-1: `Date.toLocaleString()` for history timestamps - OS locale/format service (`app/components/HistoryEntry.vue:16-18`).
- DE-2: native open dialogs and "show in folder" - Electron `dialog` / OS file services (`electron/services/documents/handlers.ts:133-146`).
- DE-3: secrets storage - Electron `safeStorage` / OS keychain; `secrets:set` returns `{ stored, ephemeral }` but UI ignores it (`electron/ipc/channels.ts:141-144`).
- DE-4: global shortcut registration after `settings:update` - main + uiohook (`electron/main/ipc-setup.ts:149-160`); whether the chord fires globally is outside these screens.
- DE-5: zod default message strings inside settings-update errors (`electron/services/settings/store.ts:315-322`).
- DE-6: widget role spellings from Nuxt UI (combobox/switch/tab semantics) - native ports substitute toolkit equivalents; parity is on names, values, enabled state only.

## 11. Glossary

- chord: the fixed quick-translate pattern - modifier(s) + the same trigger key twice (`shared/shortcuts/quick-translate.ts:79-84` of ShortcutRecorder builds `${mods}+KEY+KEY`).
- capability status: result of `document:status` - `{ supported, formats, message }` for the active provider.
- descriptor: provider metadata DTO (id, display name, description, settings/secret field lists) driving the auto-rendered provider forms (`shared/providers/descriptor.ts:101-107`).
- secret presence probe: `secrets:test { providerId }` mount-time check; renders `Stored`; never returns the secret.
- allowlisted selection: a file main inspected and registered so `document:translate` may use it; a mismatch raises the `file was not selected through the document picker` error (`electron/services/documents/handlers.ts:98-129`).
- blocked reason: computed reason the translate button is disabled (7.5).
- formatted error: `{ short, detail, category }` shape from `shared/errors/format.ts`; `short` = friendly line + optional provider hint; `detail` = IPC-stripped raw message.
- ephemeral: secrets-vault response flag meaning storage was in-memory (keychain unavailable); invisible to these UIs.
- retention mode: `forever` | `last-30-days` | `last-100-entries`; pruning happens on add in main (`electron/services/history/store.ts:88-95`).
- reopen: loading a history entry into the translate editor and navigating home; no provider call.
- active provider: the single provider whose adapter handles translation; settings-side changes re-run `provider:switch` when it is the edited one (`app/composables/useSettingsPage.ts:107-113`).

## PN. Parity notes

- PN-1: sqlite `LIKE` search is substring, ASCII-case-insensitive, on source and translated text only, 50-row cap, newest first (`electron/services/history/store.ts:73-78,131-148`). The renderer never paginates (no pagination control).
- PN-2: search fires only when `query.trim()` is non-empty; otherwise the list call runs instead (`app/composables/useHistory.ts:22-26`).
- PN-3: delete/clear failures set `historyStore.error` and the error state replaces the list even if rows remain in state (`app/pages/history.vue:86-91`).
- PN-4: every field commit saves the whole `app` (or provider) object, so a concurrent external change is overwritten by the local snapshot (`app/composables/useSettingsPage.ts:81-105`).
- PN-5: `Saved` is shown even when the save response differs from the store's optimistic copy - the store is updated before the IPC resolves (`app/composables/useSettingsPage.ts:82-87`).
