# IPC surface: providers, translation, detection, catalog, HTTP, error mapping

Baseline: `feature/rust-next` port tree as of `c37fa58` (branch `rn/inv-translation`).
All line citations are paths in this worktree. Every quoted string is verbatim source text.
Scope: the six channels `providers:list`, `provider:switch`, `translation:translate`,
`translation:cancel`, `translation:detect`, `language:list`, plus the provider HTTP they
trigger, the shared error model, and the renderer side effects that belong to the
translate flow (history write, target-history, detect-collision auto-switch).

External dependencies named (stop digging, per tripwire rule):

- undici `fetch` internals: which message an aborted/timed-out request carries, TLS
  failure shapes, multipart boundary generation (`electron/services/http/provider-http.ts:1-6`).
- `AbortSignal.timeout` / `AbortSignal.any` availability and reason objects
  (`provider-http.ts:70-90`).
- `google-auth-library`: token exchange, key-file parsing, ADC env vars
  (`electron/providers/google/auth.ts:1-3,57-114`).
- Electron `ipcMain.handle` / `ipcRenderer.invoke` structured-clone error text
  `Error invoking remote method ...` (`electron/preload/index.ts:60-73`,
  `shared/errors/format.ts:43-44`).
- Real Google v2 and real LibreTranslate server behavior (language ordering, name
  casing, HTML-entity escaping, request-size limits) is outside this repo; fakes
  define the contract.
- Node `URL.canParse` (`provider-http.ts:99`).

---

## 1. Common error transport (applies to every channel)

Order of wrapping when a handler throws:

1. Main process `safeHandler` (`electron/services/ipc/safe-handler.ts:22-42`):
   - message becomes `[${category}] ${err.name}: ${err.message}`;
     `category` is the thrown object's `category` property, or `unknown`
     (`safe-handler.ts:33`). For `AppError` (whose `name` is `AppError`,
     `shared/errors/mapper.ts:12`) this yields e.g.
     `[rate_limited] AppError: google: http 429`; real message bodies in section 3.
   - dev mode only: `\n${(err as Error).stack ?? ''}` appended (`safe-handler.ts:34-36`).
     Translation channels get the real `isDev` (`electron/main/ipc-setup.ts:60-63,108-132`);
     settings and history groups always pass `false` (`ipc-setup.ts:147,204`).
   - `cause` is deliberately dropped (`safe-handler.ts:38-39`).
2. Electron wraps rejections as `Error invoking remote method 'channel': Error: ...`
   (Electron internal, named above).
3. Preload re-throws `new Error(`[${channel}] ${message}`, { cause: err })`
   (`electron/preload/index.ts:62-72`) after logging to console.
4. Renderer `formatErrorMessage` (`shared/errors/format.ts:79-103`) strips, categorizes,
   and produces `{ short, detail, category }`. Rules in section 4.

Payload validation: none of the six channels validates its payload in main. The IPC
handlers cast the raw event argument (`ipc-setup.ts:110,118,127,131`). Zod runs only:
- when settings are loaded/saved (`electron/services/settings/store.ts`),
- in `defineProvider.createAdapter` on the settings object handed to the adapter
  (`shared/providers/descriptor.ts:137-143`).

Registry bootstrap: `registerIpcHandlers` calls `bootstrapProviderRegistry()` before
any handler is consulted (`ipc-setup.ts:65`); descriptors register in barrel order:
`googleProviderDescriptor`, `libreTranslateProviderDescriptor`
(`electron/providers/index.ts:32-35`), Map insertion order preserved by
`listProviders()` (`electron/providers/registry.ts:16,37,44-46`).

---

## 2. Channel sections

### 2.1 `providers:list`

- Handler path: `ipc-setup.ts:69` -> `listProviderDtos()` (`electron/providers/index.ts:56-58`)
  -> `listProviders().map(toDescriptorDto)` (`registry.ts:44-46`,
  `shared/providers/descriptor.ts:148-156`).
- Request: void. Validation: none.
- Result shape: `readonly ProviderDescriptorDto[]`, order = registration order:
  `google` first, `libretranslate` second. DTO = `{ id, displayName, description,
  settingsFields, secretFields }` (`descriptor.ts:101-107`). Full verbatim DTO content
  in section 3.4.
- Errors: none possible from the handler itself (pure in-memory).
- Side effects: none.
- Ordering rules: none.

### 2.2 `provider:switch`

- Handler path: `ipc-setup.ts:108-115` -> handler body
  `electron/services/translation/handlers.ts:69-135`.
- Request: `{ providerId: string }` (`electron/ipc/channels.ts:155-157,190-193`).
  Validation: cast only, no zod (`ipc-setup.ts:110`).
- Execution order (all awaits sequential):
  1. `getProvider(providerId)`; unknown id throws (error A below).
  2. `store.load()` (`handlers.ts:81`); provider slice already zod-validated or
     replaced by defaults inside `load()` (`settings/store.ts:286-296`);
     fallback to `descriptor.defaultSettings` if key absent (`handlers.ts:82`).
  3. Adapter creation `descriptor.createAdapter({ settings, getSecret })`
     (`handlers.ts:92-101`). `getSecret` returns the vault value only when
     `fieldKey === descriptor.secretFields[0].key`, else `null`
     (`handlers.ts:89-100`; vault keyed by `providerId` alone,
     `electron/services/secrets/vault.ts:168-183`).
  4. `orchestrator.setAdapter(adapter)` -> aborts previous controller (no-op
     observationally, see 2.4) and replaces the active adapter
     (`orchestrator.ts:83-86`).
  5. Try block: `catalog.refreshLanguages(adapter)` then
     `adapter.getCapabilities()` (`handlers.ts:117-122`). On success: languages
     cached under `adapter.id` (`language-catalog/catalog.ts:29-35`), capabilities
     from adapter. On throw: `languages = []`, all-four capabilities `false`
     (pre-seeded at `handlers.ts:108-115`), `connectionError = err.message`
     (`handlers.ts:120-122`). No category crosses; only the raw message string.
  6. `catalog.revalidateSelection(currentSelection(), languages)`
     (`handlers.ts:124-127`; rules in 2.2.1).
  7. `ipc-setup` stores `currentSelection = result.selection`
     (`ipc-setup.ts:111`). Main's `currentSelection` starts
     `{ source: { mode: 'auto' }, target: null }` (`ipc-setup.ts:94-97`) and only
     changes here; renderer picker changes persist via `settings.update`
     `activeProvider` but never touch this in-memory value until the next switch.
- Result shape (`handlers.ts:32-40,129-134`; contract shape
  `channels.ts:159-167`):

  ```json
  {
    "languages": [ { "code": "...", "name": "...", "providerCode": "...",
                     "supportsSource": true, "supportsTarget": true } ],
    "capabilities": { "textTranslation": true, "languageDetection": true,
                      "supportedLanguagesDiscovery": true, "documentTranslation": false },
    "selection": { "source": { "mode": "auto" }, "target": null },
    "error": null
  }
  ```

- Errors thrown (cross the IPC as `[internal_app_error] AppError: <message>`):
  - A. `unknown provider "${providerId}"` - category `internal_app_error` -
    condition: no descriptor for id (`handlers.ts:74-79`).
  - B. Adapter HTTP/mapping failures during step 5 do NOT throw out of the
    channel; they become the string field `error`. Example values:
    `google: network error - ...`, `libretranslate: http 401 - Invalid API key`,
    `google: /v2/languages response missing data.languages`. (Section 3 lists all.)
  - C. A throw inside step 3 zod `parse` would propagate as
    `[unknown] ZodError: ...` (name not `AppError`, no `category`). Unreachable in
    practice because `store.load()` sanitized the slice (`store.ts:288-296`); a
    harness feeding raw settings can still trigger it.
- Side effects: active adapter replaced; language cache entry set (only on success;
  a failed refresh leaves the previous entry intact, `catalog.ts:29-35`);
  main-side `currentSelection` replaced; in-flight translate logically superseded
  (resolves `null`). No history, no file writes beyond `settings.load()` reads.
- Ordering rules: provider HTTP happens after adapter install; UI may observe the
  new adapter even when `error` is set ("still activate the provider so the user
  can fix settings", `handlers.ts:105-107` comment; the behavior itself is the
  code at 103 + 117-122).

#### 2.2.1 `revalidateSelection` (catalog.ts:41-71)

- Sets of codes: `targetCodes` = languages with `supportsTarget`, `sourceCodes` =
  languages with `supportsSource` (exact string membership, case-sensitive).
