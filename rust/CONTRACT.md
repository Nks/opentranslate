# CONTRACT: `opentranslate_core` public API

Crate `opentranslate_core` (dir `rust/app`, ADR-009). macOS calls it through UniFFI, the Linux GTK app calls it directly, `rust/harness` drives it over JSON lines for the parity replay (ADR-003). It replaces the IPC channel registry. No network use here; this file is a contract document, not Rust source.

Citations are `path:line` in this worktree (code) or `rust/research/<file>.md:<line>` (the behavior inventory opened for this run, which itself cites code). Strings in backticks are byte-exact from the cited source unless a "Characters" note below says otherwise.

## 1. Principles

**Wire fidelity.** The JSON the harness emits for a call equals what the Electron handler resolves with: same field names, same camelCase casing, same null-vs-absent, same error shape. Every DTO therefore carries the serde attributes that make it so (`rename_all = "camelCase"`; `skip_serializing_if` for fields the handlers omit rather than null; plain `Option` (serialized as `null`) for fields the handlers set to `null`). The parity comparison is per call: result JSON with object key order ignored and array order kept, plus the error category and the user-facing message text, where app-authored text compares exactly and any span taken from an underlying library or OS error compares by category only (ADR-003 as refined by ADR-011; the split rides on the `CoreError` fields, sections 6.1-6.2).

**Behavior shipped is the contract.** Port as-is, bugs included. The inventories' "Brief corrections" sections list shipped behavior that differs from `docs/`; the shipped behavior governs. Highlights carried into this contract: `history:delete` resolves `null` though the channel type says `void` (`ipc-storage.md:883-884`); `document:translate` resolves a real object though typed `| null` (`ipc-documents.md:758-762`); `save()`/`reset()` return and write the raw merged object, while `load()` returns the zod-stripped/transformed one, so `targetHistory` dedupe/cap-at-5 and unknown-key stripping are read-time effects, not write-time (`ipc-storage.md:742-745`).

**Security carried over (ADR-010).** The core never hands a secret to a UI: there is no `secrets:get`/get-secret on any boundary (`DECISIONS.md:55`). Secrets live only in a core-owned vault. Logs redact secrets and translation content. The clipboard is read only after an explicit quick-translate gesture. Every value crossing the boundary is validated in the core; file paths are screened in the core; no telemetry; no renderer/provider direct access (AGENTS.md Security Rules).

**Determinism.** Clock and ids are injected so runs are reproducible (ADR-003): history `createdAt`, secret `lastUpdated`, the settings quarantine stamp, the retention cutoff, the chord window, and the document `.partial` file name all come from injected dependencies, never the wall clock or process entropy.

**Characters.** Shipped strings contain U+2192 (`→`), U+2026 (`…`), and U+2014 (em dash). This document writes `→` and `…` directly. Where typing an em dash is forbidden, EVERY ` - ` separator quoted from a shipped string here stands for U+2014; the Rust string constants MUST copy the real code point from the cited code, not from this file. Spots confirmed in code: `shared/errors/format.ts:47` (`HINT_RE` splits on a space + em-dash (U+2014) + a space), the history-init failure message (`ipc-storage.md:611,796`; `electron/main/ipc-setup.ts:229`), the LibreTranslate HTTP error template (`ipc-translation.md:603`; `electron/providers/libretranslate/mapper.ts:158`), the redirect / network-error / response-interrupted / download-interrupted templates (`electron/services/http/provider-http.ts:131,143,213`, `electron/services/http/response-body.ts:41`), the Google token / project-id / api-key-mode templates (`electron/providers/google/auth.ts:90,105,124`), and the document output-write template (`electron/services/documents/output-file.ts:54`). Fidelity target is the byte in code.

## 2. Modules

| Module | One responsibility |
|---|---|
| `app_info` | runtime metadata: version string, platform string |
| `settings` | settings.json read/write/merge/validate/reset; picked credentials-file validation |
| `secrets` | store and look up provider secrets in an OS vault; report presence only |
| `history` | sqlite history rows, retention pruning, the enabled flag |
| `providers` | provider registry, descriptor DTOs, adapter activation on switch |
| `languages` | per-provider language cache + selection revalidation + catalog list |
| `translation` | latest-wins translate/cancel/detect orchestrator + shared provider HTTP + error mapping |
| `documents` | capability status, file inspect/allowlist, upload/download/atomic write, reveal target |
| `quick_translate` | accelerator parse/validate/format, the chord window, the clipboard-orchestration service |
| `errors` | shared categories, `CoreError` (carrying the ADR-011 app-text/underlying-detail split), the user-facing formatter, harness serialization |

Pure/stateless fns (`app_info`, shortcut parse/validate/format, `format_error`) are exported UniFFI functions. Everything holding shared state (active adapter, language cache, main `currentSelection`, document selection/`lastOutputPath`, the chord detector) is a method on a single UniFFI `Core` Object that owns the injected deps (section 8).

## 3. Per-IPC-channel

Channel strings verbatim from `electron/ipc/channels.ts:55-81`. Request/response shapes from `electron/ipc/channels.ts:106-296` and `electron/ipc/document-shapes.ts`. `async` marks I/O (file, vault, db, network, or an OS read). Error categories + the unique verbatim message per channel; the shared provider-HTTP catalogue is `ipc-translation.md:354-565` (see section 6 group T). UI-only steps (native file picker, reveal in Finder) become a core fn taking the path the UI chose, with a note on what the UI does.

### 3.1 app_info

| Channel | Core fn | async | In | Out | Returns errors | Side effects |
|---|---|---|---|---|---|---|
| `app:get-version` | `app_get_version()` | no | () | `String` | none | none |
| `app:get-platform` | `app_get_platform()` | no | () | `String` (`"darwin"`/`"linux"`, Node spelling) | none | none |

`app:get-version` value is the app version; the harness stubs it (Electron `app.getVersion()` is external, `ipc-storage.md:413-416`). `app:get-platform` maps `std::env::consts::OS` `macos` -> `"darwin"`, else pass through `linux` (`ipc-storage.md:424-425,813-814`).

### 3.2 settings, secrets, credentials picker

| Channel | Core fn | async | In | Out | Returns errors (category: message) | Side effects |
|---|---|---|---|---|---|---|
| `settings:get` | `settings_get()` | yes | () | `SettingsSnapshot` | none (every failure falls back to defaults, `ipc-storage.md:436`) | may rename corrupt `settings.json` to `settings.json.corrupted-<stamp>`; never creates a file |
| `settings:update` | `settings_update(patch)` | yes | `SettingsPatch` | `SettingsSnapshot` (raw merged) | `unknown`: `Invalid settings update at app.${path}: ${msg}` / `Invalid settings patch for provider "${id}": ${msg}`; `unknown` on fs errors | writes settings.json atomically via the serialized write chain; then re-applies shortcut + tray/close to live app state (note 1) |
| `settings:reset` | `settings_reset()` | yes | () | `SettingsSnapshot` (defaults) | `unknown` on fs errors | rewrites defaults to settings.json (file kept, not deleted); re-applies shortcut + tray/close; does NOT touch secrets/history/quarantine |
| `settings:pick-file` | `pick_credentials_file(path, validate)` | yes | `Option<String>`, `Option<CredentialProfile>` | `PickFileResponse` | none (in-band `validation`; dialog-layer rejections only) | reads the picked file, bounded by a pre-stat cap; writes nothing; no path persisted here |
| `secrets:set` | `secrets_set(req)` | yes | `SecretsSetRequest` | `SecretsSetResponse` (`stored` always `true`, `ephemeral` = vault unavailable at construction) | `unknown` on corrupt secrets.json (raw `SyntaxError`), on vault encrypt, on fs | creates/rewrites secrets.json (persisted mode only); never logs/echoes the secret |
| `secrets:test` | `secrets_test(req)` | yes | `SecretsTestRequest` | `SecretsTestResponse` | `unknown` on corrupt secrets.json | none (pure read); no secret material in output |

Note 1 (settings re-apply). On a successful `settings:update`/`settings:reset` the handler re-registers the quick-translate shortcut from `result.app.shortcuts.quickTranslate`/`quickTranslateEnabled` and re-applies `showTray`/`closeBehavior`; failures there also surface as `unknown` (`ipc-storage.md:472-479`, `main-process.md:214-219`). The core emits these as `CoreEvent` (section 7): `ApplyShortcuts { accelerator, enabled }`, `ApplyTray { show_tray }`, `ApplyCloseBehavior { behavior }` after the write resolves; the UI acts on them.