- `source.mode === 'explicit'` and code not in `sourceCodes` ->
  `source = { mode: 'auto' }`. `auto` always kept.
- `target !== null` and not in `targetCodes` -> first array element with
  `supportsTarget` wins (`languages.find`, provider order), else `null`.
- `target === null` stays `null`.

#### 2.2.2 Renderer reconciliation on switch (`app/composables/useTranslation.ts:161-211`)

The parity contract layer drives main handlers only, but the native UIs must
replicate this observed flow (it is part of "switch provider" behavior):

- `reconcileSource`/`reconcileTarget` (`app/composables/useSelectionReconcile.ts:4-34`):
  keep the renderer's previous pick if it is still supported by the returned
  languages, else take main's revalidated pick.
- `pickFirstSupportedTarget` (`useTranslation.ts:148-159`): null target after
  reconciliation -> first `supportsTarget` language.
- On channel throw (only case A/C possible): `capabilities = null`,
  `languages = []`, store `error = formatted.short`
  (`useTranslation.ts:203-210`).
- After a successful switch, if there is text, the renderer reschedules a debounced
  translate (`useTranslation.ts:197-202`).
- `scheduleTranslate.cancel()` runs before the switch (`useTranslation.ts:162-164`).

### 2.3 `translation:translate`

- Handler path: `ipc-setup.ts:116-121` -> `handlers.ts:137-139` ->
  `orchestrator.translate` (`electron/services/translation/orchestrator.ts:33-70`).
- Request: `TranslationInput` (`shared/types/translation.ts:12-18`):

  ```json
  { "text": "string", "source": { "mode": "auto" } | { "mode": "explicit", "code": "xx" },
    "targetLanguage": "string", "format?": "text", "timeoutMs?": 0 }
  ```

  Validation: none at the boundary. `format` is type-restricted to `"text"` in TS
  but unvalidated at runtime; any string crosses to the provider body.
  `timeoutMs` is declared but consumed nowhere (grep: only
  `shared/types/translation.ts:17`; timeouts come from provider settings,
  section 3).
- Behavior order:
  1. No adapter -> throw (error A).
  2. `cancel()` the previous controller (`orchestrator.ts:41`).
  3. `thisSequence = ++sequence`; new controller; store as current
     (`orchestrator.ts:43-45`).
  4. `adapter.translateText(input)` (one HTTP request, section 3).
  5. On success: if `thisSequence !== sequence || controller.signal.aborted`
     -> return `null`; else return output (`orchestrator.ts:48-54`).
  6. On throw: same stale check -> `null`; else re-throw (so every adapter error
     surfaces unless superseded) (`orchestrator.ts:55-64`).
  7. `finally` clears `currentController` only if still this one
     (`orchestrator.ts:65-69`).
- Result shape: `TranslationOutput | null` (`translation.ts:20-25`):

  ```json
  { "translatedText": "...", "provider": "google", "detectedSourceLanguage?": "es" }
  ```

  `detectedSourceLanguage` present only when the provider value is truthy
  (`google/mapper.ts:102-104`, `libretranslate/mapper.ts:114-116`).
  `rawMetadata` is never populated by either provider.
- Errors (cross as `[<category>] AppError: <message>`):
  - A. category `internal_app_error`, message verbatim:
    `no active provider adapter - call setAdapter before translate`
    (`orchestrator.ts:34-39`). Condition: no `provider:switch` succeeded yet.
  - B. every adapter/HTTP/mapper error from section 3 (categories
    `endpoint_unreachable`, `authentication_failure`, `quota_exceeded`,
    `rate_limited`, `unsupported_language`, `unsupported_document_type`,
    `invalid_provider_response`) with the verbatim messages listed there.
  - C. `if (err instanceof Error && err.name === 'AbortError') return null`
    (`orchestrator.ts:60-62`) is effectively dead: the HTTP kernel wraps all
    transport throws as `AppError` (`provider-http.ts:125-135`), whose `name` is
    `AppError`. A Rust port may keep or drop the branch; observable behavior
    matches either way given the kernel.
- Side effects on success: none inside main. History and target-history happen in
  the renderer after the promise resolves non-null:
  - History write (`app/composables/useTranslation.ts:55-61,105-120`) issues a
    separate `history:add` invoke with
    `{ sourceText: untrimmed current text, translatedText: result.translatedText,
       sourceLanguageCode: result.detectedSourceLanguage ?? (explicit ? code : "auto"),
       targetLanguageCode: target ?? "en", provider: activeProviderId ?? "unknown" }`.
    Failed/stale (`null`) results never write history. History errors go to the
    toast handler, not back into the translate result
    (`useTranslation.ts:119`).
  - `history:add` main side (`ipc-setup.ts:236-241` ->
    `electron/services/history/handlers.ts:29-37` ->
    `electron/services/history/store.ts:97-129`): when `app.historyEnabled` is
    false -> returns `null`, writes nothing; else inserts row
    `{ id: randomUUID(), created_at: new Date().toISOString() }` into
    `history.db` (better-sqlite3, WAL) then applies retention: `forever` = no-op;
    `last-30-days` = delete rows older than 30*24*60*60*1000 ms (ISO-string
    compare); `last-100-entries` = keep newest 100 by `created_at`
    (`store.ts:88-95`). DB init failure surfaces on the next history call as
    plain `Error` with message:
    `History store is unavailable. better-sqlite3 failed to initialise: ${cause}. Reinstall (pnpm install) - postinstall rebuilds the native module against the current Electron ABI.`
    (`ipc-setup.ts:221-234`).
  - Null (stale/cancelled) result: renderer keeps old UI state and writes nothing
    (`useTranslation.ts:55` guards `if (result)`).
- Ordering rules:
  - Latest request wins: each new translate bumps `sequence`; the previous call's
    promise resolves `null` only when its own provider HTTP finishes; it is not
    interrupted (socket stays open until natural completion; section 3 kernel has
    no abort path wired).
  - The renderer additionally debounces translate by `app.debounceMs` (default 350,
    `shared/schemas/settings.ts:87`) and never sends empty/whitespace text
    (`useTranslation.ts:34-42` clears the pane locally without IPC). A harness
    calling the handler directly with `text: ""` sends `q=` to the provider.

### 2.4 `translation:cancel`

- Handler path: `ipc-setup.ts:122-124` -> `handlers.ts:141-143` ->
  `orchestrator.cancel()` (`orchestrator.ts:26-31`).
- Request: void. Validation: none.
- Result: `undefined` (channel contract `channels.ts:222-225` says `void`).
- Errors: none. Calling with nothing in flight is a no-op and must not throw
  (asserted in `tests/unit/electron/translation-handlers.test.ts:121-125`).
- Semantics: aborts the current controller and forgets it. The in-flight provider
  HTTP request is NOT aborted: neither provider adapter passes an `AbortSignal`
  into its http client (`google/adapter.ts:69-86` and
  `libretranslate/adapter.ts:31-40` never forward `abortSignal`, although
  `GoogleHttpClientInput.abortSignal` / `LibreHttpClientInput.abortSignal` exist,
  `google/http-client.ts:44`, `libretranslate/http-client.ts:49`). Observational
  consequence for the Rust port: cancel changes only bookkeeping; the canceled
  call's promise still resolves later, with value `null` (sequence/aborted check),
  and the provider still performed the translation server-side.
- Side effects: none.
- The renderer's "stop" also cancels its debounce timer and, on clear, resets the
  panes (`useTranslation.ts:127-146`).

### 2.5 `translation:detect`

- Handler path: `ipc-setup.ts:125-128` -> `handlers.ts:145-149` ->
  `orchestrator.detect` (`orchestrator.ts:72-81`).
- Request: `{ text: string }` (`channels.ts:173-175`). Validation: none. No trim.
- Behavior: direct `adapter.detectLanguage(text)`; one HTTP request (section 3).
  No sequence control, no cancel participation, no history side effect. Every
  detect resolves or rejects; two overlapping detects both complete.
- Result shape (`translation.ts:27-30`):

  ```json
  { "detectedLanguage": "es", "confidence?": 0.95 }
  ```

  `confidence` present only when the provider entry carried a number
  (`google/mapper.ts:135-142`, `libretranslate/mapper.ts:88-95`).
- Errors:
  - A. category `internal_app_error`, verbatim:
    `no active provider adapter - call setAdapter before detect`
    (`orchestrator.ts:73-78`).
  - B. adapter/HTTP/mapper errors from section 3, including
    `google: /v2/detect response missing detections`,
    `google: /v2/detect row empty`, `google: /v2/detect row missing language`,
    `libretranslate: /detect response must be a non-empty array`,
    `libretranslate: /detect response missing language field` (all
    `invalid_provider_response`).
- Detect-collision auto-switch (commit `327974a`, B-055): NOT part of this channel.
  The renderer never calls `translation:detect` (only `electron/preload/index.ts:101-102`
  exposes it; no app caller). The auto-switch runs on the translate response's
  `detectedSourceLanguage`:

  - Trigger: non-null `detectedSourceLanguage` AND `sourceSelection.mode === "auto"`
    AND `targetLanguage !== null` AND `detectedSourceLanguage === targetLanguage`
    (`app/composables/useTranslation.ts:71-88`).
  - Candidate: first entry of `app.targetHistory` (MRU order, most recent first)
    with `candidate !== detectedSourceCode && candidate !== currentTarget`
    (`useSelectionReconcile.ts:36-51`). No candidate -> pair stays.
  - On switch: `providersStore.targetLanguage = candidate`, persist selection
    (settings `activeProvider`), and reschedule translate
    (`useTranslation.ts:96-102`). The auto-switched code is NOT pushed into
    `targetHistory`.
  - `targetHistory` mutation rule (user picks only): move code to front, drop
    duplicates, cap `TARGET_HISTORY_MAX = 5`
    (`app/composables/useLanguagePair.ts:32-50`;
    `shared/types/settings.ts:25`; zod side: dedup + cap 5 on parse, default
    `[]`, `shared/schemas/settings.ts:51-67,108`).
  - Pair-change collision rules (user-driven, `shared/translation/language-pair.ts`):
    `applySourceChange`: picked === current target -> target becomes the previous
    explicit source code, else `null` (lines 10-44).
    `applyTargetChange`: picked === current explicit source -> source becomes
    explicit old target if any, else `auto` (lines 46-78).

### 2.6 `language:list`

- Handler path: `ipc-setup.ts:129-132` -> `handlers.ts:151-167` ->
  `catalog` (`language-catalog/catalog.ts`).
- Request: `{ providerId: string }` (`channels.ts:169-171`). Validation: none.
- Behavior order:
  1. `cached = catalog.getLanguages(providerId)`; if `cached.length > 0` return it,
     zero HTTP (`handlers.ts:154-158`).
  2. `adapter = orchestrator.getAdapter()`; if `adapter?.id === providerId`,
     `refreshLanguages(adapter)` (one GET /languages) and return it
     (`handlers.ts:160-164`).
  3. Else return `[]` (`handlers.ts:166`).
- Result shape: `Language[]` (shape at 2.2). Array order = provider order,
  preserved verbatim (`google/mapper.ts:72` `list.map`;
  `libretranslate/mapper.ts:62` `native.map`).
- Errors: adapter HTTP/mapper errors propagate when the live adapter is refreshed
  (branch 2). Cached-hit and unknown-provider branches never throw.
- Side effects: on branch 2 success, cache entry replaced (`catalog.ts:30-34`).
- Trap: a provider that legitimately returns zero languages never satisfies
  branch 1; every call re-fetches (condition is `> 0`, not presence).

---

## 3. Provider HTTP, verbatim

### 3.0 Kernel (shared by both providers)

File: `electron/services/http/provider-http.ts` (+ `response-body.ts`,
`bounded-body.ts`).

- URL = `baseUrl + path` string concatenation, no normalization
  (`provider-http.ts:151`).
- Headers per request: `Accept: application/json` (overrideable via `req.accept`),
  plus request `extraHeaders` (unused by these providers), plus
  `authHeader()` result if configured (`provider-http.ts:152-156`). Form bodies add
  `Content-Type: application/x-www-form-urlencoded` with `body.toString()`
  (`provider-http.ts:164-166`); `FormData` bodies are passed through with NO manual
  Content-Type (undici generates boundary; asserted in
  `tests/unit/electron/provider-http-download.test.ts:103-105`).
- `redirect: 'manual'` always (`provider-http.ts:160,232`). A response of
  `status >= 300 && status < 400` or `type === 'opaqueredirect'` throws, before the
  error mapper, category `endpoint_unreachable`, verbatim template:
  `${providerId}: endpoint answered with a redirect (HTTP ${response.status}) - Redirects are not followed; use the final URL as the endpoint in Settings.`
  (`provider-http.ts:111-113,137-145`; statuses 301/302/307/308 asserted in
  `tests/unit/electron/provider-http-bounds.test.ts:205-234`).
- Any throw from `fetch` (DNS, connect, TLS, timeout abort) is wrapped as
  category `endpoint_unreachable`, verbatim template:
  `${providerId}: network error - ${String((err as Error).message ?? err)}`
  (`provider-http.ts:125-135`). Consequence: the `network_unavailable` and
  `tls_error` categories never occur on this path (see 4.3).
- Timeout: `AbortSignal.timeout(timeoutMs)` per request, combined with the
  optional external `abortSignal` via `AbortSignal.any` when available
  (`provider-http.ts:70-90,161,233`). External signal is never set by the two
  adapters (section 2.4). Request timeout value: provider settings
  `requestTimeoutMs` unless `req.timeoutMs` overrides (document flow only).
  The abort reason text is undici/Node-dependent (external, named above);
  contract compares category + the `: network error - ` prefix.
- Non-2xx (and non-redirect): provider `errorMapper(status, body)` receives the
  body pre-read and pre-parsed (`provider-http.ts:137-148`,
  `response-body.ts:21-31`): body read capped at
  `MAX_ERROR_BODY_BYTES = 64 * 1024` = `65536` bytes; `JSON.parse` attempted,
  falls back to raw text; too-large OR read-error yields `null` body, mapper still
  called (`response-body.ts:8,21-31`; asserted
  `provider-http-bounds.test.ts:93-123`).
- 2xx body parse (`response-body.ts:33-62`), used by `execute` and `executeOrNull`:
  - streamed read capped at `MAX_JSON_BODY_BYTES = 1024 * 1024` = `1048576` bytes
    of DECOMPRESSED body (the count happens on the decoded stream,
    `bounded-body.ts:8-47`); exceeding -> `invalid_provider_response`, template:
    `${providerId}: response body exceeds ${MAX_JSON_BODY_BYTES} bytes`;
  - stream interrupted mid-read -> `endpoint_unreachable`, template:
    `${providerId}: response interrupted - ${String(...)}`;
  - invalid JSON (incl. empty body) -> `invalid_provider_response`, template:
    `${providerId}: response body is not valid JSON`;
  - UTF-8 decode, non-strict decoder (invalid sequences become U+FFFD)
    (`response-body.ts:11,54`).
- `executeOrNull`: status 404 -> cancel body, return `null`, mapper not called;
  other non-ok same as `execute` (`provider-http.ts:65,184-198`).
- `download` (binary):
  - URL must parse and share protocol+origin with `baseUrl`
    (`provider-http.ts:96-109,219-225`); reject -> `invalid_provider_response`,
    template: `${providerId}: download URL is not on the configured endpoint origin`.
    No request is made when refused (`provider-http-download.test.ts:140-161`).
  - `GET`, `Accept: */*`, NO `authHeader`, `redirect: 'manual'`
    (`provider-http.ts:227-234`).
  - declared `Content-Length > maxBytes` -> cancel + `invalid_provider_response`,
    template: `${providerId}: downloaded file exceeds ${maxBytes} bytes`
    (`provider-http.ts:200-205,240-246`). Missing header: `Number(null) = 0`;
    garbage header: `NaN` (comparison false) -> streamed cap still enforced.
  - streamed body over cap (decompressed count) -> same too-large error
    (`provider-http.ts:248-252`, `bounded-body.ts:23-38`).
  - stream interrupted -> `endpoint_unreachable`, template:
    `${providerId}: download interrupted - ${String(...)}`
    (`provider-http.ts:207-217`).

### 3.1 Google Cloud Translation (provider id `google`)

- Base: `const V2_BASE = 'https://translation.googleapis.com/language/translate/v2'`
  (`electron/providers/google/http-client.ts:36`). Fixed host; not configurable.
  A new strict `undici.Agent` is created per module load (`http-client.ts:38`).