UI note for the picker: the native open dialog is UI-only. The UI runs it (validated mode filters to `[{name:"JSON",extensions:["json"]}]`; unvalidated mode passes the UI's own filters), then calls `pick_credentials_file` with the chosen path or `None` on cancel. Cancel -> `{ filePath: null }` with NO `validation` key (`ipc-storage.md:509-510`). Validated reads run in core: size cap `1_000_000` (`too-large`), stat/read error codes (`permission-denied`/`not-a-file`/`unreadable`), then `File is not valid JSON.` / `JSON root must be an object.` / `Missing required key(s): <list>.` (key order `client_email, private_key, project_id`; missing = absent/non-string/empty) (`ipc-storage.md:511-531`).

### 3.3 history

All six share the init-failure rule: if the DB could not open at startup, every call throws `unknown`: `History store is unavailable. better-sqlite3 failed to initialise: ${cause}. Reinstall (pnpm install) - postinstall rebuilds the native module against the current Electron ABI.` (the ` - ` separator is a U+2014 in code; `ipc-storage.md:605-614`).

| Channel | Core fn | async | In | Out | Returns errors (category) | Side effects |
|---|---|---|---|---|---|---|
| `history:add` | `history_add(input)` | yes | `HistoryAddRequest` | `Option<HistoryEntry>` (None when `historyEnabled` false) | `unknown` (init; binding/constraint errors) | one INSERT + retention PRUNE (read-time `historyRetentionMode`); reads settings |
| `history:list` | `history_list(req)` | yes | `HistoryListRequest` (`limit` def 50, `offset` def 0) | `Vec<HistoryEntry>` (`created_at DESC`) | `unknown` | none |
| `history:search` | `history_search(req)` | yes | `HistorySearchRequest` | `Vec<HistoryEntry>` (`limit` def 50, no offset) | `unknown` | none |
| `history:delete` | `history_delete(request)` | yes | `HistoryDeleteRequest { id: Option<Value> }` (loose; null or absent id is a silent no-op) | `()` -> harness JSON `null` (correction: actual `null`, not void) | `unknown` | `DELETE ... WHERE id = ?`; unknown id is a silent no-op |
| `history:clear` | `history_clear()` | yes | () | `()` | `unknown` | deletes every row; no VACUUM, settings untouched |
| `history:toggle` | `history_toggle(request)` | yes | `HistoryToggleRequest { enabled: Option<Value> }` (loose; a non-boolean fails in settings validation) | `()` | `unknown` (`Invalid settings update at app.historyEnabled: ...` on non-bool) | writes settings.json through the write chain; does NOT run re-apply (that is `settings:update`/`reset` only) |

`id` = lowercase UUIDv4 from the injected `IdSource`; `createdAt` = injected clock as `YYYY-MM-DDTHH:mm:ss.sssZ` (3 fractional digits, always `Z`) (`ipc-storage.md:595,753-758`). Search is SQL `LIKE` with the pattern `%<query>%` and NO `ESCAPE`: `%`/`_` act as live wildcards, ASCII-only case fold, non-string query coerced to text (`ipc-storage.md:351-359`). Retention runs after EVERY insert (`ipc-storage.md:365-373`).

### 3.4 providers, languages, translation

| Channel | Core fn | async | In | Out | Returns errors (category) | Side effects |
|---|---|---|---|---|---|---|
| `providers:list` | `providers_list()` | no | () | `Vec<ProviderDescriptorDto>` (`google` then `libretranslate`) | none | none |
| `provider:switch` | `provider_switch(req)` | yes | `ProviderSwitchRequest` | `ProviderSwitchResponse` | `internal_app_error`: `unknown provider "${id}"` (see 6.P for adapter errors, which do NOT throw) | replaces active adapter; on success caches languages; on adapter failure caches nothing, `languages: []`, all capabilities `false`, `error` = raw message; replaces main `currentSelection` |
| `provider:check` | `provider_check(provider_id)` | yes | `String` | `ProviderCheckResponse` (`languageCount`, `capabilities`, `error`) | `internal_app_error`: `unknown provider "${id}"` (see 6.P for adapter errors, which do NOT throw) | none: installs no adapter, caches no languages, changes no selection, does not cancel an in-flight translation |
| `language:list` | `language_list(req)` | yes | `LanguageListRequest` | `Vec<Language>` | see 6.P (only when refreshing the live adapter; cached-hit + unknown-provider never throw) | replaces cache entry only on a live refresh (branch 2) |
| `translation:translate` | `translate(input)` | yes | `TranslationInput` | `Option<TranslationOutput>` (None when superseded/cancelled) | `internal_app_error`: `no active provider adapter - call setAdapter before translate`; see 6.P | bumps sequence, cancels prior controller (bookkeeping only, socket not aborted); the provider still translated server-side |
| `translation:cancel` | `translate_cancel()` | no | () | `()` | none (idle is a no-op) | forgets current controller; the in-flight promise still resolves `null` later |
| `translation:detect` | `detect(text)` | yes | `String` | `LanguageDetectionResult` | `internal_app_error`: `no active provider adapter - call setAdapter before detect`; see 6.P | none; detect is not sequenced and not cancellable (overlapping detects both complete) |

`provider:switch` runs `GET /languages` then, on the LibreTranslate adapter, one extra `GET /frontend/settings` inside `getCapabilities` (`ipc-translation.md:610-617`); the Google adapter issues zero capability requests (`ipc-translation.md:106-114,510-514`). Revalidation rules (explicit source lost -> `{mode:"auto"}`; target lost -> first `supportsTarget` else `null`) at `ipc-translation.md:145-153`. `detectedSourceLanguage` is present only when the provider value is truthy; `rawMetadata` is never populated by either provider (`ipc-translation.md:203-208`).

The detect-collision auto-switch and `targetHistory` push are NOT core; they are UI-side on the translate response (section 7, note 2) (`ipc-translation.md:303-322`).

### 3.5 documents

| Channel | Core fn | async | In | Out | Returns errors (category) | Side effects |
|---|---|---|---|---|---|---|
| `document:status` | `document_status()` | yes | () | `DocumentStatus` | adapter errors as-is (e.g. `invalid_provider_response`, `endpoint_unreachable`) - a formats lookup failure REJECTS, never reports unsupported | one `GET /frontend/settings` probe; no cache, no selection/state change |
| `document:pick` | `document_select(path)` (post-dialog half) | yes | `String` | `DocumentPickResponse` | `internal_app_error` / `unsupported_document_type` (full file screening, section 6.D); provider-changed identity error | fresh formats probe inside inspect's `resolveTarget`; replaces the allowlist selection |
| `document:drop` | `document_select(path)` | yes | `String` (UI-resolved from the dropped file) | `DocumentPickResponse` | same as pick; payload guard `document:drop: invalid request payload` | same; a failed drop keeps the previous selection |
| `document:translate` | `document_translate(req)` | yes | `DocumentTranslateRequest` | `DocumentTranslateResponse` | see 6.D (allowlist, payload, service, upload/download, write) | re-probes formats, re-screens + re-reads bytes, uploads, downloads (origin-locked, post-decode caps), atomic-writes output; sets `lastOutputPath` only on success |
| `document:reveal` | `document_reveal_target()` | no | () | `String` (path) | `internal_app_error`: `document:reveal: no translated file to show yet` | none; the UI performs the Finder reveal on the returned path |

UI notes: `document:pick` is `document_status()` (for formats) + the UI's native open dialog (filters: one `All Files`/`["*"]` when no formats, else `Supported documents` with leading dots stripped + `All Files`) + `document_select(path)` on the chosen path, or the UI represents a cancel as `null` itself (`ipc-documents.md:91-104`). `document:drop`: the UI resolves the dropped file's path; a path-less item (e.g. a text fragment) is handled UI-side and never reaches core. `document:reveal`: core returns the last successful output path; reveal reads it, surviving later failures/provider switches/new selections (`ipc-documents.md:248-264`). The output name rule is `<dir>/<name>.<targetLanguage>.translated<ext>` from the realpath, ext case preserved, target replaced with no collision check (`ipc-documents.md:212-221,471-487`). `document:select` appears inside two error strings although it is not a channel; copy verbatim (`ipc-documents.md:110,653`).

## 4. Types

Rust with serde. UniFFI form in the right column; Swift differences noted. All DTO field names are camelCase on the wire via `#[serde(rename_all = "camelCase")]`; not repeated on each block.

```rust
// app_info: free functions, no DTO.

// settings.rs - the full settings file shell and the app slice.
// AppSettings carries unknown app.* keys verbatim (trap 4): save() writes them and
// the response returns them; load() strips them. A flattened map preserves that.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub launch_at_startup: bool,
    pub theme: Theme,
    pub default_target_language: Option<String>,     // null allowed
    pub debounce_ms: f64,                              // JS double; integer check at validate
    pub history_enabled: bool,
    pub history_retention_mode: HistoryRetentionMode,
    pub show_tray: bool,
    pub close_behavior: CloseBehavior,
    pub shortcuts: ShortcutsSettings,
    pub advanced: AdvancedSettings,
    pub active_provider: ActiveProviderSelection,
    pub target_history: Vec<String>,
    #[serde(flatten)]
    pub unknown: serde_json::Map<String, serde_json::Value>,
}
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct ShortcutsSettings { pub quick_translate: String, pub open_main: String, pub quick_translate_enabled: bool }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct AdvancedSettings { pub request_timeout_ms: f64 }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct ActiveProviderSelection { pub provider_id: Option<String>, pub source_selection: SourceLanguageSelection, pub target_language: Option<String> }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct SettingsSnapshot { pub app: AppSettings, pub providers: serde_json::Map<String, serde_json::Value> }
// update patch: whole nested objects must be supplied (shallow merge); unknown
// top-level patch keys ignored; both keys optional.
#[derive(Serialize, Deserialize, Clone, Debug, Default)] #[serde(rename_all="camelCase")]
pub struct SettingsPatch { pub app: Option<serde_json::Value>, pub providers: Option<serde_json::Map<String, serde_json::Value>> }
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum Theme { #[serde(rename="system")] System, #[serde(rename="light")] Light, #[serde(rename="dark")] Dark }
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum HistoryRetentionMode { #[serde(rename="forever")] Forever, #[serde(rename="last-30-days")] Last30Days, #[serde(rename="last-100-entries")] Last100Entries }
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum CloseBehavior { #[serde(rename="ask")] Ask, #[serde(rename="hide")] Hide, #[serde(rename="quit")] Quit }
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum CredentialProfile { #[serde(rename="google-service-account")] GoogleServiceAccount }

// picked credentials file (settings:pick-file); validation is ABSENT unless the
// flow ran a validation; filePath null on cancel.
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct PickFileResponse { pub file_path: Option<String>, #[serde(skip_serializing_if="Option::is_none")] pub validation: Option<PickFileValidation> }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct PickFileValidation { pub ok: bool, #[serde(skip_serializing_if="Option::is_none")] pub error: Option<String> }

// secrets.rs - write-only vault, never a value back to a UI.
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct SecretsSetRequest { pub provider_id: String, pub secret: String }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct SecretsSetResponse { pub stored: bool, pub ephemeral: bool }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct SecretsTestRequest { pub provider_id: String }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct SecretsTestResponse { pub present: bool, pub last_updated: Option<String> } // null when absent

// history.rs
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct HistoryEntry { pub id: String, pub source_text: String, pub translated_text: String, pub source_language_code: String, pub target_language_code: String, pub provider: String, pub created_at: String } // provider: any string, NOT validated to the registry (correction BC: store validates nothing)
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct HistoryAddRequest { pub source_text: String, pub translated_text: String, pub source_language_code: String, pub target_language_code: String, pub provider: String }
#[derive(Serialize, Deserialize, Clone, Debug, Default)] #[serde(rename_all="camelCase")]
pub struct HistoryListRequest { #[serde(skip_serializing_if="Option::is_none")] pub limit: Option<f64>, #[serde(skip_serializing_if="Option::is_none")] pub offset: Option<f64> }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct HistorySearchRequest { pub query: String, #[serde(skip_serializing_if="Option::is_none")] pub limit: Option<f64> }

// providers.rs
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct ProviderSwitchRequest { pub provider_id: String }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct ProviderSwitchResponse { pub languages: Vec<Language>, pub capabilities: ProviderCapabilities, pub selection: Selection, pub error: Option<String> } // error always present on the wire (null on success)
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct Selection { pub source: SourceLanguageSelection, pub target: Option<String> }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct ProviderCapabilities { pub text_translation: bool, pub language_detection: bool, pub supported_languages_discovery: bool, pub document_translation: bool }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct ProviderDescriptorDto { pub id: String, pub display_name: String, pub description: String, pub settings_fields: Vec<ProviderSettingsField>, pub secret_fields: Vec<ProviderSecretField> }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct ProviderSettingsField { pub key: String, pub label: String, #[serde(skip_serializing_if="Option::is_none")] pub description: Option<String>, #[serde(skip_serializing_if="Option::is_none")] pub placeholder: Option<String>, pub r#type: ProviderFieldType, #[serde(skip_serializing_if="Option::is_none")] pub enum_options: Option<Vec<ProviderFieldEnumOption>>, pub required: bool, pub group: ProviderFieldGroup, #[serde(skip_serializing_if="Option::is_none")] pub depends_on: Option<ProviderFieldDependency>, #[serde(skip_serializing_if="Option::is_none")] pub validate: Option<CredentialProfile> }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct ProviderSecretField { pub key: String, pub label: String, #[serde(skip_serializing_if="Option::is_none")] pub description: Option<String>, #[serde(skip_serializing_if="Option::is_none")] pub placeholder: Option<String>, pub required: bool }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct ProviderFieldEnumOption { pub value: String, pub label: String }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct ProviderFieldDependency { pub key: String, pub equals: serde_json::Value }
#[derive(Serialize, Deserialize, Clone, Copy, Debug)] pub enum ProviderFieldGroup { #[serde(rename="general")] General, #[serde(rename="advanced")] Advanced }
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum ProviderFieldType { #[serde(rename="string")] String, #[serde(rename="text")] Text, #[serde(rename="number")] Number, #[serde(rename="boolean")] Boolean, #[serde(rename="enum")] Enum, #[serde(rename="url")] Url, #[serde(rename="file-path")] FilePath }

// languages.rs (catalog type)
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct Language { pub code: String, pub name: String, pub provider_code: String, pub supports_source: bool, pub supports_target: bool }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct LanguageListRequest { pub provider_id: String }

// translation.rs
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct TranslationInput { pub text: String, pub source: SourceLanguageSelection, pub target_language: String, #[serde(skip_serializing_if="Option::is_none")] pub format: Option<String>, #[serde(skip_serializing_if="Option::is_none")] pub timeout_ms: Option<f64> } // format forwarded verbatim (unvalidated at runtime); timeout_ms does nothing (trap 14)
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct TranslationOutput { pub translated_text: String, #[serde(skip_serializing_if="Option::is_none")] pub detected_source_language: Option<String>, pub provider: String, #[serde(skip_serializing_if="Option::is_none")] pub raw_metadata: Option<serde_json::Value> } // rawMetadata never set
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct LanguageDetectionResult { pub detected_language: String, #[serde(skip_serializing_if="Option::is_none")] pub confidence: Option<f64> }

// shared selection union (internally tagged on mode)
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(tag="mode", rename_all="lowercase")]
pub enum SourceLanguageSelection { #[serde(rename="auto")] Auto, #[serde(rename="explicit")] Explicit { code: String } }

// documents.rs
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct DocumentStatus { pub supported: bool, pub formats: Vec<String>, pub message: String } // producer always fills all three (ipc-documents.md:46-48)
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct DocumentPickResponse { pub file_path: String, pub file_name: String, pub extension: String }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")]
pub struct DocumentTranslateRequest { pub file_path: String, pub source_language: SourceLanguageSelection, pub target_language: String }
#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct DocumentTranslateResponse { pub output_path: String, pub provider: String }
```

Quick-translate types (section 7) and the error types (section 6) are defined there.

| DTO / enum | UniFFI form | Swift / binding difference |
|---|---|---|
| `AppSettings`, `SettingsSnapshot`, `SettingsPatch`, `ProviderDescriptorDto` + field sub-structs, `ProviderSwitchResponse`, `Selection`, `ProviderCapabilities`, `Language`, `TranslationInput`/`Output`, `LanguageDetectionResult`, `HistoryEntry` + request types, all `Secrets*`, `PickFileResponse`, `Document*` | `Record` | field names become lowerCamelCase Swift properties; `Option<T>` -> `T?`; `Vec<T>` -> `[T]`; `serde_json::Value`/Map -> an opaque `Map` the generated map type (flatten maps round-trip only through the harness, not UniFFI - see note) |
| `SourceLanguageSelection` | `Enum` (UniFFI `enum` with associated data -> Rust `enum`/Swift `enum` with payloads) | internally-tagged serde is harness-only; UniFFI tags by variant name, so `Auto`/`Explicit(code)`; the wire `{"mode":...}` is produced by the harness serde, not by UniFFI |
| `Theme`, `HistoryRetentionMode`, `CloseBehavior`, `ProviderFieldGroup`, `ProviderFieldType`, `CredentialProfile` | `Enum` (flat) | hyphenated values (`last-30-days`, `file-path`, `google-service-account`) cannot be Rust identifiers; they live as serde renames for the harness. For UniFFI/Swift the variant carries the plain name and the string value is reconstructed by the core when serializing the file |
| `CoreError` (section 6) | `Error`, every variant wrapping one `ErrorParts` `Record` | one UniFFI error enum; the UIs read `message` plus `category_id`/`error_name` exactly as the renderer reads them today, so `app_text` and `detail` are two extra fields Swift can ignore (they exist for the harness line, 6.2); throws on `Err` |
| `Core`, the `Core` methods | `Object` | one instance, kept alive by the UI for its lifetime |
| `CoreEvents`, `Clipboard`, injected deps (section 7, 8) | callback interface (foreign trait) | keep a strong reference to the Swift implementation for its whole life (stale handle -> `unexpectedStaleHandle`) |

Async note for the table: exported `async fn`s arrive in Swift as plain `async` functions with no cancellation wiring (`macos-app.md:24`); a UI cancels through `translate_cancel()`, never by cancelling the Swift `Task` (section 5).

serde flatten maps (`AppSettings.unknown`, `SettingsSnapshot.providers`) are a JSON-only device for the settings file contract; they are NOT exported over UniFFI. Over FFI the settings snapshot's `providers` is passed as a string of serialized JSON (or a dedicated typed slice) - the flatten trick exists only so the harness emits byte-faithful JSON. Recommended FFI form: `providers: String` holding the JSON object text, deserialized by the UI only for display.

## 5. Async and UniFFI runtime

Exported I/O fns are `async fn` under `#[uniffi::export(async_runtime = "tokio")]` (`macos-app.md:22`); the tokio runtime stays the core's private business, the Swift side drives each future (`macos-app.md:22`). UniFFI carries no cancellation: the book states "We don't directly support cancellation in UniFFI even when the underlying platforms do. You should build your cancellation in a separate, library specific channel; for example, exposing a cancel() method that sets a flag that the library checks periodically", and the shipped Swift wrapper template `Async.swift` contains no `withTaskCancellationHandler` and no `rust_future_cancel` call - cancelling a Swift `Task` around an exported async call does nothing on the Rust side (`macos-app.md:24`; verified 2026-11-30 against https://mozilla.github.io/uniffi-rs/latest/futures.html and https://raw.githubusercontent.com/mozilla/uniffi-rs/main/uniffi_bindgen/src/bindings/swift/templates/Async.swift , `macos-app.md:242-247`).

Cancellation is therefore explicit: a UI cancels by calling `translate_cancel()` - the core fn for `translation:cancel` (section 3.4), sync, returns immediately, idle is a no-op. The core marks the in-flight request stale, the shipped controller abort + forget (`electron/services/translation/orchestrator.ts:26-31`); the abandoned call still runs to completion and its result resolves as the shipped stale result `None` - `null` on the harness line, never an error (`electron/services/translation/orchestrator.ts:50-58`). No network abort: no adapter forwards an `AbortSignal` to its http client, although the client inputs accept one (`ipc-translation.md:264-272`; `electron/providers/google/http-client.ts:44`, `electron/providers/libretranslate/http-client.ts:49`), so the provider request still completes server-side (ADR-012, `DECISIONS.md:75`). Swift may still cancel its own `Task` to stop waiting for the abandoned result; the core does not rely on that and never varies behavior on it (`macos-app.md:41`).

The drop-safety audit stays: a Rust future can still be dropped mid-flight for reasons other than cancel, e.g. the app quitting, so every exported async fn must leave no half-written history row or half-picked document job behind (`macos-app.md:47`).

## 6. Errors

### 6.1 `CoreError` and categories

```rust
// Every error carries the shipped string plus the ADR-011 split of that string.
#[derive(uniffi::Record, Debug, Clone)] #[serde(rename_all="camelCase")]
pub struct ErrorParts {
    pub name: String,             // "AppError" for the ten categories; else the thrown error's name
    pub message: String,          // the shipped string, byte-exact
    pub app_text: String,         // the app-authored span(s) of message
    pub detail: Option<String>,   // the span whose text came from a caught underlying library/OS error
}

#[derive(uniffi::Error, Debug, thiserror::Error)]
pub enum CoreError {
    // shared categories (ids verbatim, shared/types/errors.ts:1-12)
    #[error("{0.name}: {0.message}")] NetworkUnavailable(ErrorParts),        // name "AppError"
    #[error("{0.name}: {0.message}")] EndpointUnreachable(ErrorParts),
    #[error("{0.name}: {0.message}")] TlsError(ErrorParts),
    #[error("{0.name}: {0.message}")] AuthenticationFailure(ErrorParts),
    #[error("{0.name}: {0.message}")] UnsupportedLanguage(ErrorParts),
    #[error("{0.name}: {0.message}")] UnsupportedDocumentType(ErrorParts),
    #[error("{0.name}: {0.message}")] QuotaExceeded(ErrorParts),
    #[error("{0.name}: {0.message}")] RateLimited(ErrorParts),
    #[error("{0.name}: {0.message}")] InvalidProviderResponse(ErrorParts),
    #[error("{0.name}: {0.message}")] InternalAppError(ErrorParts),
    // the bucket safeHandler assigns when a throw carries no category
    // (every settings/secrets/history error; the normalizeLanguage plain Error)
    #[error("{0.message}")] Unknown(ErrorParts),
}
impl CoreError {
    pub fn parts(&self) -> &ErrorParts;
    pub fn category_id(&self) -> &'static str { /* "network_unavailable" ... "unknown" */ }
    pub fn error_name(&self) -> &str { /* "AppError" for the ten; parts.name for Unknown */ }
}
impl ErrorParts {
    // templates 6.4 leaves unmarked: detail None, app_text == message
    pub fn app(name: &str, message: &str) -> ErrorParts;
    // templates 6.4 marks [detail]: the throw site owns message's exact bytes
    pub fn with_detail(name: &str, message: &str, app_text: &str, detail: &str) -> ErrorParts;
}
```

Rules for the split (ADR-011):
- `message` is what ships. The UIs and `format_error` (6.3) read only `message`, `category_id()` and `error_name()`, so the bytes they see are unchanged from today. Nothing reassembles `message` from the parts: each throw site formats `message` itself, so the shipped string never depends on how the split is drawn.
- `detail` is the exact span of `message` whose text the app took from a caught underlying library or OS error (`err.message`, `String(err)`, or a library/OS error code). `None` when the throw's template has no such span; then `app_text == message`.
- When `detail` is `Some`, `app_text` is `message` with that span deleted, and for the two shipped templates whose span sits mid-message (history init, `electron/main/ipc-setup.ts:228`; document output write, `electron/services/documents/output-file.ts:54`) `app_text` is the two remaining app spans joined in order. Both implementations derive it at their own throw site, so the value is identical without a shared position field.
- A throw the app never authored (raw `SyntaxError` out of `JSON.parse`, a raw `fs` error) carries `app_text` = `""` and `detail` = the whole message; `name` holds `SyntaxError` / `Error`.
- Interpolated values that are app data or provider-response data (a provider id, an HTTP status, a zod path label, a format list, a byte cap) are NOT `detail`: the fake providers script them, so they are deterministic and stay inside `app_text`, compared exactly. Section 6.4 marks every real `detail` site.
- `ErrorParts.detail` is unrelated to `FormattedError.detail` (6.3, the category-prefixed full text); same word, different field, do not merge them.
- No new secret exposure (ADR-010): `safeHandler` already sends the whole `message` to the caller today, so `detail` is text the shipped app already transmits.

Category ids and their code names (`shared/types/errors.ts:1-12`): `network_unavailable`/`NetworkUnavailable`, `endpoint_unreachable`/`EndpointUnreachable`, `tls_error`/`TlsError`, `authentication_failure`/`AuthenticationFailure`, `unsupported_language`/`UnsupportedLanguage`, `unsupported_document_type`/`UnsupportedDocumentType`, `quota_exceeded`/`QuotaExceeded`, `rate_limited`/`RateLimited`, `invalid_provider_response`/`InvalidProviderResponse`, `internal_app_error`/`InternalAppError`. Note `network_unavailable` and `tls_error` never appear on the provider channels: the shared HTTP kernel wraps every transport throw as `endpoint_unreachable` (`ipc-translation.md:374-378,845`); keep them in the enum for the shared surface only.

### 6.2 Serialization to the harness, exactly as safe-handler sends errors

`safeHandler` (`electron/services/ipc/safe-handler.ts:26-41`) turns any throw into `new Error(\`[${category}] ${name}: ${message}\`)` (stack appended only in dev), dropping `cause`. The harness drives main handlers directly, so the comparison point is THIS string, not the Electron `Error invoking remote method ...` / preload `[channel]` wrapping (those never appear at the handler boundary, `ipc-storage.md:704-706`). The error response line therefore carries the parts, the ADR-011 split, and the rendered string. First line: a template with no underlying span (`app_text` = `message`, `detail` null). Second line: the transport template, which appends a caught error's message (`electron/services/http/provider-http.ts:131`); `<underlying text>` is a placeholder for whatever that error said, never a fixed byte string:

```json
{"t":"error","id":7,"category":"rate_limited","name":"AppError","message":"libretranslate: http 429 - Too Many Requests","app_text":"libretranslate: http 429 - Too Many Requests","detail":null,"rendered":"[rate_limited] AppError: libretranslate: http 429 - Too Many Requests"}
{"t":"error","id":8,"category":"endpoint_unreachable","name":"AppError","message":"libretranslate: network error - <underlying text>","app_text":"libretranslate: network error - ","detail":"<underlying text>","rendered":"[endpoint_unreachable] AppError: libretranslate: network error - <underlying text>"}
```

Rules: `name` is `"AppError"` for the ten categories, else the thrown error's name (settings/secrets/history use `"Error"`; a corrupt secrets file is `"SyntaxError"`). A non-AppError throw renders `[unknown] <Name>: <message>` (`ipc-storage.md:683-698`). `app_text` and `detail` come straight from `ErrorParts` (6.1); `detail` is JSON `null` when the template embeds no underlying span. Comparison per ADR-011: `category`, `name` and `app_text` compare exactly, and `detail` compares as `null` versus non-`null` only; `message` and `rendered` compare exactly only where `detail` is `null` and are carried for humans otherwise (a Node `ECONNREFUSED` string is not a byte the Rust side can be held to). For every ` - ` separator inside `message`/`app_text`/`rendered` the shipped byte is U+2014; copy it from code (section 1 Characters).

### 6.3 Formatter (core-owned, so UIs and parity share one copy)

`format_error(err) -> FormattedError` reproduces `shared/errors/format.ts:79-103`: category prefix `/^\[([a-z_]+)\]\s*/`, strip a leading `AppError:`, `detail` = the category-prefixed string, `short` = friendly text + (space + provider hint when the em-dash (U+2014) separator is present), unknown category -> the `internal_app_error` friendly text with `category: "unknown"`. The friendly text, label, and unknown label per category (verbatim from `shared/errors/format.ts:5-41`):

| id | friendly (`short` base) | label |
|---|---|---|
| `network_unavailable` | `No network connection. Check your internet and try again.` | `Network unavailable` |
| `endpoint_unreachable` | `Could not reach the translation provider. Check the endpoint URL in Settings.` | `Endpoint unreachable` |
| `tls_error` | `TLS certificate problem with the provider. Verify the certificate or enable self-signed TLS for this provider.` | `TLS certificate error` |
| `authentication_failure` | `Provider rejected the credentials. Check Settings -> Providers.` | `Authentication failed` |
| `unsupported_language` | `The selected language is not supported by this provider.` | `Unsupported language` |
| `unsupported_document_type` | `This file type is not supported for translation.` | `Unsupported document type` |
| `quota_exceeded` | `Translation quota exceeded for this provider.` | `Quota exceeded` |
| `rate_limited` | `Provider rate-limited the request. Wait a moment and retry.` | `Rate limited` |
| `invalid_provider_response` | `Provider returned an unexpected response.` | `Invalid provider response` |
| `internal_app_error` | `Something went wrong. See details for the underlying error.` | `Internal app error` |
| (unknown) | `Something went wrong. See details for the underlying error.` | `Unknown error` |

(`Check Settings -> Providers.` is `Settings → Providers.` in code; U+2192, reproduced.)

```rust
#[derive(uniffi::Record)] #[serde(rename_all="camelCase")]
pub struct FormattedError { pub short: String, pub detail: String, pub category: String } // category may be "unknown"
```

### 6.4 Verbatim error message catalogue (grouped by channel)

Settings/secrets/history groups have NO category on the throw, so each renders `[unknown] ...` (`ipc-storage.md:394-401`).

**Detail marks.** A line tagged `[detail]` embeds text the app took from a caught underlying library or OS error; that span is `ErrorParts.detail` and the rest is `app_text` (6.1, compared per ADR-011 as `app_text` exact / `detail` by category). An untagged line has `detail` null and `app_text` = `message`. Interpolations of app or provider data (a provider id, an HTTP status, a path label, a format list, a byte cap) are not `[detail]`, because the fake providers script them and they stay compared exactly.

Group S (storage):
- `settings:update`: `Invalid settings update at app.${pathLabel}: ${zodMessage}` (first zod issue; `pathLabel` = dotted path or `unknown`) - `ipc-storage.md:251-255`, `electron/services/settings/store.ts:319-321`. `[detail]` = the zod issue message from `: ` on (`issue?.message`, a zod library string); `app_text` runs through `: ` and keeps `pathLabel` (`issue?.path.join('.')`, `store.ts:319`); open point 3 already pins the tail as version-pinned.
- provider slice reject: `Invalid settings patch for provider "${id}": ${zodMessage}` - `ipc-storage.md:463-464`, `store.ts:87-89,103-105`. `[detail]` = the zod issue message from `: ` on, or the literal `unknown` when `issues[0]` is absent.
- secrets corrupt file: raw `SyntaxError` from `JSON.parse`, no quarantine/fallback - `ipc-storage.md:289-292,787`. `[detail]` = the whole message; `app_text` = `""`, `name` = `SyntaxError`.
- settings/secrets fs write failures: `mkdir` and the atomic write run with no catch (`store.ts:324-327`, `electron/services/secrets/vault.ts:90-94`), so the raw Node `fs` error propagates. `[detail]` = the whole message; `app_text` = `""`, `name` = `Error`.
- history init failure: the long message in section 3.3 (`electron/main/ipc-setup.ts:222-229`). `[detail]` = `${cause}`, the better-sqlite3 init error's message, a MID-MESSAGE span; `app_text` = the `...failed to initialise: ` span plus the `Reinstall (pnpm install) - postinstall ... ` tail joined in that order.

Group P (provider HTTP, shared by `provider:switch`'s `error` string, `language:list`, `translate`, `detect`), templates from `ipc-translation.md:354-608`:
- redirect: `${providerId}: endpoint answered with a redirect (HTTP ${status}) - Redirects are not followed; use the final URL as the endpoint in Settings.` -> `endpoint_unreachable` (`provider-http.ts:111-113,137-145`; code `provider-http.ts:143`). No `[detail]`: `${status}` is the provider response status, not a caught error.
- transport: `${providerId}: network error - ${message}` -> `endpoint_unreachable` (`provider-http.ts:125-135`). `[detail]` = the caught transport error's text (`String((err as Error).message ?? err)`, `provider-http.ts:131`); `app_text` ends after the separator + space.
- body > 1 MiB: `${providerId}: response body exceeds 1048576 bytes` (`${MAX_JSON_BODY_BYTES}`, a core constant, no `[detail]`); interrupted: `${providerId}: response interrupted - ${message}` -> `[detail]` = the caught stream error's text (`response-body.ts:36-43`); bad JSON: `${providerId}: response body is not valid JSON` - the parse error text is NOT interpolated (`response-body.ts:54-59`), so no `[detail]` (`response-body.ts`).
- download not same-origin: `${providerId}: download URL is not on the configured endpoint origin`; oversize: `${providerId}: downloaded file exceeds ${maxBytes} bytes` (a core/setting cap, no `[detail]`); interrupted: `${providerId}: download interrupted - ${message}` -> `[detail]` = the caught stream error's text (`provider-http.ts:207-217`) (`provider-http.ts`).
- google missing data: `google: /v2/languages response missing data.languages`, `google: /v2 response missing data.translations`, `google: /v2 translation entry missing translatedText`, `google: /v2/detect response missing detections`, `google: /v2/detect row empty`, `google: /v2/detect row missing language` (`ipc-translation.md:466-485`).
- google http: `google: ${span}` where span = body `error.message` else `http ${status}`; status/category map at `ipc-translation.md:486-505`. NOT `[detail]`: the span is provider-authored body text the fake scripts, so it stays in `app_text` and compares exactly. (The shipped local name for this span is `detail`; it is not `ErrorParts.detail`.)
- google auth: `google: no access token returned by auth client` - a literal `AppError` (`electron/providers/google/auth.ts:72-75`) rethrown untouched by the catch (`auth.ts:80-82`), no `[detail]`; `google: failed to obtain access token - ${message}` -> `[detail]` = the `google-auth-library` error's message, taken at `auth.ts:84-86` and appended at `auth.ts:88-92`; `google: failed to read project id - ${message}` -> `[detail]` = the same shape (`auth.ts:99-101,103-107`); `google: api-key mode does not issue bearer tokens - caller must use the ?key= query parameter` - a literal (`ipc-translation.md:435-447`).
- libre missing fields: `libretranslate: /languages response must be an array`, `libretranslate: /detect response must be a non-empty array`, `libretranslate: /detect response missing language field`, `libretranslate: /translate response missing translatedText`, `libretranslate: /frontend/settings response must be an object`, `libretranslate: /translate_file response missing translatedFileUrl` (`ipc-translation.md:561-593`).
- libre http: `libretranslate: http ${status} - ${truncate(detail)}` (separator U+2014 in code, `electron/providers/libretranslate/mapper.ts:158`) -> category via the document-rejection regex first, then the status map (`ipc-translation.md:597-608`). NOT `[detail]`: `${status}` and the body-derived span (body string, else `body.error`, else the literal `unknown`; `mapper.ts:171-187`) are provider data the fake scripts.
- detail truncation: >200 chars -> first 200 + `…` (U+2026) (`ipc-translation.md:490,857`); the shipped helper is `truncateProviderDetail` and it only feeds the two untagged provider lines above, so truncated text always sits inside `app_text`.
- normalizeLanguage: `normalizeLanguage: providerCode must be non-empty` / `normalizeLanguage: name must be non-empty` - a plain Error, renders `[unknown] Error: ...` (`ipc-translation.md:626-629`).

Group D (documents) from `ipc-documents.md:232-240,364-377` (the separators are U+2014 em dashes as in the TypeScript; the research file prints ` - `):
- `document:translate: invalid request payload` / `document:drop: invalid request payload` (`internal_app_error`).
- `document:translate: file was not selected through the document picker` (`internal_app_error`).
- `document:translate: the provider changed since the file was selected — Select the file again.` / `document:select: the provider changed while the file was being checked — Select the file again.` (`internal_app_error`).
- `document:reveal: no translated file to show yet` (`internal_app_error`).
- `no active provider adapter` (`internal_app_error`); `provider "${id}" does not support document translation` (`unsupported_document_type`).
- `document: translation failed unexpectedly` (non-AppError) (`internal_app_error`). No `[detail]`: the underlying error rides as `cause` only (`electron/services/documents/service.ts:99`) and `safe-handler.ts:38` drops `cause`, so no foreign text reaches the line.
- file screening: `document: network paths are not supported — Copy the file to a local folder.` (`unsupported_document_type`); `document: file path must be absolute` (`internal_app_error`); `document: file could not be opened — Pick the file again.` (`internal_app_error`); `document: file changed while it was being opened — Pick the file again.` (`internal_app_error`); `document: not a regular file — Pick a document file.` (`unsupported_document_type`); `document: file is empty — Pick a non-empty document.` (`unsupported_document_type`); `document: file is too large — Maximum size is 50 MiB.` (`unsupported_document_type`); `document: unsupported file type "${ext}" - Supported formats: ${list}` (or `without extension` for no ext) (`unsupported_document_type`). No `[detail]` in this group except the output-write line below: the interpolations are app data (a realpath extension, the formats list, a provider id, a fixed size label).
- FFI-only, core-authored: `Invalid settings patch JSON at <label>: <serde text>` (name `Error`, category unknown, `[detail]` = the serde text): the macOS app passes a settings patch as a JSON string (section 4), which Electron's IPC never did, so a malformed string has no TypeScript counterpart and is unreachable from the replay.
- FFI-only, core-authored: `Core runtime is unavailable: <tokio text>` (name `Error`, category unknown, `[detail]` = the tokio text): the macOS bridge could not build its own runtime; unreachable from the replay.
- core-authored texts (no TypeScript counterpart; each a deliberate difference, ADR-016): `Settings can't be saved: the settings file could not be read.` and `Settings can't be saved: they were written by a newer version of OpenTranslate.` (`internal_app_error`, read-only settings, S21); `Unknown provider: <id>` (validation, providerId at the boundary, with the provider registry wiring); `libretranslate: adapter built without a validated provider settings slice` and `google: adapter built without a validated provider settings slice` (`internal_app_error`, unreachable through the app: the store replaces bad slices with defaults).
- output write: `document: could not save the translated file (${code}) — Check that the folder is writable and has free space.` (`internal_app_error`; code or `unknown`; path never echoed). `[detail]` = the parenthesised `${code}` span, the fs error's `code` property or the literal `unknown` (`electron/services/documents/output-file.ts:54`, `ipc-documents.md:482-484`) - a MID-MESSAGE span between literal parens, so `app_text` keeps both parens: `document: could not save the translated file () — Check that the folder is writable and has free space.`

## 7. Events (core -> UI) and inputs (UI -> core)

Core -> UI is a UniFFI callback interface (foreign trait), registered once at start:

(UniFFI 0.33 spelling, verified 2026-12-01 in uniffi_macros-0.33.0/src/export/attributes.rs:20-28: a foreign trait is `#[uniffi::export(rust, foreign)]` on the trait, behind the core's `ffi` feature; `with_foreign` and `callback_interface` are deprecated aliases. The `derive(uniffi::CallbackInterface)` lines below are the older spelling of the same thing.)

```rust
#[derive(uniffi::CallbackInterface)]
pub trait CoreEvents: Send + Sync {
    fn on_quick_translate_text(&self, text: String); // replaces webContents.send('quick-translate:text') (main-process.md:271)
    fn on_window_close_request(&self);               // replaces event channel window:close-request
    fn apply_shortcuts(&self, accelerator: String, enabled: bool); // settings re-apply (note 1)
    fn apply_tray(&self, show_tray: bool);
    fn apply_close_behavior(&self, behavior: String);
}
#[derive(uniffi::CallbackInterface)]
pub trait Clipboard: Send + Sync { fn read_text(&self) -> String; } // core calls ONLY after an explicit chord (ADR-010)
```

Callback rule (2026-12-01): the core invokes `CoreEvents` methods while it holds the lock that keeps settings writes and their events in one order (rust/app/src/core/settings.rs). A UI implementation returns at once and never calls back into `Core` from inside a callback: the macOS app hops to its main actor and the GTK app to its main context asynchronously (`DispatchQueue.main.async` / `glib::idle_add_once`), then reads whatever it needs. A callback that waits on a `Core` call deadlocks.

Note: no `document:cancel` and no document-progress percent/stage exist; the shipped documents UI shows an indeterminate spinner + one status line only, so the core emits no progress events (`ipc-documents.md:36-37`, `ui-screens.md:328,456`).

UI -> core (methods on `Core`):

```rust
// chord window: the UI owns the OS key tap and forwards normalized keydowns; the
// core matches against the parsed accelerator, runs the 500ms window on the
// injected clock, and on a chord schedules the delayed clipboard read (100ms) via
// the Clipboard trait, trims, skips empty, else emits on_quick_translate_text.
pub struct KeyEvent { pub key: String, pub meta: bool, pub ctrl: bool, pub alt: bool, pub shift: bool }
impl Core {
    fn chord_key_down(&self, ev: KeyEvent);                       // core stamps now() from the injected Clock
    fn set_shortcut(&self, accelerator: String, enabled: bool) -> Result<(), String>; // reason on failure (registrar messages)
    fn chord_capability(&self) -> ChordCapability;
    fn window_close_response(&self, choice: CloseChoice, remember: bool);
    // tray Quick Translate entry = same chord-then-clipboard flow, no delay:
    fn quick_translate_now(&self);
}
#[derive(uniffi::Enum)] pub enum ChordCapability { NativePassive, PortalSingle, None }
```

Quick-translate in the core (2026-12-01), settling the sketch above:
- The quick-translate text event is its own callback trait, `QuickTranslateEvents::on_quick_translate_text(text)`, registered once through `Core::set_quick_translate_events`, not a `CoreEvents` method (2026-12-01, from the implementation: UniFFI 0.33 rejects a default method body on an exported callback trait, and a required one would change every existing `CoreEvents` implementer). The callback rule above applies to it too.
- `Core::set_clipboard(Arc<dyn Clipboard>)` registers the clipboard once at start (no `CoreDeps` field, so the harness and the apps add it without changing their deps); without one, a chord reads nothing and emits nothing.
- `set_shortcut(accelerator, enabled)` checks the accelerator with the registrar's constraints and, on success, becomes the accelerator `chord_key_down` matches; on failure it returns the registrar's reason and the previous accelerator stays active (quick-translate-controller.ts:169-180). Disabled means `chord_key_down` ignores every key. The OS key hook, the Accessibility gate and the failure dialogs stay in the apps.
- `set_shortcut` checks the grammar and the registrar's modifier constraints; the registrar's key-support check (uiohook's key map, quick-translate-registrar.ts:71-85) is a property of the OS key path, so it moves to the apps, each against its own hook (2026-12-01, ADR-016 deliberate difference: the core accepts an accelerator today's app rejects as `Unsupported key "<key>" for global shortcut`, and the app answers that check).
- The UI forwards keydowns serially from its one key tap (`chord_key_down` is not meant to be called concurrently: two concurrent calls could stamp out of order).
- (As built, 2026-12-01.) `chord_key_down(KeyEvent) -> bool` stamps the clock and runs the detector synchronously on the caller's thread and returns whether a chord fired; the FFI then spawns `chord_clipboard_read()` (the 100 ms wait, the read on the blocking pool, trim, empty skip, emit). `window_close_decision` answers from the close behavior last applied in memory (set at construction and on every successful settings write or reset), not from the settings file. The original sketch follows.
- `chord_key_down(KeyEvent)` stamps the injected clock, runs the chord detector, and on a chord waits 100 ms through the injected `Sleeper`, reads the clipboard, trims, skips empty, else emits `on_quick_translate_text`. A newer chord's read supersedes nothing: each chord reads once, as the TypeScript's timers do. `quick_translate_now()` (tray entry) reads at once, no delay.
- Window close: `window_close_decision(is_quitting, tray_active) -> CloseDecision { Allow, Hide, Ask }` applies main-window-close.ts:29-58 to the current settings' `closeBehavior`; `Ask` is the UI's cue to show the dialog. `window_close_response` is UI-only: the UI persists `closeBehavior` through `settings_update` when remember is set, then hides or quits itself, so the core has no such method and no `on_window_close_request` event.
- `chord_capability()` reports what the platform's key path can do (rust/research/desktop-integration.md); if that file does not settle it, the core leaves it out and the apps decide.

Quick-translate types (parse/format are pure fns, chord/window/clipboard orchestration on `Core`):

```rust
#[derive(uniffi::Record)] #[serde(rename_all="camelCase")] pub struct ParsedShortcut { pub modifier: String, pub modifiers: Vec<String>, pub key: String, pub chord: String } // chord: "single" | "double"
// pure:
fn parse_quick_translate_shortcut(accelerator: String, platform: String) -> Result<ParsedShortcut, String>;
fn validate_quick_translate_shortcut(accelerator: String, platform: String) -> Vec<String>; // [] or [message]
fn format_shortcut_for_display(accelerator: String, platform: String) -> String;
```

Constants carried in code: chord window `500` ms inclusive-upper, same-millisecond rejected (`chord-detector.ts:34`), one `DEFAULT_WINDOW_MS = 500`; clipboard read delay `100` ms (`CLIPBOARD_READ_DELAY_MS`); default accelerator `CommandOrControl+C+C`; display glyphs per platform (`⌘ ⌃ ⌥ ⇧` on darwin, `Win Ctrl Alt Shift` elsewhere; `meta` renders `Win` on Linux). The settings schema validates accelerators with platform hardcoded `"linux"` (`shared/schemas/settings.ts:21`) regardless of host. Parse rejection messages verbatim at `main-process.md:114-140`. `ChordCapability` lets the native UIs render an honest disabled-with-reason state (Wayland single-binding cannot express the double-tap, so it is gated, never a plain `Ctrl+C`) (`desktop-integration.md:251-266`).

Note 2 (renderer-only flows kept OUT of the core): the detect-collision target auto-switch, `targetHistory` MRU push (move-to-front, dedupe, cap 5), the pair conflict rules, the provider-switch selection reconcile, and the `history:add` side effect on a successful translate are all UI-side today (the main handler writes no history; the renderer issues a separate `history:add`) (`ipc-translation.md:222-245,1056-1064`). The core's `translate` returns `TranslationOutput | None` and the UI does the rest. A harness replaying these needs the small UI oracle loop (they belong to the scenario layer).

## 8. Injected dependencies (traits)

`Core` is built from these so the harness and the two UIs share code paths. macOS/Linux keep one `Core`.

```rust
pub trait Clock: Send + Sync { fn now_ms(&self) -> i64; fn now_iso(&self) -> String; } // history createdAt, secret lastUpdated, quarantine stamp, retention cutoff, chord window. ISO format: YYYY-MM-DDTHH:mm:ss.sssZ; quarantine additionally replaces ':' and '.' with '-'.
pub trait IdSource: Send + Sync { fn uuid_v4(&self) -> String; } // history id (lowercase), document .partial file name
pub trait SecretStore: Send + Sync {
    fn is_available(&self) -> bool;                        // checked once at construction; ephemeral mode thereafter
    async fn set(&self, provider_id: &str, secret: &str); // encrypt (OS) or store in-memory when unavailable
    async fn test(&self, provider_id: &str) -> Result<(bool, Option<String>), CoreError>; // (present, lastUpdated); a foreign Electron safeStorage cipher loads as ABSENT (ADR-005, not decrypted)
    async fn delete(&self, provider_id: &str);            // called when an empty key is saved (S21)
}
// The plaintext read is NOT on the public trait: a crate-private `SecretRead::read_secret` serves the core's provider adapters only (ADR-010).
// Outside the crate a vault exists only as the opaque `SecretsVault` (keyring, in_memory, ephemeral constructors) with a
// `SecretReadObserver` callback that receives the provider id of each plaintext read, never the value; vault_read lines come from it.
pub trait DataDir: Send + Sync { fn resolve(&self, name: &str) -> PathBuf; } // root for the files the "Data directory" note below names; harness points it at a temp dir
pub trait Fs: Send + Sync { /* optional seam; production uses std::fs under DataDir */ }
pub trait HttpTransport: Send + Sync { /* provider HTTP kernel; harness injects an EndpointOverride */ }
```

**Data directory (production).** In a shipped build `DataDir` resolves names inside the directory Electron's `app.getPath('userData')` gives today (`ipc-storage.md:16-18`; `electron/main/ipc-setup.ts:71,134`), named after `package.json` `name` `"opentranslate-desktop"` (`package.json:2`, `ipc-storage.md:19-22`; ADR-012, `DECISIONS.md:74`): macOS `~/Library/Application Support/opentranslate-desktop`, confirmed on an installed build 2026-11-30; Linux `$XDG_CONFIG_HOME/opentranslate-desktop`, falling back to `~/.config/opentranslate-desktop`. The repo never calls `app.setPath` or `app.setName` (`ipc-storage.md:19-20`) and `electron-builder.yml:2` sets `productName: OpenTranslate Desktop` for packaged builds, so how Electron derives the folder from the app name is a named Electron/Chromium dependency, not core behavior (`ipc-storage.md:21-25`); ADR-012 fixes the shipped folder name as `opentranslate-desktop`. Files the core reads and writes there, with the names `ipc-storage.md` gives them:
- `settings.json` (`ipc-storage.md:34`) and its atomic-write temp `settings.json.tmp` (`ipc-storage.md:35-36`), plus the corrupt-file rename `settings.json.corrupted-<stamp>` (`ipc-storage.md:189-192`);
- `secrets.json` (`ipc-storage.md:269-270`), whose temp/rename rule is the same `<file>.tmp` (`ipc-storage.md:270-271`, `906`);
- `history.db`, opened once per run (`ipc-storage.md:306-308`), with the SQLite WAL sidecars `history.db-wal` and `history.db-shm` present while it is open (`ipc-storage.md:311-312`).
The Rust app migrates nothing: it reads and writes these same files with the same shapes (ADR-005, `DECISIONS.md:34`), so an existing settings file loads as-is. The only change is where a secret lives - a settings/secrets file carrying an old Electron safeStorage `cipher` loads without error and reports the key as missing, and the user re-enters it once into the OS vault (`DECISIONS.md:34-35`). The harness points `DataDir` at a temp dir and never touches the production one.

Endpoint override (provider base URLs and the Google token URL, for tests) lives ONLY on the harness's non-FFI constructor and the `HttpTransport` it injects; `Core::new` used by both UIs has no field that accepts it and no settings/FI surface can set it. The Google base host is fixed (`https://translation.googleapis.com/language/translate/v2`), the Google OAuth token URL the service-account flow POSTs its JWT-bearer assertion to is the constant `https://oauth2.googleapis.com/token` (`core-crates.md:81,85`; protocol https://developers.google.com/identity/protocols/oauth2/service-account), and the LibreTranslate endpoint is a real user setting; the override replaces the two constants ONLY under the harness so requests hit the shared fake servers (ADR-003, ADR-011 `DECISIONS.md:63`). In the shipped app the token URL is never repo text: it lives inside `google-auth-library` (`package.json:68`, `google-auth-library ^11.3.0`, constructed at `electron/providers/google/auth.ts:60-63`) - a named outside dependency, and `git grep` finds no `oauth2.googleapis.com` in `electron/` or `shared/`. The core's own JWT-bearer flow (`core-crates.md:85`) holds the URL as a production constant beside the base host, and the fake provider serves the token endpoint so service-account mode stays in parity scope (ADR-011, `DECISIONS.md:62,68`; this overrides `parity-harness.md:284,395-396`, which had kept that mode out). It must be impossible to set from production settings; enforce by not exposing it on any DTO, `SettingsPatch`, or exported fn.

Filesystem is NOT a full trait in production: `std::fs` + `O_NOFOLLOW`/dev+ino screening runs against the injected `DataDir`. The two hard OS rules to preserve: the realpath -> open(O_NOFOLLOW) -> dev/ino vs `lstat` identity check closing the TOCTOU window (`ipc-documents.md:325-344`), and applying byte caps AFTER decompression (`ipc-documents.md:635-642`). The document `.partial` name uses `IdSource::uuid_v4`; the output rename replaces any existing target including a symlink, without writing through it.

## 9. Harness protocol (JSON lines)

`rust/harness` reads requests, writes responses and recorded effects, one JSON object per line. It drives the Rust core; the Node oracle drives the Electron main handlers with the SAME lines and the same fake Google/LibreTranslate servers, cases in `rust/app-cases/` (ADR-003).

Request lines:

```json
{"t":"clock","ms":1700000000000}
{"t":"uuid","value":"b3f1c2d4-..."}
{"t":"endpoint_override","google":"http://127.0.0.1:PORT/v2","google_token":"http://127.0.0.1:PORT/token","libretranslate":"http://127.0.0.1:PORT"}
{"t":"dialog","cancel":true}
{"t":"dialog","path":"/abs/picked.json"}
{"t":"vault_encrypt_available","value":false}
{"t":"call","id":1,"channel":"settings:get","args":null}
{"t":"dump","id":2,"what":"settings|secrets|history"}
{"t":"key","id":3,"key":"C","meta":true,"ctrl":false,"alt":false,"shift":false}
{"t":"close_response","choice":"hide","remember":true}
{"t":"fake","routes":[...],"jwt_public_key":"-----BEGIN PUBLIC KEY-----..."}
{"t":"start","id":4,"channel":"translation:translate","args":{...}}
{"t":"wait","id":4}
{"t":"seed","name":"settings.json","text":"{\"schemaVersion\":2}"}
```

`{"t":"service_account","name":"<file>.json","client_email":"<email>"}` generates an RSA key at run time, writes a Google service-account credentials file with that key and email under that name in the data directory (any time; answers nothing on success), and registers the public key with that side's fake provider, so `POST /token` entries log `sig_ok: true` for assertions signed with it; no key is ever committed, and each side signs with its own key (normalization turns the signature segment into `<signature>`). A fake route may answer `{"reset":true}` instead of a status: the fake destroys the connection before any response, which both sides see as a network failure (use it for unreachable endpoints; the oracle's egress gate is not a substitute, its block text is oracle-only). Comparing app-authored plain Errors and the switch error string: (1) a plain `Error` whose message is an app-authored text listed in section 6.4 (for example the `normalizeLanguage:` texts, the registry texts, the settings/secrets/history texts) splits like an AppError: `app_text` = message, `detail` null; only names and texts 6.4 does not list as app-authored keep `app_text` "" and `detail` = message. (2) `provider:switch` reports an adapter failure as the `error` string of its result (section 3); the runner compares that string as it compares an error message: split per section 6.4, `app_text` exact, `detail` by presence (ADR-011), because the caught library or OS text inside it (`fetch failed`, `ENOENT ...`, `socket hang up` versus the Rust runtime's wording) is not a byte the core can be held to. Request lines may contain the literal `<data>`: before parsing a line, each harness replaces it with its data directory's absolute path, escaped as a JSON string body (the inverse of the output normalization), so a case can name files inside the data directory (for example a service-account `credentialsJsonPath`). `seed` writes `settings.json` or `secrets.json` verbatim into the data directory before boot (after boot: `oracle: seed after boot`; another name: `oracle: invalid request line`); it answers nothing. Side channel on stderr, never in the transcript: each harness writes `{"t":"data_dir","path":"..."}` at start and `{"t":"fake_origin","origin":"http://127.0.0.1:<port>"}` when its fake starts; the comparison runner builds each side's normalization context from them. A case that can quarantine a file (a seeded corrupt settings.json or secrets.json) pins the clock: the oracle swallows a failed quarantine stamp, the core does not read an unpinned clock.

`fake` starts the shared fake provider on its first use (ADR-013) and replaces its routes on later ones; the LibreTranslate endpoint and the Google hosts then point at it, so cases need no `endpoint_override` (that line is not wired in the oracle; it stays for hand-written tests). `start` begins a call and answers nothing; `wait` writes that call's buffered effect lines and its terminal line; `call` is `start` plus `wait`, byte for byte. A bad `start`/`wait` (missing, duplicate or unknown id) answers `oracle: invalid request line`. Oracle-local error texts: `oracle: fake provider script not found`, `oracle: fake provider did not report a port`, `oracle: fake routes rejected`, `oracle: fake provider log is unreadable`, `oracle: outbound request blocked: <host>`.

Response / effect lines:

```json
{"t":"result","id":1,"result":<json>}
{"t":"error","id":1,"category":"...","name":"...","message":"...","app_text":"...","detail":null,"rendered":"[category] Name: message"}
{"t":"http","id":1,"method":"POST","host":"<fake>","path":"/translate","query":{},"headers":{"content-type":"..."},"sig_ok":null,"body_form":["q=...","target=...","format=text"],"auth":false}
{"t":"vault_read","id":1,"provider_id":"libretranslate","field":"apiKey"}
{"t":"dump","id":2,"what":"settings","data":<parsed json>}
{"t":"event","name":"quick_translate_text","text":"Hola"}
```

Conventions: every `call` payload is a JSON object or `null` as the UIs send it; a bare number, string or array as a whole payload is outside the contract (today's handlers read properties off it, the core rejects it at deserialization; ADR-016, unreachable from the native UIs). A `null` or missing payload on a channel whose handler reads properties off it (settings:update, history:list, history:search, history:delete, history:toggle) throws a TypeError in today's app; the core answers it as an empty request (`{}`). No UI sends it, and reproducing the throw would cost code, so per ADR-016 ("untyped payloads need not be reproduced") these lines are known differences, each pinned to the core's answer in rust/app-cases/known-differences.json. The history dump lists rows `ORDER BY created_at DESC, rowid DESC` (a pinned clock makes timestamps tie; both harnesses use this order); a call that needs a time or an id with none pinned answers the error line `oracle: no pinned clock` / `oracle: no pinned uuid` (the Rust harness answers the same text); a `vault_encrypt_available` line after boot (the first `call`, `start` or `fake` line) answers `oracle: vault_encrypt_available after boot`. Egress: the harness process reaches only the fake provider; any other request fails at once with `oracle: outbound request blocked: <host>`, and proxy variables are cleared at start. Attribution: each request the core or the oracle sends to the fake carries `x-parity-call: <id>` from the call that caused it (an AsyncLocalStorage context in the oracle, the HTTP seam in the Rust harness); the fake records it and leaves it out of the logged `headers`, and the `http` line takes that id, so overlapping calls attribute by mechanism, not timing. Each request also carries `x-parity-host: <host>`, the host the code asked for before any rewrite (the Google hosts for Google calls, the fake's own host for LibreTranslate); the fake logs it as `host` and leaves the header out of `headers`. The Rust harness's HTTP seam sends both headers, so Google cases compare `translation.googleapis.com` / `oauth2.googleapis.com` on both sides. A `fake` line may carry `jwt_public_key` (PEM); the fake then verifies the RS256 signature of each `POST /token` assertion against it and logs `sig_ok: true|false` (`null` without a key), so normalizing the signature segment cannot hide a wrong signature. An http entry without `x-parity-call`, or one left for a call that already finished, fails the next drain or reset with `oracle: unattributed http entry: <METHOD> <path>`. The `http` line carries the fake's log entry as is (`headers` with content-type and authorization; `body_json`, `body_text`, `body_form` or `multipart` by body kind). Normalization before comparison, one shared function for both sides (`tests/parity/normalize.ts`): the fake's origin becomes `<fake>`, the run's data directory prefix becomes `<data>`, and the signature segment of a JWT `assertion=` becomes `<signature>` (header and payload stay; the runtime test key is generated per run and never committed). Result/error/dump lines echo the request `id`; `http`/`vault_read`/`event` lines carry the `id` of the call that caused them and stream before that call's terminal line, so the fake-server request log and the vault read count are comparable. Object key order is ignored in the result comparison; array order is kept. JS `undefined` and `null` both serialize to JSON `null` on the harness line, so void channels (`translation:cancel`, `history:clear`, `history:toggle`) and `history:delete` (actually `null`) all compare as `null` and stay parity. The provider base URL and Google token URL overrides are honored only because this is the harness; no UI path can send that line. A service-account token POST is an ordinary provider request to the fake's token endpoint, recorded on the same `http` effect lines (ADR-011, `DECISIONS.md:62,68`). The `error` line's `app_text`/`detail` split follows 6.1-6.2 and ADR-011: `app_text` exact, `detail` by presence and category only.

Examples, one per channel group:

storage:
```json
{"t":"clock","ms":1700000000000}
{"t":"uuid","value":"5f7f0d2a-0000-4000-8000-00000000000a"}
{"t":"call","id":1,"channel":"settings:update","args":{"app":{"debounceMs":600}}}
{"t":"call","id":2,"channel":"settings:get","args":null}
{"t":"dump","id":3,"what":"settings"}
{"t":"call","id":4,"channel":"history:add","args":{"sourceText":"Hello","translatedText":"Hola","sourceLanguageCode":"en","targetLanguageCode":"es","provider":"libretranslate"}}
```

translation (with fake servers up):
```json
{"t":"endpoint_override","google":"http://127.0.0.1:8001/language/translate/v2","google_token":"http://127.0.0.1:8001/token","libretranslate":"http://127.0.0.1:8002"}
{"t":"call","id":10,"channel":"provider:switch","args":{"providerId":"libretranslate"}}
{"t":"call","id":11,"channel":"translation:translate","args":{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es"}}
{"t":"call","id":12,"channel":"translation:cancel","args":null}
{"t":"call","id":13,"channel":"translation:detect","args":{"text":"Bonjour"}}
```

documents:
```json
{"t":"dialog","path":"/abs/inbox/notes.txt"}
{"t":"call","id":20,"channel":"document:status","args":null}
{"t":"call","id":21,"channel":"document:pick","args":null}
{"t":"call","id":22,"channel":"document:translate","args":{"filePath":"/abs/inbox/notes.txt","sourceLanguage":{"mode":"auto"},"targetLanguage":"ru"}}
{"t":"call","id":23,"channel":"document:reveal","args":null}
```

Document lines (2026-12-01). Files a case needs live under `<data>/docs/`, written by a line before the calls that use them; call arguments and dialog paths reach them through the `<data>` token, so both sides see their own directory.
- `{"t":"file","path":"docs/notes.txt","text":"Hello"}` writes a UTF-8 file; `"size":N` instead of `"text"` creates a sparse file of N zero bytes (truncate, no allocation); `"dir":true` creates a directory; `"symlink":"docs/target"` creates a symlink whose target is that data-relative path. `path` is data-relative, starts with `docs/`, and contains no `..` segment; parents are created. Answers nothing on success; any other shape or a failed write answers `{"t":"error",...}` with an `oracle: ` text (section 9 oracle-local texts).
- `document:pick` on the Rust side is what the UIs do (section 3.5 UI notes): `document_status()`, then the next queued `dialog` line: a cancel answers `null`; a path calls `document_select(path)` and answers its result. Neither side compares the dialog's filters here: they are UI-owned and the scenario layer checks them.
- `document:reveal`: the oracle's `shell.showItemInFolder` stub writes `{"t":"reveal","id":N,"path":"<the path it was given>"}` before the call's terminal line; the Rust harness calls `document_reveal_target()` and writes the same effect line with the returned path, then answers `null` as the handler does. An error writes no reveal line.
- `{"t":"dump","id":N,"what":"documents"}` answers `{"t":"dump","id":N,"documents":[...]}`: every entry under `<data>/docs/` sorted by data-relative path, each `{"path":"docs/...","kind":"file","size":N,"sha256":"<hex>"}`, `{"kind":"dir"}` or `{"kind":"symlink","target":"docs/..."}` (no `size`/`sha256` for those), so a case can prove an output's bytes, that no `.partial` file is left, and that a symlink's victim is unchanged.
- Upload bodies are logged by the fake provider per multipart field (name, filename, value or byte length and sha256), never by boundary bytes (tests/parity/fake-provider/log.ts).

Quick-translate lines (2026-12-01). The oracle builds today's quick-translate controller (electron/main/quick-translate-controller.ts) headless with a key observer stub in place of uiohook (createObserver), a clipboard stub (readClipboardText) and a main-window stub whose send of `quick-translate:text` writes the event line; the Rust harness drives the core's `set_shortcut`, `chord_key_down`, `quick_translate_now`, `set_clipboard` and `set_quick_translate_events`.
- `{"t":"platform","platform":"darwin"}` (or `"linux"`) fixes the platform for the whole case, as an installed app has one platform: the oracle pins `process.platform` for the case, the harness boots the core with it. It may appear only as the first line of a case, before any line that needs the core; without it both sides use `linux`. A case covers one platform; a behavior that differs by platform gets one case per platform (2026-12-01, harness quick-translate: a mid-case platform switch tested an oracle convenience, not the app).
- `{"t":"shortcut","accelerator":"CommandOrControl+C+C","enabled":true,"platform":"darwin"}` applies a shortcut as a successful settings write does (the controller's applyFromSettings; the core's `set_shortcut`); it answers nothing on success and an error line with the registrar's reason on failure. Its `platform` field must equal the case platform; the harness answers an error line on a mismatch, so a mismatched case fails the comparison.
- `{"t":"clipboard","text":"Hola"}` sets what the next clipboard read returns (default empty); `{"t":"clipboard","fail":true}` makes the next read fail.
- `{"t":"key","key":"C","meta":true,"ctrl":false,"alt":false,"shift":false}` delivers one keydown at the current `clock` time; `{"t":"tray_quick_translate"}` runs the tray entry (`quick_translate_now`).
- `{"t":"settle"}` waits until every pending delayed clipboard read has finished (the oracle's 100 ms timers, the core's spawned reads; both sides use the real 100 ms wait), then answers `{"t":"settled","events":N}`. Every `quick_translate_text` delivered before it has written its line `{"t":"event","name":"quick_translate_text","text":"..."}` in delivery order. A case puts `settle` after its keys; the comparison is on the event lines and the settle counts.
- No line reads the real clipboard or registers a real key hook on either side.

quick-translate:
```json
{"t":"clock","ms":1000}
{"t":"key","id":30,"key":"C","meta":true}
{"t":"clock","ms":1200}
{"t":"key","id":31,"key":"C","meta":true}
```

## 10. Open points

| # | ambiguity (from the inventories) | recommended answer |
|---|---|---|
| 1 | Settings `save()` returns/writes unknown `app.*` keys and an un-deduped `targetHistory`, while `load()` strips them (ipc-storage.md:742-745). | Keep the asymmetry: carry unknown keys with a flattened map on write, strip+dedupe+cap-5 only on read. A naive "validate what you write" port diverges; do not "fix" it. |
| 2 | `secrets:set`/`test` accept ANY provider id, including `'__proto__'`, which silently vanishes under JS object semantics (ipc-storage.md:14,778-783). | Accept any id string (parity); a `BTreeMap`/OS vault has no JS prototype, so the `'__proto__'`-loss edge is unobservable and must NOT be replicated. Document the deviation; do not add a registry check that the shipped code lacks. |
| 3 | zod v4 message tails inside settings/provider errors are environment-locked (ipc-storage.md:894, `DE-5`). | Reproduce the repo's OWN template text byte-exact (`Invalid settings update at ...`, `Invalid settings patch for provider ...`) and compare only up to the `: ` plus the category; treat the zod tail as version-pinned, not a parity target. |
| 4 | Numbers are JS doubles; `.int()` rejects NaN/Infinity/1.5 (ipc-storage.md:740-742). | Model `debounceMs`/`requestTimeoutMs`/`limit`/`offset` as `f64` with an explicit integer check at validation, so JSON `2.0` accepts and `1.5` rejects exactly as JS. |
| 5 | `limit`/`offset`/`keep` are unvalidated and handed to SQLite (`LIMIT -1` = unbounded; float/NaN binding is better-sqlite3 behavior) (ipc-storage.md:766-768). | Use rusqlite (same SQLite), pass values through unchanged, apply the `?? 50`/`?? 0` JS defaults in core, and pin the `-1`/float edge in a case rather than pre-sanitizing. |
| 6 | `history:delete` resolves `null` though typed `void`; `document:translate` typed `| null` but never null (ipc-storage.md:883, ipc-documents.md:758). | Match shipped: `history_delete` encodes harness `null`; `document_translate` returns a non-null object. |
| 7 | The `//` (double-slash) network-path rejection fires identically on POSIX where `//foo` resolves to `/foo` (ipc-documents.md:315-321). | Keep the rule for `//` too (drop only the Windows UNC `\\` half per ADR-002); pin POSIX `//` behavior in a case; decide consciously per the inventory. |
| 8 | An empty (no-body) download currently writes a ZERO-byte output with no error (ipc-documents.md:643-646). | Preserve as shipped (write the empty file); pin in a case. Do not add a minimum-size check on the download path. |
| 9 | Windows-only rules (UNC `\\`, `O_NOFOLLOW`/`O_NONBLOCK` undefined, `:Zone.Identifier` MotW) vs macOS quarantine (ipc-documents.md:664-668,740-743). | Drop the Windows-only code paths at cutover (ADR-002). macOS quarantine stays an OS concern via `LSFileQuarantineEnabled: true` in Info.plist - a plist key, not core code. |
| 10 | `network_unavailable`/`tls_error` categories exist but are unreachable on the six provider channels (ipc-translation.md:845,877). | Keep them in `CoreError` for the shared surface; do not synthesize them on provider paths (the kernel always yields `endpoint_unreachable`). |
| 11 | LibreTranslate `allowSelfSignedTls` maps to an undici dispatcher bypass (ipc-translation.md:534-539). | Wire the rustls dangerous-config equivalent; if unavailable, report the setting as unsupported (visible, honest) rather than silently ignoring it. |
| 12 | `launchAtStartup` and `openMain` are stored but never applied; the overlay is dead code (main-process.md:171-173,497-506,717-730). | Port the fields as inert settings (persisted, unread by behavior); do NOT implement them under the guise of parity; do not build the overlay during the port (port the chord -> main-window path first, `desktop-integration.md:395-398`). |
| 13 | Wayland chord/clipboard/overlay/tray support is unverified (all `not found` in desktop-integration). | Gate each via `ChordCapability` and the UI's own session checks; ship the unsupported-with-visible-reason state; never reinterpret `Ctrl+C+C` as a single press. Keep the fixed `100` ms as the recorded fallback timing for parity. |
| 14 | Close behavior needs the tray-active gate and has no defined timeout when the UI is unresponsive (main-process.md:560-566). | Core exposes `window_close_response(choice, remember)`; the UI runs the ask dialog and the matrix (isQuitting, tray-active, behavior). Recommended: core owns only the `decide_close` pure helper; the UI owns the chrome and a defined (chosen) timeout policy that Electron lacks. |
| 15 | The 100ms clipboard delay is a guess that races slow copies (desktop-integration.md:337-341). | Keep `100` ms as the parity/fallback constant; on macOS a `changeCount` poll is an allowed improvement behind the same injected `Clipboard` seam, but the harness pins the `100` ms path. |

## 11. Brief corrections

Code contradicts the brief/spec; code wins (rule 6).

1. `history:delete` response is `null`, not the declared `void` (`ipc-storage.md:883-884`; handler returns `null`, `electron/main/ipc-setup.ts:257-260`).
2. `document:translate` never resolves `null` despite the `| null` type (`ipc-documents.md:758-763`).
3. `translation:translate` writes NO history in the handler; the renderer issues a separate `history:add` (`ipc-translation.md:1056-1061`).
4. The detect-collision auto-switch and `targetHistory` push are renderer-side, not channel side; `translation:detect` has no renderer caller (`ipc-translation.md:303-305,1061-1064`).
5. None of the six provider channels validates payloads in main (cast only); zod touches settings on load/save and the adapter settings slice (`ipc-translation.md:1065-1068`).
6. `network_unavailable`/`tls_error` never appear on the six provider channels (`ipc-translation.md:1069-1073`).
7. `shared/capability-gate.ts` has no production caller; the Documents UI gates via `document:status` round-tripping the provider, not the generic gate (`ipc-translation.md:1074-1078`, `ipc-documents.md:554-590`).
8. `historyEntrySchema` is dead: the store validates nothing on `history:add` (`ipc-storage.md:377-380`).
9. No live quick-translate overlay exists; the chord fills the MAIN window. Do not copy the dead overlay or the unregistered `quick-translate:open-full`/`close` channels into the FFI (`main-process.md:700-710`, `desktop-integration.md:535-549`).
10. `vault.delete` is exported but has no production caller (`ipc-storage.md:888`).
11. Rule-9 vs rule-6 tension: the brief forbids typing an em dash, yet shipped strings contain U+2014. This document renders EVERY such separator as `-` and points to the real code bytes (section 1 Characters names the confirmed spots: `shared/errors/format.ts:47`, `ipc-storage.md:796`, `ipc-translation.md:603`, `electron/main/ipc-setup.ts:229`, `electron/providers/libretranslate/mapper.ts:158`, `electron/services/http/provider-http.ts:131,143,213`, `electron/services/http/response-body.ts:41`, `electron/providers/google/auth.ts:90,105,124`, `electron/services/documents/output-file.ts:54`); the Rust constants copy the em dash from code, not from this file.
12. `save()`/`reset()` return and write the raw merged object (unknown keys, undeduped `targetHistory`); only `load()` strips/transforms (`ipc-storage.md:742-750`).