- Auth (`electron/providers/google/auth.ts`):
  - `authMode === 'service-account'`: `new GoogleAuth({ keyFile:
    input.credentialsJsonPath, scopes: ['https://www.googleapis.com/auth/cloud-translation'] })`
    (`auth.ts:60-63`; scope literal on line 62). Every kernel request fetches a
    fresh token and sets `Authorization: Bearer ${token}`
    (`http-client.ts:82-85` -> `provider-http.ts:155`). No `key` query param.
  - Token failures, category `authentication_failure`, verbatim templates:
    - `google: no access token returned by auth client` (`auth.ts:71-75`),
    - `google: failed to obtain access token - ${message}` (`auth.ts:88-92`),
    - `google: failed to read project id - ${message}` (`auth.ts:103-107`)
      (getProjectId is not called by these three requests).
  - `authMode === 'api-key'`: key resolution at adapter level
    (`google/adapter.ts:41-63`): vault secret `apiKey` wins when non-empty,
    else `settings.apiKey ?? ''`. `getAccessToken()` in this mode always throws
    `authentication_failure` with verbatim message
    `google: api-key mode does not issue bearer tokens - caller must use the ?key= query parameter`
    (`auth.ts:121-126`); the kernel never calls it (no authHeader configured when
    `getApiKey() !== null`, `http-client.ts:70-71,79-85`). Key appended to every
    path via `withApiKey` (`http-client.ts:58-67`): separator `?` or `&`, value
    `encodeURIComponent(apiKey)`; an empty-string key adds NOTHING (no query param,
    no Authorization) -> request goes out unauthenticated (trap, section 5).
  - Client + auth are created lazily on the first request of each adapter
    instance and cached (`google/adapter.ts:65-86`): the vault read
    (`getSecret('apiKey')`) happens once per adapter in api-key mode, before the
    first HTTP request.
- Requests (all via kernel; `Accept: application/json`):
  1. Languages: `GET /languages?target=en` (+`&key=...`), path
     `withApiKey('/languages?target=en', apiKey)` (`http-client.ts:98-105`).
     Names come back in English due to `target=en`.
  2. Detect: `POST /detect` (+`?key=...`), body
     `URLSearchParams { q: text }` (`http-client.ts:107-117`).
  3. Translate: `POST` with path `withApiKey('', apiKey)` -> full URL is exactly
     the base (or base + `?key=...`), body
     `URLSearchParams { q, target, format: reqInput.format ?? 'text' }`, then
     `body.set('source', code)` appended only when `source.mode === 'explicit'`
     (`http-client.ts:119-136`). Wire body field order: `q`, `target`, `format`,
     then `source` last if present. Auto mode: no `source` field at all
     (asserted `tests/unit/electron/google-adapter.test.ts:151-181`).
- Response mapping (`electron/providers/google/mapper.ts`):
  - Languages: needs `data.languages` array; else `invalid_provider_response`
    verbatim `google: /v2/languages response missing data.languages`
    (`mapper.ts:62-70`). Each entry -> `normalizeLanguage({ providerCode:
    lang.language, name: lang.name ?? lang.language, supportsSource: true,
    supportsTarget: true })` (`mapper.ts:72-77`).
  - Translation: needs non-empty `data.translations`; first entry's
    `translatedText` must be a string; else verbatim
    `google: /v2 response missing data.translations` /
    `google: /v2 translation entry missing translatedText` (`mapper.ts:80-96`).
    `detectedSourceLanguage` copied only when truthy (`mapper.ts:102-104`).
    Translated text is returned EXACTLY as provided; no HTML entity decoding, no
    trim (trap, section 5).
  - Detection: matrix `data.detections` non-empty array; row 0 non-empty;
    `row[0].language` string; else verbatim
    `google: /v2/detect response missing detections` /
    `google: /v2/detect row empty` /
    `google: /v2/detect row missing language` (`mapper.ts:109-133`).
    `confidence` copied only when `typeof === 'number'`
    (`mapper.ts:135-142`). Only `detections[0][0]` matters; rest ignored.
  - HTTP error mapping `throwGoogleHttpError(status, body)` (`mapper.ts:145-150`):
    message always `google: ${truncateProviderDetail(detail)}`, detail =
    `body.error.message` (non-empty string) else `http ${status}`.
    `truncateProviderDetail` (`shared/errors/http-mapper.ts:11-15`): over
    `MAX_PROVIDER_DETAIL_CHARS = 200` chars -> first 200 + `…` (U+2026).
    Category resolution order (`mapper.ts:145-181`):
    - only when `status === 400` AND body is object with `error` field:
      - `error.status === 'INVALID_ARGUMENT'` AND
        `/language|locale|not\s+supported/i` matches `error.message` ->
        `unsupported_language` (`mapper.ts:163-169`);
      - `error.status === 'PERMISSION_DENIED'` or `'UNAUTHENTICATED'` ->
        `authentication_failure` (`mapper.ts:171-173`);
      - `error.status === 'RESOURCE_EXHAUSTED'` -> `quota_exceeded`
        (`mapper.ts:175-177`);
    - else generic `mapHttpStatusToCategory` (`http-mapper.ts:23-49`):
      401,403 -> `authentication_failure`; 402 -> `quota_exceeded`;
      429 -> `rate_limited`; 400 -> `invalid_provider_response`;
      404 -> `endpoint_unreachable`; 500..599 -> `endpoint_unreachable`;
      everything else -> `invalid_provider_response`.
    Test evidence: `tests/unit/electron/google-mapper.test.ts:116-238`.
- Health (`google/adapter.ts:88-104`): runs `listLanguages` once; ok ->
  `{ ok: true }`; throw -> `{ ok: false, details: message }`. NOT exposed on any
  IPC channel (no production caller; `git grep getHealth` hits only adapters +
  contract + tests).
- Capabilities (`google/adapter.ts:106-124`):
  `{ textTranslation: true, languageDetection: true, supportedLanguagesDiscovery:
  true, documentTranslation: false }` - documentTranslation hardcoded `false` for
  every auth/edition/location combo (stub comment `adapter.ts:107-114`; asserted
  `tests/unit/electron/google-adapter.test.ts:263-332`). No HTTP for capabilities.
- Settings schema + defaults (`shared/schemas/provider-settings.ts:12-21,36-45`):
  `enabled: boolean`, `authMode: 'service-account'|'api-key'`, `projectId: string`,
  `credentialsJsonPath: string`, `apiKey: string(min1)|null`,
  `edition: 'basic'|'advanced'`, `location: string|null`,
  `requestTimeoutMs: int>0`. Defaults verbatim:
  `enabled: false`, `authMode: 'service-account'`, `projectId: ''`,
  `credentialsJsonPath: ''`, `apiKey: null`, `edition: 'basic'`,
  `location: null`, `requestTimeoutMs: 15_000` (=15000 ms).
  `edition` and `location` are stored but UNUSED by the v2 client (no v3 code
  path exists; the only document flow, `supportsDocumentTranslation`, returns
  false unconditionally).

### 3.2 LibreTranslate (provider id `libretranslate`)

- Base: user `settings.endpoint` with ONE trailing `/` stripped
  (`electron/providers/libretranslate/http-client.ts:77`;
  `stripTrailingSlash` `provider-http.ts:92-94`). No other URL normalization.
  Settings validate as zod `.url()` + `http://` or `https://` prefix
  (`shared/schemas/provider-settings.ts:23-34`).
- TLS bypass: when `allowSelfSignedTls === true`, a module-level undici `Agent`
  with `connect: { rejectUnauthorized: false }` is the dispatcher
  (`libretranslate/http-client.ts:66,80-84`). This is an explicit, setting-gated
  verification bypass; the Rust port needs the rustls dangerous-config equivalent
  or the behavior must be reported as unsupported. Default agent (strict) used
  otherwise.
- API key: read from vault fresh BEFORE each POST (not cached): `withApiKey`
  awaits `getSecret('apiKey')`, adds form field `api_key` when value non-empty
  (`http-client.ts:102-110`). GETs never carry a key. No Authorization header.
- Requests (all via kernel; `Accept: application/json`):
  1. `GET /languages` (`http-client.ts:112-119`).
  2. `POST /detect`, body `URLSearchParams { q: text }` (+`api_key`)
     (`http-client.ts:121-132`). Space encodes as `+` (asserted: body contains
     `q=hello+world`, `tests/unit/electron/libretranslate-adapter.test.ts:321`).
  3. `POST /translate`, body order `q`, `source`, `target`, `format`,
     then `api_key` last if present; `format = reqInput.format ?? 'text'`;
     `source = 'auto'` when mode auto else the code (`toLibreSourceCode`,
     `mapper.ts:50-52`; `http-client.ts:134-149`). Unlike Google, Libre always
     sends `source`.
  4. Capability probe: `GET /frontend/settings` via `executeOrNull` -> 404 means
     `null` -> formats `[]` (`http-client.ts:151-158`).
  5. Document translate (document flow; listed for completeness of provider HTTP):
     `POST /translate_file`, `multipart/form-data`, fields `file` (bytes, filename
     from input), `source`, `target`, `api_key` if any; per-request timeout
     `documentTimeoutMs = Math.max(requestTimeoutMs, DOCUMENT_REQUEST_TIMEOUT_MS)`
     where `DOCUMENT_REQUEST_TIMEOUT_MS = 5 * 60 * 1000` = 300000
     (`shared/documents/limits.ts:10`; `http-client.ts:97-100,170-182`).
     Response must contain `translatedFileUrl` non-empty string else
     `invalid_provider_response` verbatim
     `libretranslate: /translate_file response missing translatedFileUrl`
     (`mapper.ts:138-151`).
  6. Download of that URL via kernel `download`, `maxBytes =
     MAX_DOCUMENT_DOWNLOAD_BYTES = 100 * 1024 * 1024` = 104857600
     (`limits.ts:7`; `http-client.ts:184-188`). Upload side cap
     `MAX_DOCUMENT_UPLOAD_BYTES = 50 * MEBIBYTE` (52428800) enforced by the
     document service, not the adapter (`limits.ts:4`).
- Response mapping (`electron/providers/libretranslate/mapper.ts`):
  - Languages: top-level must be an array else `invalid_provider_response`
    verbatim `libretranslate: /languages response must be an array`
    (`mapper.ts:54-60`). Per entry: `{ code, name, targets? }` ->
    `supportsSource: true`, `supportsTarget: !lang.targets ||
    lang.targets.length > 0` (`mapper.ts:62-67`). Missing `targets` field ->
    target-true; empty array -> target-false (asserted
    `tests/unit/electron/libretranslate-mapper.test.ts:39-49`).
  - Detect: non-empty array else verbatim
    `libretranslate: /detect response must be a non-empty array`;
    `native[0].language` must be non-empty string else
    `libretranslate: /detect response missing language field`
    (`mapper.ts:70-96`). `confidence` only when number.
  - Translate: `translatedText` must be a non-empty string else verbatim
    `libretranslate: /translate response missing translatedText`
    (`mapper.ts:98-107`). Note: an empty translation is an error here, while
    Google accepts `""` (`google/mapper.ts:91` only checks `typeof`).
    `detectedLanguage.language` truthy -> `detectedSourceLanguage`
    (`mapper.ts:114-116`).
  - `/frontend/settings` (`mapLibreFileFormats`, `mapper.ts:121-136`):
    non-object -> `invalid_provider_response` verbatim
    `libretranslate: /frontend/settings response must be an object`;
    `filesTranslation === false` OR `supportedFilesFormat` missing/non-array ->
    `[]`; else `normalizeDocumentFormats` (`shared/documents/formats.ts:25-43`):
    strings only, trim + lowercase, prepend `.`, pattern
    `/^\.[a-z0-9]{1,16}$/`, dedupe keeping provider order, cap
    `MAX_DOCUMENT_FORMATS = 64`.
  - HTTP error mapping `throwLibreHttpError(status, body)` (`mapper.ts:153-169`):
    detail = body if non-empty string; else `body.error` if non-empty string;
    else `unknown` (`mapper.ts:171-187`). Category:
    `status in {400,403} && /file format not supported|files translation are disabled/i`
    matches detail -> `unsupported_document_type` (the DOCUMENT_REJECTION
    constants, `mapper.ts:47-48`); else generic `mapHttpStatusToCategory`
    (same table as 3.1). Message template (contains U+2014):
    `libretranslate: http ${status} - ${truncateProviderDetail(detail)}`.
    Special case applies to ANY endpoint: a 400 from `/translate` whose detail
    happens to match the document regex maps to `unsupported_document_type`
    (trap, section 5; test evidence
    `tests/unit/electron/libretranslate-mapper.test.ts:155-162`).
- Health (`libretranslate/adapter.ts:42-55`): `listLanguages` once; same shape as
  Google's; no IPC caller.
- Capabilities (`libretranslate/adapter.ts:57-79`):
  `textTranslation/languageDetection/supportedLanguagesDiscovery` always `true`;
  `documentTranslation = await probeDocumentSupport()`. `probeDocumentSupport`
  re-runs `GET /frontend/settings` on EVERY call and swallows all errors to
  `false` (`http-client.ts:160-168`). So a successful `provider:switch` on Libre
  performs exactly two HTTP calls: `GET /languages`, then `GET /frontend/settings`
  (inside `getCapabilities`).
- Defaults (`shared/schemas/provider-settings.ts:47-53`): `enabled: false`,
  `endpoint: 'https://libretranslate.com'`, `apiKey: null`,
  `requestTimeoutMs: 15_000`, `allowSelfSignedTls: false`.

### 3.3 Language normalization (both providers)

`shared/providers/normalize-language.ts:24-43`:

- `providerCode.trim()` empty -> plain `Error` (NOT AppError) verbatim
  `normalizeLanguage: providerCode must be non-empty`; `name.trim()` empty ->
  `normalizeLanguage: name must be non-empty`. These cross IPC as
  `[unknown] Error: ...` (safeHandler category fallback).
- Output `{ code: (input.code ?? trimmedProviderCode).trim(), name: trimmedName,
  providerCode: trimmedProviderCode, supportsSource: ?? true, supportsTarget: ?? true }`.
- No case folding, no alias mapping. `zh-TW` stays `zh-TW`.

### 3.4 `providers:list` DTO, verbatim

Google entry (`electron/providers/google/descriptor.ts:15-128`):

```json
{
  "id": "google",
  "displayName": "Google Cloud Translation",
  "description": "Official Google Cloud Translation API. Supports Basic (v2) and Advanced (v3) editions; Advanced is required for document translation. Authentication is either a service-account JSON key or a v2 API key.",
  "settingsFields": [
    { "key": "enabled", "label": "Enable Google Cloud Translation", "type": "boolean", "required": false, "group": "general" },
    { "key": "authMode", "label": "Authentication",
      "description": "How to authenticate with the Cloud Translation API. Service-account unlocks Basic + Advanced; API key is v2 Basic only.",
      "type": "enum",
      "enumOptions": [
        { "value": "service-account", "label": "Service account JSON" },
        { "value": "api-key", "label": "API key (Basic / v2 only)" }
      ],
      "required": true, "group": "general" },
    { "key": "projectId", "label": "Google Cloud project ID",
      "description": "The GCP project that owns the Translation API usage.",
      "type": "string", "required": true, "group": "general", "placeholder": "my-gcp-project" },
    { "key": "credentialsJsonPath", "label": "Service account credentials (JSON file)",
      "description": "Path to a service account JSON key file on this machine. The file is read only in the main process and never sent to the renderer.",
      "type": "file-path", "required": true, "group": "general",
      "dependsOn": { "key": "authMode", "equals": "service-account" },
      "validate": "google-service-account" },
    { "key": "edition", "label": "API edition",
      "enumOptions": [
        { "value": "basic", "label": "Basic (v2)" },
        { "value": "advanced", "label": "Advanced (v3) - required for documents" }
      ],
      "required": true, "group": "general",
      "dependsOn": { "key": "authMode", "equals": "service-account" } },
    { "key": "location", "label": "Location (Advanced only)",
      "description": "The GCP location for Advanced API calls, e.g. \"us-central1\".",
      "type": "string", "required": false, "group": "general",
      "dependsOn": { "key": "edition", "equals": "advanced" } },
    { "key": "requestTimeoutMs", "label": "Request timeout (milliseconds)",
      "type": "number", "required": true, "group": "advanced" }
  ],
  "secretFields": [
    { "key": "apiKey", "label": "Google Cloud API key",
      "description": "Only used when Authentication is set to \"API key\". Basic/v2 only - document translation is unavailable in this mode.",
      "placeholder": "AIza…", "required": false }
  ]
}
```

LibreTranslate entry (`electron/providers/libretranslate/descriptor.ts:15-70`):

```json
{
  "id": "libretranslate",
  "displayName": "LibreTranslate",
  "description": "Open-source translation API. Works with the public libretranslate.com endpoint, a private deployment, or a local self-hosted instance.",
  "settingsFields": [
    { "key": "enabled", "label": "Enable LibreTranslate", "type": "boolean", "required": false, "group": "general" },
    { "key": "endpoint", "label": "Endpoint URL",
      "description": "The base URL of the LibreTranslate instance to use.",
      "type": "url", "required": true, "group": "general", "placeholder": "https://libretranslate.com" },
    { "key": "requestTimeoutMs", "label": "Request timeout (milliseconds)",
      "type": "number", "required": true, "group": "advanced" },
    { "key": "allowSelfSignedTls", "label": "Allow self-signed TLS certificates",
      "description": "Enable only for local/self-hosted deployments with a self-signed certificate. Leave off for public or private production endpoints.",
      "type": "boolean", "required": false, "group": "advanced" }
  ],
  "secretFields": [
    { "key": "apiKey", "label": "API key",
      "description": "Optional. LibreTranslate public and self-hosted deployments may run without an API key; leave empty in that case.",
      "placeholder": "Leave empty for anonymous access", "required": false }
  ]
}
```

Notes: `AIza…` placeholder contains U+2026. The `edition` label and Google secret
description contain U+2014. Registry registration rules that can throw at startup
(not on a channel): `provider "${id}" is already registered`, and the multi-secret
rejection `provider "${id}" declares ${n} secret fields, but the secrets vault currently stores one secret per provider. See backlog B-G-16 for the multi-secret refactor.` (`electron/providers/registry.ts:18-38`).

---

## 4. Shared error categories and formatter

### 4.1 Category ids (`shared/types/errors.ts:1-14`)

`network_unavailable`, `endpoint_unreachable`, `tls_error`,
`authentication_failure`, `unsupported_language`, `unsupported_document_type`,
`quota_exceeded`, `rate_limited`, `invalid_provider_response`,
`internal_app_error`. Code names: `NetworkUnavailable`, `EndpointUnreachable`,
`TlsError`, `AuthenticationFailure`, `UnsupportedLanguage`,
`UnsupportedDocumentType`, `QuotaExceeded`, `RateLimited`,
`InvalidProviderResponse`, `InternalAppError`.

### 4.2 User-facing text, verbatim (`shared/errors/format.ts:5-41`)

`FRIENDLY_BY_CATEGORY`:

| id | friendly text |
|---|---|
| `network_unavailable` | `No network connection. Check your internet and try again.` |
| `endpoint_unreachable` | `Could not reach the translation provider. Check the endpoint URL in Settings.` |
| `tls_error` | `TLS certificate problem with the provider. Verify the certificate or enable self-signed TLS for this provider.` |
| `authentication_failure` | `Provider rejected the credentials. Check Settings → Providers.` |
| `unsupported_language` | `The selected language is not supported by this provider.` |
| `unsupported_document_type` | `This file type is not supported for translation.` |
| `quota_exceeded` | `Translation quota exceeded for this provider.` |
| `rate_limited` | `Provider rate-limited the request. Wait a moment and retry.` |
| `invalid_provider_response` | `Provider returned an unexpected response.` |
| `internal_app_error` | `Something went wrong. See details for the underlying error.` |

`LABEL_BY_CATEGORY` (used by `formatErrorCategory`): `Network unavailable`,
`Endpoint unreachable`, `TLS certificate error`, `Authentication failed`,
`Unsupported language`, `Unsupported document type`, `Quota exceeded`,
`Rate limited`, `Invalid provider response`, `Internal app error`;
unknown -> `Unknown error` (`format.ts:41`).

`authentication_failure` friendly text contains U+2192 (`→`).

### 4.3 Formatter rules (`format.ts:43-103`)

`formatErrorMessage(err)` on the final renderer-side message:

1. `raw = err.message ?? String(err)`; `stripped = raw.replace(IPC_WRAPPER_RE, '')`
   where `IPC_WRAPPER_RE = /^(?:\[[a-z-]+:[a-z-]+\]\s+)?Error invoking remote method ['"][^'"]+['"]:\s*(?:Error:\s*)?/`
   - strips an optional leading `[channel-name] ` (hyphen ids like
     `translation:translate`) then the Electron wrapper
   (`format.ts:43-44,57-59`).
2. Category: first match of `/^\[([a-z_]+)\]\s*/` on `stripped`, validated
   against the ten ids; anything else -> `'unknown'` (`format.ts:45,49,61-85`).
3. `detail` = `stripped` (full, with `[id] AppError: provider: ...` prefix kept).
4. After stripping the category prefix and `/^AppError:\s*/`, `hint` = text after
   the FIRST ` - ` occurrence via `/\s-\s+(.+)$/`, trimmed
   (`format.ts:47,65-73,95`).
5. `short` = friendly + (` ` + hint when hint exists). Unknown category ->
   `internal_app_error` friendly text, `category: 'unknown'`
   (`format.ts:91-96`).
- `toErrorCategory` (`shared/errors/mapper.ts:60-102`) maps node codes:
  `ENOTFOUND|ENETUNREACH|EAI_AGAIN` -> `network_unavailable`;
  `ECONNREFUSED|ETIMEDOUT|ECONNRESET|EHOSTUNREACH` -> `endpoint_unreachable`;
  `CERT_HAS_EXPIRED|DEPTH_ZERO_SELF_SIGNED_CERT|SELF_SIGNED_CERT_IN_CHAIN|UNABLE_TO_VERIFY_LEAF_SIGNATURE|ERR_TLS_CERT_ALTNAME_INVALID` -> `tls_error`;
  `status` 401/403 -> auth, 429 -> rate, 402 -> quota, 400 -> invalid; default
  `internal_app_error`. IMPORTANT: this function has no production caller on the
  six channels (grep: only re-export + tests). The kernel's catch-all already
  wrapped transport errors as `endpoint_unreachable`, so `network_unavailable`
  and `tls_error` never appear on these channels. The Rust port keeps them in the
  enum (settings/other flows or future use) but must not expect them here.

---

## 5. Traps for a Rust port

1. HTML entities: nothing anywhere decodes `&#39;` / `&quot;` / `&amp;` etc.
   (repo grep hits nothing relevant). Google v2 real responses escape such
   characters; the app forwards `translatedText` byte-for-byte (after UTF-8
   decode). The port must NOT decode, or parity breaks; fake servers must emit
   entities to pin this (real-Google behavior itself is external, named above).
2. Trim asymmetry: the emptiness check trims
   (`app/composables/useTranslation.ts:34`), the sent text does not
   (`useTranslation.ts:50` passes `translationStore.sourceText` raw). Whitespace
  -only text never reaches main (renderer guard); direct-to-main `text: "  "`
   sends `q=++` (URLSearchParams `+` for spaces) or `q=%09` for tabs.
3. Empty `text: ""`: renderer guard prevents it; handler-to-handler sends
   `q=` and providers answer as they answer. Google accepts an empty
   `translatedText: ""` result (typeof check only,
   `google/mapper.ts:91`); Libre REJECTS empty `translatedText` as
   `invalid_provider_response` (`libretranslate/mapper.ts:99-108`).
4. No max request length anywhere in main. Real Google/Libre caps are external.
5. Body caps are on DECOMPRESSED bytes (`bounded-body.ts` counts the decoded
   stream). No cap on compressed size. Error-body cap -> mapper receives `null`
   (not truncated text) when >65536 or on read error
   (`response-body.ts:21-31`).
6. Form encoding specifics: `URLSearchParams.toString()` encodes space as `+`,
   `+` as `%2B`, UTF-8 percent-encoded. The Google api-key query param uses
   `encodeURIComponent` (space -> `%20`). Fakes must decode form bodies per
   `application/x-www-form-urlencoded` rules.
7. Body field order is wire-visible: Google translate `q,target,format[,source]`;
   Libre translate `q,source,target,format[,api_key]`; detect `q[,api_key]`.
   URLSearchParams preserves insertion order; a Rust `HashMap` body would shuffle
   - use an ordered serialization.
8. Language list order: provider array order is returned verbatim (no sort
   anywhere). Do not sort in the port.
9. Language code case: never normalized (only trimmed). `zh-TW` vs `zh-tw` are
   different members in `revalidateSelection` sets (`catalog.ts:45-54`).
   `normalizeLanguage` name trim: provider names with leading/trailing spaces
   arrive trimmed; codes too (`normalize-language.ts:25-42`).
10. `detectedSourceLanguage` omitted on empty-string provider values (truthy
    check); included on any non-empty string with no validation against the
    catalog.
11. Cancel/stale do not abort sockets (2.4). A Rust port that aborts requests on
    cancel will produce MORE network activity divergence than the current JS.
    The fake-server request log sees both requests to completion.
12. Stale translate resolves `null` late, not immediately (2.3 order step 5).
    The renderer ignores nulls silently (no error toast).
13. `translation:detect` overlaps freely: no sequencing, no dedupe, no cancel
    (2.5). Only `translate` is latest-wins.
14. `TranslationInput.timeoutMs` exists in the contract but does nothing;
    `format` accepts any runtime string and is forwarded verbatim to both
    providers as `format=`.
15. Google empty api-key mode sends NO credentials (3.1); do not add an empty
    `key=` param.
16. LibreTranslate secret is read per POST (vault hit before each detect /
    translate), Google secret read once per adapter (cached client) - different
    observable call counts against the vault; the contract harness logs vault
    reads if it compares them.
17. LibreTranslate `getHealth`/`getCapabilities` re-probe `/frontend/settings`
    with no caching (3.2); `provider:switch` ordering = languages then settings
    probe then (renderer-side) nothing else.
18. Google `getCapabilities` makes zero HTTP requests (3.1); Libre makes exactly
    one extra `GET /frontend/settings` per switch. A port that caches the probe
    will diverge in request count.
19. The 404 -> `endpoint_unreachable` mapping (`http-mapper.ts:40-42`) is
    surprising but normative for text endpoints (`/languages` 404 etc.).
    `/frontend/settings` 404 is special-cased earlier to `null` -> capability
    false, never an error (`http-client.ts:151-158`).
20. `executeOrNull` handles ONLY 404 this way; 403/500 still error
    (`provider-http.ts:184-198`).
21. Google 400 disambiguation runs ONLY for status 400
    (`google/mapper.ts:152-157`); a 403 carrying `INVALID_ARGUMENT`+language text
    stays `authentication_failure`.
22. Libre document-rejection regex fires on any 400/403 detail from any endpoint,
    including `/translate` text flow (`libretranslate/mapper.ts:153-169`).
23. Truncation: 200 chars + `…` (U+2026), applied to provider detail text inside
    the message, before the `google: ` / `libretranslate: http ${status} - `
    template (`http-mapper.ts:5-15`, `google/mapper.ts:145-150`). The ` - `
    separator inside Libre messages is what `HINT_RE` later mines for the UI
    short text; changing it changes user-visible copy.
24. `normalizeLanguage` throws plain `Error` -> over IPC
    `[unknown] Error: normalizeLanguage: ...`, renderer formats as
    `category: 'unknown'` with the internal-app friendly text
    (4.3). The Rust port needs an "unknown" escape hatch to match.
25. safeHandler prefix uses `err.name` (e.g. `AppError`, `Error`, `TypeError`);
    a Rust port's exception names must serialize as `AppError` for AppErrors or
    the `APPERROR_PREFIX_RE` strip fails and `short`/`detail` diverge.
26. `category` ids inside `[...]` are lowercase with underscores; the preload
    prefix `[translation:translate]` uses a colon; `IPC_WRAPPER_RE` distinguishes
    them (`format.ts:43-47`). Both may appear; strip order matters.
27. Zero-language provider + `language:list`: cache condition is `length > 0`,
    so empty catalogs re-fetch every call (2.6). A caching Rust core must either
    track "cached" separately or match this behavior.
28. `provider:switch` keeps the old language cache entry when the refresh fails
    (`catalog.ts:29-35` only sets on success) while `result.languages` is `[]`.
29. Main's `currentSelection` used for revalidation can lag renderer picks
    (2.2 step 7); harnesses must reproduce the lag or the two reconcile layers.
30. Empty-`source` nuance: Google auto sends NO `source`; Libre sends
    `source=auto` (3.1 vs 3.2). Fakes must not require `source` from Google or
    accept omission from Libre.
31. Missing/garbage `Content-Length` on downloads passes the declared-size check
    (NaN/0 comparisons) and falls to the streamed cap
    (`provider-http.ts:240-252`, trap in NaN semantics).
32. `settings.json` invalid provider slice -> silently replaced by defaults at
    load (`store.ts:286-296`); `settings.json` unparseable -> file renamed
    `settings.json.corrupted-<iso-stamp>` and defaults used
    (`store.ts:224-232,266-284`). Relevant because `provider:switch` calls
    `store.load()`.
33. `history:add` retention runs AFTER insert, on every add
    (`store.ts:126`); the 30-day cutoff compares ISO strings lexicographically
    (`store.ts:90`), which works because of UTC `Z` format but must stay that
    exact format in the Rust port.

---

## 6. Proposed contract cases

Format: `name | calls in order | fake server responses | what to compare`.
"All" below = result JSON (keys unordered, arrays ordered), error category and
user message text exactly, per-provider request method/path/query/body and
presence of auth (per `rust/DECISIONS.md` ADR-003).

1. `list_providers_order` | providers:list | (none) | full DTO array, google first.
2. `switch_google_sa_ok` | provider:switch(google); 1x GET /languages?target=en
   (Bearer, no key), 0x /frontend/settings | 200 languages list | result JSON all
   four sections; caps doc=false; auth presence.
3. `switch_google_apikey_ok` | switch(google api-key with vault key); GET with
   `target=en&key=...`, no Authorization | 200 list | query encoding, header set.
4. `switch_google_apikey_empty_vault_sends_no_credentials` | switch with key "" |
   200 list | URL has no `key=`, no Authorization.
5. `switch_libre_ok_two_calls` | switch(libre); GET /languages, GET
   /frontend/settings | 200 languages; 200 `{filesTranslation:true,
   supportedFilesFormat:["pdf",".TXT"]}` | order; caps doc=true; formats not in
   switch result (only in document flow).
6. `switch_libre_frontend_404` | same 2 calls | 200 languages; 404 |
   caps doc=false, error=null, no error text.
7. `switch_libre_frontend_bad_json` | same | 200 languages; 200 `"nope"` |
   probe swallows -> doc=false, error=null.
8. `switch_unknown_provider` | provider:switch("deepl") | (none) |
   `[internal_app_error] AppError: unknown provider "deepl"` end-to-end.
9. `switch_langs_unreachable_still_active` | switch(libre); GET /languages | fetch
   throws (connection refused) | languages [], caps all false, error starts with
   `libretranslate: network error - `; next translate uses the new adapter.
10. `switch_revalidates_stale_target` | selection target `fr` not in fake list |
    200 list w/o fr | result.selection.target = first supportsTarget code.
11. `switch_source_reset_to_auto` | explicit source `xx` absent in list | 200 list |
    selection.source = `{mode:"auto"}`.
12. `translate_google_explicit_body` | translate {source explicit en, target de};
    POST base, body `q=&target=&format=` + `source=en` last | 200 translations |
    exact body order, result JSON.
13. `translate_google_auto_no_source_param` | translate auto | 200 | body lacks
    `source=` entirely.
14. `translate_libre_always_source_and_key_last` | vault key set; POST /translate
    body `q,source,target,format,api_key` order | 200 translatedText | exact body.
15. `translate_google_detected_source_passthrough` | fake returns
    detectedSourceLanguage `es` + translatedText `Hola` | result JSON incl. key.
16. `translate_google_html_entities_verbatim` | fake translatedText
    `It&#39;s &quot;fine&quot;` | byte-identical translatedText, no decoding.
17. `translate_google_empty_translation_ok` | fake translatedText "" | result
    `translatedText:""`, no error (typeof-only check).
18. `translate_libre_empty_translation_fails` | fake `{translatedText:""}` |
    category invalid_provider_response, verbatim
    `libretranslate: /translate response missing translatedText`.
19. `translate_unicode_form_encoding` | text `héllo wörld +plus` | 200 | wire body
    contains `%C3%A9` etc., spaces as `+`, `+` as `%2B`.
20. `translate_google_403_json_error` | 403 `{error:{message:"Denied"}}` |
    auth category, message `google: Denied`.
21. `translate_google_400_invalid_argument_language` | 400
    `{error:{status:"INVALID_ARGUMENT",message:"Source language is not supported"}}` |
    category unsupported_language, message `google: Source language is not supported`.
22. `translate_google_400_invalid_argument_other` | 400 INVALID_ARGUMENT without
    language word | category invalid_provider_response.
23. `translate_google_400_no_body` | 400 empty | message `google: http 400`,
    category invalid_provider_response.
24. `translate_google_resource_exhausted` | 400 status RESOURCE_EXHAUSTED |
    quota_exceeded.
25. `translate_google_429_text_body_ignored_as_detail` | 429 body
    `Too Many Requests` (plain text) | rate_limited; message
    `google: http 429` - Google's detail extractor reads only
    `error.message` in an object body (`google/mapper.ts:183-194`).
26. `translate_google_500_detail_truncated` | 500 with 10k-char error.message |
    message length < 220, ends `…`, category endpoint_unreachable.
27. `translate_libre_401` | 401 `{error:"Invalid API key"}` | auth category,
    message `libretranslate: http 401 - Invalid API key`.
28. `translate_libre_doc_regex_on_translate_400` | 400
    `{error:"Invalid request: file format not supported"}` | category
    unsupported_document_type (trap 22).
29. `translate_google_redirect_not_followed` | 302 + Location | 0 follow-up
    requests; category endpoint_unreachable, message contains
    `(HTTP 302) - Redirects are not followed; use the final URL as the endpoint in Settings.`.
30. `translate_google_bad_json_success` | 200 `<html>` | invalid_provider_response,
    `google: response body is not valid JSON`.
31. `translate_google_oversized_json` | 200 body > 1MiB | invalid_provider_response,
    message contains `1048576`.
32. `translate_timeout` | fake delays > requestTimeoutMs | 1 request seen;
    category endpoint_unreachable, message prefix `google: network error - `.
33. `translate_latest_wins` | two translates overlapping (first slow) | both 200 |
    first promise resolves null, second resolves value; both requests logged.
34. `translate_cancel_resolves_null` | translate then immediate
    translation:cancel | 200 (server still responds) | result null; NO second
    cancel-driven request; provider saw exactly one request to completion.
35. `translate_no_adapter` | fresh process, translate | (none) | verbatim
    `no active provider adapter - call setAdapter before translate`.
36. `cancel_idle` | translation:cancel alone | (none) | resolves undefined.
37. `detect_google_confidence` | translation:detect; POST /detect | 200
    detections matrix with confidence | `{detectedLanguage, confidence}` exact.
38. `detect_google_no_confidence` | 200 entry without confidence | result lacks
    the key.
39. `detect_libre_empty_array` | 200 `[]` | invalid_provider_response, verbatim
    `libretranslate: /detect response must be a non-empty array`.
40. `detect_google_row_empty` | 200 `data.detections=[[]]` | verbatim
    `google: /v2/detect row empty`.
41. `detect_not_cancellable` | detect, then translation:cancel, then detect
    completes | 200 | detect still returns value (no null path).
42. `language_list_cache_hit` | switch ok, then language:list(same id) | no new
    GET /languages | cached array identical.
43. `language_list_unknown_provider` | language:list("deepl") | (none) | `[]`.
44. `language_list_live_adapter_refresh` | adapter set, cache cleared,
    language:list | 1x GET /languages | refreshed list; cache now set.
45. `error_envelope_apperror` | any failing case above, inspect cross-IPC message |
    - | starts `[<category>] AppError: ` (and, via preload+wrapper,
    `formatErrorMessage` recovers the category id).
46. `error_envelope_plain_error` | switch ok (empty list), then
    language:list(same id, forces refresh); fake returns
    `data.languages[{language:"",name:"X"}]` | 200 | normalizeLanguage throws a
    plain Error out of language:list -> envelope
    `[unknown] Error: normalizeLanguage: providerCode must be non-empty`,
    formatted category `unknown`. Same failure inside provider:switch is caught
    and only appears in the `error` string field (`handlers.ts:120-122`).
47. `history_side_effect_detected` | renderer-level scenario: translate auto with
    detectedSourceLanguage es, historyEnabled true | 200 | `history:add` payload
    fields incl. `sourceLanguageCode:"es"`, one row in DB with ISO created_at.
48. `history_disabled_no_row` | same with historyEnabled false | 200 | `history:add`
    called, returns null, zero rows.
49. `target_history_mru_user_pick` | UI scenario: pick targets a,b,a | (none) |
    settings.app.targetHistory = `["a","b"]`; cap 5 and dedup on load.
50. `detect_collision_auto_switch` | UI scenario: auto source, target `es`,
    targetHistory ["fr"], translate returns detected es | 200 | target becomes
    `fr`, one re-issued translate to `fr`, `fr` NOT pushed into targetHistory,
    persistSelection wrote activeProvider.

Cases 47-50 run the renderer/oracle wrapper (ADR-003 contract harness drives
main handlers; these four need the small `useTranslation`/`useLanguagePair`
oracle loop or belong to the scenario layer). Mark accordingly in
`rust/app-cases/`.

---

## 7. Glossary

| term | meaning | citation |
|---|---|---|
| channel | named IPC request/response pair, single source of truth `electron/ipc/channels.ts:55-81` | channels.ts |
| descriptor | provider registration record (id, labels, fields, defaults, adapter factory) | `shared/providers/descriptor.ts:86-95` |
| DTO | serializable descriptor slice crossing IPC to UI | `descriptor.ts:101-107` |
| adapter | per-provider `TranslationProvider` implementation (getHealth, getSupportedLanguages, detectLanguage, translateText, capabilities, optional document methods) | `shared/providers/contract.ts:40-50` |
| kernel | shared provider HTTP core (`createProviderHttp`): fetch, timeout, redirect refusal, bounded bodies, error delegation | `electron/services/http/provider-http.ts` |
| orchestrator | latest-wins translate sequencing + adapter holder + cancel bookkeeping | `electron/services/translation/orchestrator.ts` |
| catalog | language cache keyed by provider id + selection revalidation | `electron/services/language-catalog/catalog.ts` |
| AppError | typed error with `category`, `retryable`, `cause` (cause dropped at IPC) | `shared/errors/mapper.ts:5-20` |
| safeHandler | IPC wrapper turning throws into `[category] Name: message` Errors | `electron/services/ipc/safe-handler.ts:22-42` |
| formatted error | renderer triple `{short, detail, category}` | `shared/errors/format.ts:51-103` |
| capability gate | `isFeatureAvailable(feature, readiness, appEnabled)`; defined + unit-tested, NO production caller found | `shared/capability-gate.ts:10-24`, grep 2026-11-30 |
| MRU / targetHistory | last-5 distinct user-picked target codes, most-recent-first | `shared/types/settings.ts:25`, `app/composables/useLanguagePair.ts:32-50` |
| detect collision | detected auto-source equals current target -> swap target from MRU | commit 327974a, `useTranslation.ts:71-103` |
| oracle | the Electron main-process handler set that the Rust core must match call-for-call | `rust/DECISIONS.md` ADR-003/006 |
| bounded body | streamed read that counts DECOMPRESSED bytes against a cap and cancels when exceeded | `electron/services/http/bounded-body.ts` |
| latest-wins | translate sequencing rule: only the newest request's result is returned; older results resolve null | `orchestrator.ts:33-70` |

---

## 8. Brief corrections

Facts in code that differ from the tasking brief; code wins per brief rule 6.

1. Brief: translation:translate has a "history write on success" side effect.
   Actual: the main-process handler writes no history; the renderer issues a
   separate `history:add` invoke afterwards
   (`app/composables/useTranslation.ts:59,105-120`; main side
   `electron/main/ipc-setup.ts:236-241`).
2. Brief: "auto-switch of the target on a detect collision" listed under channel
   ordering rules. Actual: it is renderer logic on the translate response's
   `detectedSourceLanguage`; `translation:detect` itself has no renderer caller
   (only `electron/preload/index.ts:101-102` exposes it) and no collision logic.
3. Brief: per-channel "payload validation". Actual: none of the six channels
   validates payloads at runtime in main (`ipc-setup.ts:108-132` casts only);
   zod touches this path only for provider settings inside adapter creation
   (`shared/providers/descriptor.ts:137-143`).
4. Brief: expects network/TLS error categories mappable per channel. Actual:
   the kernel wraps every transport throw as `endpoint_unreachable`
   (`provider-http.ts:125-135`) and `toErrorCategory` has no production caller,
   so `network_unavailable` and `tls_error` never surface from these six
   channels.
5. Brief lists `shared/capability-gate.ts` as behavior to port. Actual:
   `isFeatureAvailable` is exported and unit-tested but not called by any
   production code (`git grep` 2026-11-30); the UI consumes the `capabilities`
   JSON from `provider:switch` directly. Port it for API compatibility or drop
   it; nothing on these channels changes.
6. Brief: "body size limits including decompressed size" - confirmed: all caps
   (`65536`, `1048576`, download `104857600`) count decompressed bytes; also
   confirmed the declared-`Content-Length` pre-check is the only compressed-size
   signal and is skippable (missing/garbage header passes).
