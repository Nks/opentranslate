# RN-01 · IPC behavior inventory: document translation

Exact behavior of the document workflow, from code only. Every claim cites `path:line`
in this worktree at c37fa58. Strings inside backticks are verbatim, including the
em-dash character `-` that several of them contain.

Wiring: `registerDocumentChannels(() => orchestrator.getAdapter())`
(`electron/main/ipc-setup.ts:135`) registers five `ipcMain.handle` calls
(`electron/main/document-ipc.ts:14-33`), each wrapped in `safeHandler`
(`electron/services/ipc/safe-handler.ts:22-42`, dev flag defaults to false, so no
stack is appended). Channel names in `electron/ipc/channels.ts:76-80`:
`document:pick`, `document:drop`, `document:translate`, `document:status`,
`document:reveal`. Typed contract in `electron/ipc/channels.ts:258-278`.

## 0. Wire envelope

- Success: the plain result object crosses IPC as-is.
- Failure: any thrown error becomes `new Error(detail)` where
  `detail = \`[${category}] ${err.name}: ${err.message}\``
  (`electron/services/ipc/safe-handler.ts:30-39`). `AppError`'s name is
  `AppError`, its `category` is one of the ids in `shared/types/errors.ts:1-12`:
  `network_unavailable`, `endpoint_unreachable`, `tls_error`,
  `authentication_failure`, `unsupported_language`, `unsupported_document_type`,
  `quota_exceeded`, `rate_limited`, `invalid_provider_response`,
  `internal_app_error`. Missing category renders as `unknown`.
- Example rendered rejection: `[internal_app_error] AppError: document:translate: invalid request payload`
  (`tests/integration/document-selection.test.ts:73`).
- The raw `cause` never crosses IPC (`safe-handler.ts:38` comment; only the
  category + message do).
- Preload surface (`electron/preload/index.ts:121-140`):
  `pick()`, `translate(input)`, `status()`, `reveal()` send no extra data;
  `selectDroppedFile(file)` calls `webUtils.getPathForFile(file)`
  (Electron preload API, external dependency) and, if the result is the empty
  string, resolves `null` without any IPC call; otherwise invokes
  `document:drop` with `{ filePath }`.
- There is no `document:cancel` channel. A running translate cannot be aborted
  through the document API.

## 1. Channel `document:status`

- Handler path: `electron/main/document-ipc.ts:24` →
  `electron/services/documents/handlers.ts:132` → `service.status()`
  (`electron/services/documents/service.ts:105-137`).
- Request: none (`channels.ts:270-273`).
- Result shape: `DocumentStatusResponseShape` = `{ supported: boolean,
  formats?: string[], message?: string }` (`electron/ipc/document-shapes.ts:32-36`).
  The main-side producer always fills all three keys
  (`electron/services/documents/service.ts:32-36`).
- Resolution rule (`electron/services/documents/service.ts:105-129`):
  1. No adapter set (`getAdapter()` returns null): `{ supported: false,
     formats: [], message: 'No provider selected' }` (`service.ts:57-61`).
  2. Adapter lacks BOTH `getSupportedDocumentFormats` and `translateDocument`
     as functions (`service.ts:80-85`): `{ supported: false, formats: [],
     message: 'Document translation not supported by this provider' }`
     (`service.ts:63-67`). Google is here: its returned object has neither
     method (`electron/providers/google/adapter.ts:126-134`).
  3. Adapter method `getSupportedDocumentFormats()` returns an empty list:
     same UNSUPPORTED result (`service.ts:118-122`). This call hits the network
     every time (LibreTranslate `GET /frontend/settings`,
     `electron/providers/libretranslate/http-client.ts:151-158`); there is no
     cache.
  4. Otherwise: `{ supported: true, formats, message: 'Document translation available' }`
     (`service.ts:124-128`).
- Errors: `getSupportedDocumentFormats()` failures propagate, normalized to
  `AppError` (`service.ts:131-137`, `service.ts:94-100`). A formats lookup
  failure is surfaced, not reported as unsupported
  (`tests/unit/electron/document-service.test.ts:117-128`). LibreTranslate
  failure examples: 503 → `endpoint_unreachable`
  (`tests/unit/electron/libretranslate-documents.test.ts:143-152`).

| category | message (verbatim) | condition |
|---|---|---|
| (from adapter) | provider-specific, e.g. `libretranslate: network error - <msg>` | formats lookup throws (`electron/services/http/provider-http.ts:125-135`) |
| `invalid_provider_response` | `libretranslate: /frontend/settings response must be an object` | 2xx body is not a JSON object (`electron/providers/libretranslate/mapper.ts:121-127`) |
| `internal_app_error` | `document: translation failed unexpectedly` | thrown value is not an `AppError` (`service.ts:94-100`) |

- Side effects: none. State: does not touch selection or output.
- Renderer: `checkSupport()` calls it on page mount
  (`app/pages/documents.vue:84-87`) and after a provider switch
  (`app/composables/useDocumentTranslation.ts:121-126`). While pending, UI
  message is `Checking provider capability...`
  (`useDocumentTranslation.ts:17,43-45`); on failure `status` becomes null and
  the message falls to the error's `short` text, or `Unable to check document
  support` when the category is unknown (`useDocumentTranslation.ts:18,48-56`).

## 2. Channel `document:pick`

- Handler path: `document-ipc.ts:25` → `handlers.ts:133-146`.
- Request: none (`channels.ts:258-261`).
- Sequence (`handlers.ts:133-146`):
  1. `await deps.service.status()` (`handlers.ts:134`). A status error rejects
     `pick` before any dialog appears.
  2. `showOpenDialog({ properties: ['openFile'], filters })`
     (`handlers.ts:135-138`). Dependency: Electron `dialog.showOpenDialog`
     (native OS picker, `document-ipc.ts:19`); not ported further.
  3. Dialog filters (`handlers.ts:64-81`): when `formats.length === 0`,
     exactly one filter `{ name: 'All Files', extensions: ['*'] }`. Otherwise
     two filters: `{ name: 'Supported documents', extensions: <formats with the
     leading dot stripped> }` then `{ name: 'All Files', extensions: ['*'] }`.
     Verified: `tests/unit/electron/document-handlers.test.ts:130-182`.
  4. If `result.canceled` OR `result.filePaths[0] === undefined`: resolve
     `null`, selection untouched (`handlers.ts:139-143`). Note: a dialog that
     returns `canceled: false` with an empty `filePaths` is also treated as a
     cancel.
  5. Otherwise `select(filePath)` (`handlers.ts:98-116`):
     a. snapshot `adapter = deps.getAdapter()` (`handlers.ts:99`);
     b. `document = await service.inspect(filePath)` (`handlers.ts:100`) -
     full file screening runs here (section 7);
     c. if `deps.getAdapter() !== adapter` (instance identity), throw
     `document:select: the provider changed while the file was being checked - Select the file again.`
     (`handlers.ts:91-96,102-104`; category `internal_app_error`. The string
     `document:select` is not a channel name; kept verbatim as a quirk);
     d. store allowlisted selection `{ filePath, adapter }`
     (`handlers.ts:106-109`), replacing any previous one;
     e. return `{ filePath, fileName, extension }` from the inspect result
     (`handlers.ts:111-115`). `filePath` is the path AS GIVEN (dialog value,
     not realpath); `fileName`/`extension` come from the realpath-resolved
     document (`electron/services/documents/source-file.ts:141-146`).
- Result shape: `DocumentPickResponseShape | null` = `{ filePath: string,
  fileName: string, extension: string }` or `null`
  (`channels.ts:258-261`, `electron/ipc/document-shapes.ts:6-10`).
- Errors: all of section 7's screening errors (network path, non-absolute,
  unreadable, symlink-swap, non-regular, empty, too large, unsupported
  extension), plus the provider-changed error above, plus status errors.
- Verified happy path: a file named `Notes.TXT` returns
  `{ fileName: 'Notes.TXT', extension: '.txt' }`
  (`tests/integration/document-selection.test.ts:33-43`).
- Side effects: one native dialog; one provider round trip (`/frontend/settings`)
  from the status call plus one more from `inspect`'s `resolveTarget`
  (`service.ts:155-167`, `service.ts:169-177`) - two format lookups per pick.
- State: replaces the main allowlist entry; old selection no longer
  translatable (`tests/unit/electron/document-handlers.test.ts:67-88`).
  Renderer stores the result and clears `outputPath` and error
  (`useDocumentTranslation.ts:100-104`). While `translating`, `pickFile()`
  is a no-op (`useDocumentTranslation.ts:129-131`).

## 3. Channel `document:drop`

- Handler path: `document-ipc.ts:26-28` → `handlers.ts:147-156`.
- Request: `{ filePath: string }`, zod `strictObject`
  (`shared/schemas/document-request.ts:38-40`) over
  `documentFilePathSchema` (`shared/schemas/document-request.ts:24-30`):
  min length 1, max `4096` (`MAX_FILE_PATH_LENGTH`,
  `shared/schemas/document-request.ts:7`), must not contain a NUL byte
  (`\u0000`, refine message `filePath must not contain NUL bytes`). Unknown
  keys are rejected (strict). Only the preload bridge sends this; the renderer
  never supplies paths (`electron/ipc/document-shapes.ts:12-19`).
- Validation failure: `document:drop: invalid request payload`,
  category `internal_app_error` (`handlers.ts:83-85,151-153`). Malformed
  payloads verified: `null`, `{}`, `{ filePath: '' }`, and a valid object plus
  an extra key (`tests/unit/electron/document-handlers-drop-reveal.test.ts:51-70`).
- Result shape: `DocumentPickResponseShape` (never null; the empty-path case
  is caught earlier in preload and never reaches this channel).
- Behavior: identical `select()` path as pick (section 2 step 5), so all
  section 7 errors apply, and a failed drop keeps the PREVIOUS selection
  (`tests/unit/electron/document-handlers-drop-reveal.test.ts:79-95`).
- Verified rejections: a directory (`not a regular file`), the UNC-style path
  `\\attacker\share\notes.txt` (`network paths`), a missing file
  (`could not be opened`) - `tests/integration/document-selection.test.ts:56-62`.
- Renderer side (`useDocumentTranslation.ts:144-177`): ignored while
  `translating`; if not `supported`, sets an error `{ short: statusMessage,
  category: unsupported_document_type }`; more or fewer than one dropped file
  gives `Drop exactly one file.` (`useDocumentTranslation.ts:158-161`);
  preload's null (non-local File, e.g. a text fragment) gives `The dropped
  item is not a file. Drop a file from your computer.`
  (`useDocumentTranslation.ts:173`).

## 4. Channel `document:translate`

- Handler path: `document-ipc.ts:29-31` → `handlers.ts:157-171`.
- Request zod (`shared/schemas/document-request.ts:32-36`), `strictObject`:
  - `filePath`: same `documentFilePathSchema` as drop (min 1, max 4096, no
    NUL).
  - `sourceLanguage`: discriminated union on `mode`
    (`shared/schemas/document-request.ts:14-22`): `{ mode: 'auto' }` or
    `{ mode: 'explicit', code }`, both `strictObject`; `code` must match
    `documentLanguageCodeSchema` = `/^[A-Za-z]{2,8}(?:-[A-Za-z0-9]{1,8}){0,3}$/`
    with max length 35 (`shared/schemas/document-request.ts:5-12`).
  - `targetLanguage`: same code schema. This regex makes path traversal
    impossible; `../../ru` is rejected by zod
    (`tests/integration/document-selection.test.ts:64-75`).
- Payload validation failure: `document:translate: invalid request payload`,
  category `internal_app_error` (`handlers.ts:157-163`). Verified cases:
  `null`, `'report.txt'`, traversal target, extra key `outputPath`
  (`tests/unit/electron/document-handlers.test.ts:90-116`).
- Allowlist checks (`handlers.ts:118-129,165`):
  - `selection?.filePath !== request.filePath` → `document:translate: file was
    not selected through the document picker`, `internal_app_error`. String
    equality only; a translated file must use the exact same path string it
    was picked/dropped with (`document-handlers.test.ts:36-65`).
  - `selection.adapter !== deps.getAdapter()` (instance identity) →
    `document:translate: the provider changed since the file was selected -
    Select the file again.`, `internal_app_error`
    (`handlers.ts:91-96,126-128`). Verified end to end: `provider:switch` then
    `document:translate` rejects and nothing uploads
    (`tests/integration/document-translation.test.ts:88-94`).
- Service run (`service.ts:179-206`), in order:
  1. `resolveTarget()`: re-check adapter exists + has both document methods +
     `getSupportedDocumentFormats()` is non-empty (fresh network call). Errors:
     `no active provider adapter` (`internal_app_error`, `service.ts:139-143`);
     `provider "<id>" does not support document translation`
     (`unsupported_document_type`, `service.ts:87-92`) - `<id>` is the raw
     adapter id; empty formats throws the same unsupported error
     (`service.ts:155-167`).
  2. `loadSourceDocument(filePath, formats)` (`service.ts:183`): re-runs the
     FULL file screening and reads bytes (section 7). A file picked earlier is
     re-validated and re-read now; content is whatever is on disk at translate
     time.
  3. `provider.translateDocument({ fileName, content, sourceLanguage,
     targetLanguage })` (`service.ts:184-189`). `fileName` is the basename of
     the REALPATH (`source-file.ts:143`), not the picked symlink name.
  4. `buildOutputFilename(realPath, targetLanguage)` =
     `<dir>/<name>.<targetLanguage>.translated<ext>` where `ext` is
     `path.extname` of the realpath, case preserved
     (`service.ts:69-78`; spec `docs/opentranslate-desktop-spec.md:318-319`;
     e.g. `/docs/report.pdf` + `es` → `/docs/report.es.translated.pdf`,
     `tests/unit/electron/document-service.test.ts:33-48`).
  5. `writeDocumentAtomically(outputPath, translatedBytes)` (section 7).
  6. Return `{ outputPath, provider }` where `provider` is the adapter's own
     provider id string (`service.ts:194-197`).
- Result shape: `DocumentTranslateResponseShape | null` = `{ outputPath:
  string, provider: string }` (`channels.ts:266-269`,
  `electron/ipc/document-shapes.ts:27-30`). The handler never returns null;
  the `| null` is preload/contract type noise (see "Brief corrections").
- On success the handler stores `lastOutputPath = result.outputPath`
  (`handlers.ts:167-169`). A failed translate leaves the old `lastOutputPath`
  (`tests/unit/electron/document-handlers-drop-reveal.test.ts:156-172`).
- Provider/transport errors (all surface as their normalized `AppError`; the
  service passes `AppError` through unchanged, `service.ts:94-100`):
  see sections 7 and 8 tables (upload, download, mapping).

| category | message (verbatim template) | condition |
|---|---|---|
| `internal_app_error` | `document:translate: invalid request payload` | zod fail (`handlers.ts:157-163`) |
| `internal_app_error` | `document:translate: file was not selected through the document picker` | path string not equal to current allowlist entry (`handlers.ts:118-124`) |
| `internal_app_error` | `document:translate: the provider changed since the file was selected - Select the file again.` | adapter instance changed (`handlers.ts:91-96,126-128`) |
| `internal_app_error` | `no active provider adapter` | adapter null at translate time (`service.ts:139-143`) |
| `unsupported_document_type` | `provider "<id>" does not support document translation` | adapter lacks methods or formats list is now empty (`service.ts:87-92,155-167`) |
| `internal_app_error` | `document: translation failed unexpectedly` | raw non-`AppError` from anywhere below (`service.ts:94-100`, `tests/unit/electron/document-service.test.ts:234-253`) |
| (from adapter/loader) | see section 7 + 8 | screening, upload, download failures |

- Renderer (`useDocumentTranslation.ts:179-205`): no-op unless
  `canTranslate` and a file and a target language exist; sets `translating`
  true, clears error and `outputPath`; on success stores `outputPath`; on
  failure `showError`; finally `translating` false. UI: result panel only when
  `outputPath` present (`app/pages/documents.vue:136-140`).

## 5. Channel `document:reveal`

- Handler path: `document-ipc.ts:32` → `handlers.ts:172-181`.
- Request: none (`channels.ts:274-277`). The handler accepts NO argument; any
  payload sent is ignored (`document-ipc.ts:32` drops the event arg; verified:
  invoking reveal with `{ outputPath: '/etc/passwd' }` still reveals main's
  own last output, `tests/integration/document-translation.test.ts:88` +
  `tests/unit/electron/document-handlers-drop-reveal.test.ts:139-154`).
- Result: `void`.
- Behavior: `lastOutputPath === null` → `document:reveal: no translated file
  to show yet`, `internal_app_error` (`handlers.ts:173-178`). Otherwise
  `shell.showItemInFolder(lastOutputPath)` (`handlers.ts:180`; dependency:
  Electron `shell` → Finder/Explorer, `document-ipc.ts:20`).
- State: reveal reads the LAST SUCCESSFUL translate output, surviving later
  failures, provider switches, and new selections (`lastOutputPath` is only
  ever assigned on translate success, `handlers.ts:168`).

## 6. Selection state and clearing

There is no explicit state enum. The states below are the observed ref/closure
combinations; a contract harness should treat them as the state machine.

Main process (`handlers.ts:87-89` closure):
- `selection: { filePath, adapter } | null` - set only by successful
  pick/drop (`handlers.ts:106-109`). Replaced by every newer successful
  pick/drop. Never set to null again; a stale entry only fails the
  `assertSelected` adapter-identity check at translate time
  (`handlers.ts:118-129`).
- `lastOutputPath: string | null` - set only on translate success
  (`handlers.ts:167-168`). Never cleared.

Renderer (`useDocumentTranslation.ts:33-39`): `status`, `checking`,
`selection`, `outputPath`, `translating`, `error`.

| logical state | main | renderer refs |
|---|---|---|
| idle | selection null (fresh app) | selection null, outputPath null, translating false, error null |
| picked | selection `{filePath, adapter}` | selection set, outputPath null, error cleared |
| translating | (unchanged) | translating true, outputPath null, error cleared |
| done | lastOutputPath = outputPath | outputPath set, translating false |
| failed | (unchanged; stale lastOutputPath survives) | translating false, error set |

What clears/invalidates a selection:
1. A newer successful `document:pick` / `document:drop` (main allowlist is
   replaced; failed pick/drop keeps the old one,
   `document-handlers-drop-reveal.test.ts:79-95`).
2. Provider change: `provider:switch` always builds a NEW adapter instance and
   sets it (`electron/services/translation/handlers.ts:92-103`; it is the only
   caller of `setAdapter`, grep of `electron/`). Main detects changed identity
   at the next translate (section 4). The renderer's Documents page calls
   `onProviderChanged()` after switching from the page header
   (`app/pages/documents.vue:75-78`), which clears selection, outputPath and
   error, then re-runs `checkSupport()`
   (`useDocumentTranslation.ts:121-126`).
3. Settings change: `settings:update` does NOT rebuild the adapter and does
   NOT clear the main selection (no `setAdapter` call outside
   `provider:switch`; the update handler does not touch documents,
   `electron/main/ipc-setup.ts:163-166`). A selection made before an endpoint
   edit stays translatable against the OLD adapter until a `provider:switch`
   happens. The renderer Documents page does not observe settings at all.

## 7. File handling

### 7.1 Path screening (pick + drop + translate all run this)

Order per open (`source-file.ts:121-153`), then extension, then size/read:

1. `NETWORK_PATH_RE = /^[\\/]{2}/` test on the raw string: paths starting with
   two backslashes or two forward slashes → `document: network paths are not
   supported - Copy the file to a local folder.`, `unsupported_document_type`
   (`source-file.ts:53,75-81`). The leading-`\\` UNC form is a Windows
   concept: Windows only, dropped in rust-next. The leading-`//` form fires
   identically on macOS/Linux, so keep the rule (or decide consciously) for
   the Rust port; a POSIX path like `//foo` normally resolves to `/foo`.
   Verified for both spellings: `tests/unit/electron/document-source-file.test.ts:71-79`.
2. `!path.isAbsolute(filePath)` → `document: file path must be absolute`,
   `internal_app_error` (`source-file.ts:83-85`;
   `tests/integration/document-selection.test.ts:96-101`).
3. `realpath(filePath)` then `open(realPath, O_RDONLY | O_NOFOLLOW |
   O_NONBLOCK)` (`source-file.ts:56-58,128-129`). Any throw →
   `document: file could not be opened - Pick the file again.`,
   `internal_app_error` (`source-file.ts:60-66`); message never contains the
   path (`document-source-file.test.ts:88-93`). Symlinks: `realpath` FOLLOWS
   the link and returns the real target; `O_NOFOLLOW` then guarantees the
   opened object is not a symlink at that resolved name, and `O_NONBLOCK`
   stops a FIFO from blocking `open()` (comment `source-file.ts:55`). On
   Windows `O_NOFOLLOW`/`O_NONBLOCK` are `undefined` (treated as 0): Windows
   only difference, dropped in rust-next.
4. Identity check: `handle.stat()` dev+ino must equal `lstat(realPath)`
   dev+ino, and the `lstat` must not report a symlink
   (`source-file.ts:88-99,135-136`); mismatch → `document: file changed while
   it was being opened - Pick the file again.`, `internal_app_error`. This
   closes the realpath→open TOCTOU window (path swapped to another file or to
   a symlink between steps 3's two calls).
5. `assertRegularFile` on the HANDLE's stat (`source-file.ts:101-119`):
   - not `isFile()` → `document: not a regular file - Pick a document file.`,
     `unsupported_document_type`. Covers directories, char devices
     (`/dev/null`), FIFOs (`document-source-file.test.ts:95-118`).
   - `size === 0` → `document: file is empty - Pick a non-empty document.`,
     `unsupported_document_type` (`source-file.ts:109-114`).
   - `size > MAX_DOCUMENT_UPLOAD_BYTES` → too-large error below.
6. Extension gate (after open): `assertSupportedExtension(document, formats)`
   (`source-file.ts:155-169`): `formats.includes(document.extension)` or
   throw `document: unsupported file type "<ext>" - Supported formats:
   <comma-joined formats>` with `<label>` = `"<ext>"` when the extension is
   non-empty, else the literal `without extension` (`source-file.ts:163-167`),
   `unsupported_document_type`. Verified: picking `report.pdf` against a
   `.txt, .odt` deployment yields the whole message
   (`tests/integration/document-translation.test.ts:45-54`).
7. Size limit during read (load only): `tooLarge()` → `document: file is too
   large - Maximum size is 50 MiB.`, `unsupported_document_type`
   (`source-file.ts:52,68-73`). `50 MiB` is computed from
   `MAX_DOCUMENT_UPLOAD_BYTES = 50 * 1024 * 1024` (`shared/documents/limits.ts:4`).
   Exactly-at-limit file is accepted; limit+1 rejected
   (`document-source-file.test.ts:129-142`).

### 7.2 Reading the source

- `inspect` (pick/drop time): open + checks, handle closed, bytes NOT read
  (`source-file.ts:198-211`).
- `load` (translate time): open + checks + `readAtMost(handle,
  MAX_DOCUMENT_UPLOAD_BYTES)` on the SAME handle (`source-file.ts:213-237`).
  Chunked 64 KiB reads (`source-file.ts:54`), allocating at most `max + 1`
  bytes total, so a file that grew past 50 MiB after the stat is caught:
  `too-large` → tooLarge error (`source-file.ts:171-196`). A raw (non
  `AppError`) read failure maps to `document: file could not be opened - Pick
  the file again.` (`source-file.ts:232-233`).
- The whole file is held in memory as one `Uint8Array` (cap 50 MiB)
  (`shared/documents/limits.ts:4`).

### 7.3 Supported formats and the 64-entry cap

- Normalization (`shared/documents/formats.ts`): each provider-reported entry
  is trimmed + lowercased, a leading `.` is added when absent, and must match
  `/^\.[a-z0-9]{1,16}$/` (`formats.ts:1,13-18`); anything else (non-string,
  empty, multi-dot, path chars, spaces, unicode) is dropped. Duplicates are
  removed keeping first-seen order; at most `MAX_DOCUMENT_FORMATS = 64`
  entries survive (`formats.ts:4,25-43`).
- File extension is normalized the same way (`extname` of realpath →
  `.txt` from `Report.PDF`; unmatchable → empty string)
  (`source-file.ts:144`).
- LibreTranslate source of truth (`http-client.ts:151-158`,
  `mapper.ts:121-136`): `GET /frontend/settings` → if HTTP 404, treated as
  empty list (deployment has no file API, `http-client.ts:152-157` +
  `tests/unit/electron/libretranslate-documents.test.ts:154-160`); if JSON
  body is not an object → `libretranslate: /frontend/settings response must be
  an object` (`invalid_provider_response`, `mapper.ts:121-127`); if
  `filesTranslation === false` OR `supportedFilesFormat` is not an array →
  empty list (`mapper.ts:131-133`); otherwise the normalized list. Other 4xx/
  5xx surface as mapped errors (`provider-http.ts:174-182`).
- Google: reports no formats, no document methods at all
  (`electron/providers/google/adapter.ts:106-115,126-134`);
  `supportsDocumentTranslation()` is hardcoded `false` with a "no fake
  capabilities" comment (`google/adapter.ts:106-115`).

### 7.4 Upload shape (LibreTranslate)

`POST <base>/translate_file` (`http-client.ts:170-189`):

- multipart/form-data via undici `FormData` (`provider-http.ts:164-169`:
  `URLSearchParams` bodies get urlencoded; anything else is passed through to
  fetch, which sets the multipart boundary).
- Fields, in insertion order (`http-client.ts:171-175`):
  - `file`: the full document bytes as a `Blob`, filename = basename of the
    realpath (`service.ts:184-186` → `http-client.ts:172`; verified name
    `report.pdf`/`notes.txt`, `tests/unit/electron/libretranslate-documents.test.ts:186-187`,
    `tests/integration/document-translation.test.ts:65-66`).
  - `source`: `'auto'` when `sourceLanguage.mode === 'auto'`, else the explicit
    code (`mapper.ts:50-52`; verified `auto` and `en`/`de`,
    `tests/integration/document-translation.test.ts:67,90`).
  - `target`: `targetLanguage` verbatim (`http-client.ts:174`).
  - `api_key`: ONLY when the vault secret exists and is non-empty
    (`http-client.ts:102-110`). Absent key → no `api_key` field at all
    (`tests/unit/electron/libretranslate-documents.test.ts:190`).
- Headers: `Accept: application/json` (`provider-http.ts:152-156`); no auth
  header (LibreTranslate has none); `redirect: 'manual'`
  (`provider-http.ts:160-162`).
- Timeout: `documentTimeoutMs = max(settings.requestTimeoutMs,
  DOCUMENT_REQUEST_TIMEOUT_MS)` = at least 300000 ms
  (`http-client.ts:97-100`, `shared/documents/limits.ts:10`). The
  `/frontend/settings` probe does NOT get this extended timeout; it uses the
  plain `settings.requestTimeoutMs` (`http-client.ts:75-95`).
- The upload file bytes are the file as re-read at translate time, NOT as
  inspected at pick time (section 4 step 2).

### 7.5 Download handling

- The upload response is parsed JSON (1 MiB JSON cap, section 8 table) and
  must carry `translatedFileUrl`: a non-empty string, else
  `libretranslate: /translate_file response missing translatedFileUrl`,
  `invalid_provider_response` (`mapper.ts:138-151`;
  `libretranslate-documents.test.ts:260-266`).
- Origin lock: the URL must parse and share scheme+origin with the configured
  endpoint base (`provider-http.ts:96-109,219-225`); otherwise
  `libretranslate: download URL is not on the configured endpoint origin`,
  `invalid_provider_response`, and the URL is never contacted
  (`tests/integration/document-translation.test.ts:95-103`). An endpoint with
  a path prefix (`https://host/libre/`) accepts same-origin downloads under
  the prefix (`libretranslate-documents.test.ts:229-242`).
- The download request: `GET <translatedFileUrl>`, headers `Accept: */*`
  ONLY, `redirect: 'manual'`, no `api_key`, no auth header
  (`provider-http.ts:219-234`; the key never appears in the URL or headers,
  `libretranslate-documents.test.ts:214-227`,
  `tests/integration/document-translation.test.ts:71`).
- Redirects: any 3xx or opaqueredirect → `libretranslate: endpoint answered
  with a redirect (HTTP 302) - Redirects are not followed; use the final URL
  as the endpoint in Settings.`, `endpoint_unreachable`
  (`provider-http.ts:111-113,137-148`; verified target never contacted,
  `tests/integration/document-translation.test.ts:105-111`).
- Caps (`shared/documents/limits.ts:7` = `104857600`):
  - Declared length first: `content-length > maxBytes` → body cancelled,
    `libretranslate: downloaded file exceeds 104857600 bytes`,
    `invalid_provider_response` (`provider-http.ts:200-205,240-246`).
  - Streamed bytes next: `readBoundedBody` counts received chunks, cancel at
    first byte over the cap, same error (`provider-http.ts:248-252`,
    `electron/services/http/bounded-body.ts:8-47`). A stream error maps to
    `libretranslate: download interrupted - <msg>`, `endpoint_unreachable`
    (`provider-http.ts:207-217`).
  - A null body yields an empty `Uint8Array` with no error
    (`bounded-body.ts:12-17`); see traps.
- The downloaded bytes are written to disk UNMODIFIED
  (`service.ts:192`, spec `docs/opentranslate-desktop-spec.md:320`).

### 7.6 Output naming, collisions, atomic write

- Name: `<dirname>/<basename minus ext>.<targetLanguage>.translated<ext>`
  (`service.ts:69-78`), built from the realpath. No collision detection: the
  target is replaced (`tests/unit/electron/document-output-file.test.ts:73-80`).
- Write (`output-file.ts:34-58`): create `<outputPath>.<randomUUID()>.partial`
  with `flag: 'wx'` (fail-if-exists), write bytes, (Windows only, dropped in
  rust-next:) write the Mark-of-the-Web, then `rename(partial, outputPath)`.
  Rename replaces whatever sits at the output path, including a symlink,
  without writing through it (`tests/unit/electron/document-output-file.test.ts:82-92`).
- Failure at any step: `rm(partial, { force: true })`, then
  `document: could not save the translated file (<code>) - Check that the
  folder is writable and has free space.`, `internal_app_error`; `<code>` is
  the fs error's `code` property or the literal `unknown`
  (`output-file.ts:12-18,47-57`). A directory at the output path reproduces
  it; message never echoes the path
  (`document-output-file.test.ts:94-110`).

### 7.7 Mark-of-the-Web / quarantine

- Windows (Windows only, dropped in rust-next): after the partial is created
  and BEFORE the rename, `writeFile(\`${partialPath}:Zone.Identifier\`,
  '[ZoneTransfer]\r\nZoneId=3\r\n')` (`output-file.ts:10,20-32`). Failure is
  logged as `[documents] could not write the Zone.Identifier mark <code>` via
  `console.error` and the save still succeeds (FAT32/exFAT comment
  `output-file.ts:27-31`; `tests/unit/electron/document-output-zone.test.ts`).
  No `Zone.Identifier` is written on non-win32 platforms
  (`tests/unit/electron/document-output-file.test.ts:65-71`).
- macOS: the app code writes NO xattr. The packaged app sets
  `LSFileQuarantineEnabled: true` in `Info.plist`
  (`electron-builder.yml:37`, extendInfo) which makes macOS Gatekeeper add
  `com.apple.quarantine` to every file the app creates
  (`docs/security.md:130-136`, `docs/architecture.md:858-862`). The only value
  check in-repo is the packaged e2e assertion that the output's attribute
  matches `/^0\d{3};/` (`tests/e2e/packaged-documents.e2e.ts:38-44`). OS
  behavior beyond that is an external dependency (Gatekeeper), not ported
  logic; the Rust macOS app needs the same plist key, not a code change.

### 7.8 Reveal

`shell.showItemInFolder(lastOutputPath)` (section 5). Dependency: Electron
`shell`, which delegates to the OS file manager. The path revealed is always
one main itself wrote; renderer input is structurally ignored.

## 8. LibreTranslate error mapping (upload responses)

`throwLibreHttpError(status, body)` →
`libretranslate: http <status> - <truncated detail>`; detail = body string,
or `body.error` string, or the literal `unknown`, truncated to 200 chars with
a trailing `…` (`mapper.ts:153-187`,
`shared/errors/http-mapper.ts:5-15`; oversized detail kept out of the IPC
message: `tests/integration/document-translation.test.ts:121-133`).
Categories: `status 400/403` whose detail matches
`/file format not supported|files translation are disabled/i` (case
insensitive) → `unsupported_document_type` (`mapper.ts:47-48,162-169`);
otherwise the generic map 401/403 → `authentication_failure`, 402 →
`quota_exceeded`, 429 → `rate_limited`, 400 → `invalid_provider_response`,
404/5xx → `endpoint_unreachable`, else `invalid_provider_response`
(`shared/errors/http-mapper.ts:23-49`). Verified matrix
(`libretranslate-documents.test.ts:278-290`): 400
`Invalid request: file format not supported` →
`unsupported_document_type`; 403 `Files translation are disabled on this
server.` → `unsupported_document_type`; 403 `Invalid API key` →
`authentication_failure`; 429 → `rate_limited`; 500 → `endpoint_unreachable`.
JSON-body errors from `execute`/`readJsonBody`
(`electron/services/http/response-body.ts:33-62`): `libretranslate: response
interrupted - <msg>` (`endpoint_unreachable`), `libretranslate: response body
exceeds 1048576 bytes` and `libretranslate: response body is not valid JSON`
(`invalid_provider_response`). Network-level failures:
`libretranslate: network error - <msg>` (`endpoint_unreachable`,
`provider-http.ts:125-135`).

## 9. Capability gating

When document translation is ENABLED end to end:
1. A provider adapter is set, and
2. it exposes both `getSupportedDocumentFormats` and `translateDocument`
   (`service.ts:80-85`), and
3. `getSupportedDocumentFormats()` returns a non-empty list right now
   (`service.ts:118-128`; LibreTranslate: `/frontend/settings` 200 with
   `filesTranslation !== false` and an array `supportedFilesFormat` with at
   least one valid entry).

DISABLED paths and the verbatim reason text shown:
- No adapter: main message `No provider selected` (`service.ts:57-61`).
- Adapter without document methods (Google): main message `Document
  translation not supported by this provider` (`service.ts:63-67`).
- Adapter with methods but empty formats: same message
  (`service.ts:114-122`).
- Formats lookup error: `document:status` REJECTS instead of reporting
  unsupported (`service.ts:131-137`,
  `tests/unit/electron/document-service.test.ts:117-128`); the renderer then
  shows the formatted error's `short` text, or `Unable to check document
  support` when the category is unknown
  (`useDocumentTranslation.ts:18,48-56`).
- Capability object: adapters' `getCapabilities().documentTranslation` -
  LibreTranslate from `probeDocumentSupport()` which swallows errors as
  `false` (`libretranslate/adapter.ts:70-79`,
  `http-client.ts:160-168`); Google always `false`
  (`google/adapter.ts:117-124`). This flag reaches the renderer store via
  `provider:switch` (`app/composables/useTranslation.ts:177`), but the
  Documents page never reads it; gating there goes through
  `document:status` (finding: see Brief corrections 6).
- UI disabled states (`useDocumentTranslation.ts:68-88`, verbatim):
  drop zone disabled when `!supported || translating`
  (`app/pages/documents.vue:122-127`); translate blocked with reason:
  provider status message (when unsupported) | `Choose or drop a document
  first.` | `This provider does not accept <ext> files. Supported formats:
  <comma list>` (or `This provider does not accept files without an
  extension. Supported formats: <comma list>`) | `Select a target language.`
- Renderer-only unsupported message: when `status.message` is absent
  (`formats?`/`message?` are optional on the wire), fallback `Document
  translation available` / `Document translation not supported by the active
  provider` (`useDocumentTranslation.ts:59-62`; note: "the active provider",
  differing from main's "this provider").

`shared/capability-gate.ts:10-24` (`isFeatureAvailable(feature, readiness,
appEnabled)`) is the generic gate for Settings-UI readiness
(`docs/architecture.md:479-484`); nothing on the document IPC path calls it
(grep across `app/`, `shared/`, `electron/`).

## 10. Traps for a Rust port

- TOCTOU pick→translate: the pick only allowlists the path STRING; bytes are
  re-read at translate (section 4). A picked `.txt` whose inode is later
  swapped to a different `.txt` still uploads (extension check passes on the
  new inode, per-open identity checks only guard within one open). A contract
  test that mutates a picked file between pick and translate pins the current
  behavior: translate uploads the NEW bytes.
- TOCTOU realpath→open: must be closed exactly as `source-file.ts:128-136`
  (realpath, open with `O_NOFOLLOW`, then dev+ino equality against
  `lstat(realPath)` plus "not a symlink"). Rust `std::fs::File::open` follows
  links by default; use `O_NOFOLLOW` via `OpenOptions::custom_flags` or open
  `O_PATH`-style semantics per platform.
- Symlink FOLLOWING is intended at resolution time: a symlink named
  `notes.pdf` pointing at extension-less `notes` is rejected as
  `without extension` (`document-source-file.test.ts:154-163`), and the
  upload `fileName` is the TARGET's basename, not the link's
  (`source-file.ts:143`, `service.ts:185`).
- Returned `filePath` on pick/drop is the pre-realpath input string;
  `assertSelected` compares raw strings. A picked `/tmp -> /private/tmp`
  symlinked dir means translate must send the SAME string; a normalized
  `/private/tmp/...` request fails `not selected through the document
  picker`. Do not normalize selection paths in Rust unless you also change
  this contract.
- Unicode file names: nothing normalizes (no NFC/NFD folding). macOS HFS/APFS
  normalize differently from Linux; the extension regex
  `/^\.[a-z0-9]{1,16}$/` rejects unicode extensions outright, and multipart
  filename encoding is undici's behavior (external). Pin behavior with unicode
  contract cases rather than assuming.
- Extension case: `Notes.TXT` → `.txt` (`formats.ts:14`,
  `tests/integration/document-selection.test.ts:33-43`). The OUTPUT filename
  keeps the ORIGINAL case of the extname (`service.ts:74-77`; no test pins
  `Report.PDF` → `Report.ru.translated.PDF`; add one in Rust).
- `extname` semantics: `archive.tar.gz` → ext `.gz`; hidden file `.txt` →
  empty ext (normalize rejects the bare `.`) → label `without extension`.
  Match Rust `Path::extension()` differences (it returns `gz` for tar.gz too,
  but treats `.txt` differently) with explicit tests.
- Very large / growing files: stat-size gate, then read up to `50 MiB + 1`
  (`source-file.ts:171-196`). Whole file in RAM. The content-length gate on
  download reads `Number(headers.get('content-length'))`: a missing header
  gives `NaN`, and `NaN > max` is false, so streaming is the real guard
  (`provider-http.ts:240-246`).
- gzip expansion: the repo contains no content-encoding handling (grep: none
  in `electron/services/http/`). undici's fetch decodes `Content-Encoding`
  transparently (external dependency: undici internals; digging stops here).
  Practical consequence: `content-length` is the COMPRESSED size while
  `readBoundedBody` counts DECOMPRESSED bytes, so a gzip-bombed download can
  pass the header gate and must be caught by the streamed 100 MiB cap. The
  Rust port must apply its byte cap AFTER decompression. reqwest's default
  gzip/br feature behaves the same; keep the cap post-decode and test with a
  small compressed payload that expands over the cap.
- Empty download body: a 200 with no body writes a ZERO-byte output file
  without error (`bounded-body.ts:12-17`, no minimum-size check on the
  download path; the empty-file rule only covers the source
  `source-file.ts:109-114`). Decide + pin in a contract case.
- Status is never cached: every `document:status`, `pick`, `drop`, `translate`
  issues fresh `/frontend/settings` requests; a harness must expect multiple
  probes per flow (pick = 2).
- Two format lookups per pick (`handlers.ts:134` status + `service.ts:171`
  inspect's resolveTarget): a flaky server can fail between them; keep counts
  identical in Rust.
- `document:select` appears inside error strings although no such channel
  exists (`handlers.ts:103`); message text is part of the contract - copy it
  verbatim or amend deliberately.
- `lastOutputPath` survives provider switches and failures: `reveal` after a
  switch still opens Finder at the old file (`handlers.ts:168,172-181`).
- Settings edits do not invalidate anything document-side (section 6 item 3);
  translating after changing the LibreTranslate endpoint but without
  re-switching uses the old endpoint. Preserve or consciously change.
- `402 → quota_exceeded`, and a 403 carrying the `files translation are
  disabled` detail wins over auth mapping (`mapper.ts:162-169` order: the
  document-rejection regex runs before the status map).
- Windows-only rules to drop at cutover (ADR-002, `rust/DECISIONS.md`
  ADR-002): UNC leading-`\\` rejection (the `//` half still applies),
  `O_NOFOLLOW`/`O_NONBLOCK` being undefined there
  (`source-file.ts:55-58`), `:Zone.Identifier` marking
  (`output-file.ts:20-32`).
- Native dialog + reveal are OS dependencies (Electron `dialog`,
  `shell.showItemInFolder`); the Rust core should expose them as ports the UIs
  implement, with the same allowlist rule: never open or reveal a
  renderer-supplied path.

## 11. Proposed contract cases

Channel calls below go through the IPC layer (Node oracle) / core API (Rust),
against a fake LibreTranslate (paths `/frontend/settings`, `/translate_file`,
`/download_file/*` mirroring `tests/support/libre-emulator.ts:87-145`) and a
fake dialog. Compare the rendered error string `[category] AppError: message`
(section 0) exactly, and request bodies by form field, not boundary text.

| name | calls in order | fake server responses and files it needs | what to compare |
|---|---|---|---|
| status-no-adapter | document:status | none; adapter unset | result `{supported:false,formats:[],message:'No provider selected'}` |
| status-formats-normalized | document:status | /frontend/settings 200 `{filesTranslation:true,supportedFilesFormat:['.TXT','pdf']}` | `{supported:true,formats:['.txt','.pdf'],message:'Document translation available'}` |
| status-disabled-flag | document:status | 200 `{filesTranslation:false,supportedFilesFormat:[]}` | `supported:false`, message `Document translation not supported by this provider` |
| status-404 | document:status | /frontend/settings 404 | `supported:false` + unsupported message |
| status-bad-shape | document:status | 200 body `42` | rejects `[invalid_provider_response] AppError: libretranslate: /frontend/settings response must be an object` |
| status-down | document:status | 503 on /frontend/settings | rejects `[endpoint_unreachable] ...`; result NOT reported as unsupported |
| google-status | document:status | adapter = google profile | `supported:false`, no network call |
| pick-happy | document:status, document:pick | dialog returns `Notes.TXT` with content `Hello` | result `{filePath,fileName:'Notes.TXT',extension:'.txt'}`; dialog filter list `['Supported documents','All Files']` |
| pick-cancelled | document:pick | dialog `canceled:true` | result `null`; prior selection unchanged |
| pick-empty-formats | document:pick | /frontend/settings `filesTranslation:false`; dialog returns `a.bin` | dialog filters exactly `[{name:'All Files',extensions:['*']}]`; rejects `unsupported_document_type` provider message |
| pick-extension-mismatch | document:pick, document:translate | file `report.pdf`; formats `.txt,.odt` | `[unsupported_document_type] ... unsupported file type ".pdf" - Supported formats: .txt, .odt`; translate then `[internal_app_error] ... not selected through the document picker`; zero uploads |
| pick-network-path | document:drop | path `\\\\attacker\\share\\notes.txt` | `[unsupported_document_type] ... network paths are not supported - Copy the file to a local folder.` |
| pick-double-slash-path | document:drop | path `//attacker/share/notes.txt` | same network-path rejection (POSIX behavior to pin) |
| pick-relative | document:pick | dialog returns `notes.txt` | `[internal_app_error] AppError: document: file path must be absolute`; zero uploads |
| pick-missing | document:drop | no file; name `secret-name.txt` | `[internal_app_error] ... could not be opened - Pick the file again.`; message must not contain `secret-name`; zero uploads |
| pick-directory | document:drop | path to a directory | `... not a regular file - Pick a document file.` |
| pick-empty-file | document:drop | 0-byte `.txt` | `... file is empty - Pick a non-empty document.` |
| pick-too-large | document:drop | sparse 50 MiB+1 `.txt`; and a second run at exactly 50 MiB | over: `... file is too large - Maximum size is 50 MiB.`; at-limit: pick succeeds |
| pick-symlink-follow | document:drop | link `notes.pdf` -> target `notes` (no ext, content) | rejects `... unsupported file type without extension - Supported formats: ...` |
| pick-provider-changed-mid-inspect | document:pick (fake inspect delay swapping adapter), document:translate | adapter swap injected | pick rejects `document:select: the provider changed while the file was being checked - Select the file again.`; translate rejects not-selected |
| drop-then-translate-auto | document:drop, document:translate(auto,ru) | 200 settings; upload `{translatedFileUrl:'<origin>/download_file/0b9e.notes.txt'}`; download bytes | upload fields: `file` name+bytes, `source=auto`, `target=ru`, no `api_key`; download headers contain no key; result `{outputPath:'<dir>/notes.ru.translated.txt',provider:'libretranslate'}`; bytes saved unmodified |
| drop-then-translate-explicit-key | document:drop, document:translate(explicit en) | same, vault key set | upload form has `api_key` and `source=en`; download URL+headers exclude the key |
| translate-not-selected | document:translate | file never picked | `[internal_app_error] AppError: document:translate: file was not selected through the document picker`; zero uploads |
| translate-bad-payloads | document:translate | payloads: `undefined`, `{filePath:'/tmp/notes.txt',sourceLanguage:{mode:'auto'},targetLanguage:'../../ru'}`, strict-extra key | all `[internal_app_error] AppError: document:translate: invalid request payload`; zero uploads |
| translate-path-too-long | document:drop | path of 4097 chars | `document:drop: invalid request payload` (max 4096) |
| translate-after-switch | document:drop, provider:switch, document:translate | none needed | rejects `document:translate: the provider changed since the file was selected - Select the file again.`; zero uploads |
| translate-google-active | document:pick(google), document:translate | google profile | pick rejects `provider "google" does not support document translation` |
| reveal-no-output | document:reveal | fresh app | `[internal_app_error] AppError: document:reveal: no translated file to show yet`; showItemInFolder not called |
| reveal-ignores-payload | drop, translate, reveal with `{outputPath:'/etc/passwd'}` | happy upload/download | reveal argument is main's last outputPath only |
| reveal-stale-after-failure | drop, translate(ok), translate(fail: 429), reveal | 429 on second upload | reveal still shows FIRST output; lastOutputPath unchanged |
| download-other-origin | drop, translate | upload returns URL on second fake server | `[invalid_provider_response] ... download URL is not on the configured endpoint origin`; attacker server request count 0; docs dir unchanged |
| download-redirect | drop, translate | download answers 302 to attacker | `[endpoint_unreachable] ... redirect (HTTP 302) - ...`; attacker count 0 |
| download-content-length-oversize | drop, translate | download header `Content-Length: 104857601` | `[invalid_provider_response] AppError: libretranslate: downloaded file exceeds 104857600 bytes`; no output file |
| download-stream-oversize | drop, translate | no content-length, body 104857601 bytes streamed | same error text; partial bytes discarded |
| download-empty-body | drop, translate | download 200 no body | current behavior: zero-byte output file written (pin the decision) |
| download-gzip-bomb | drop, translate | body compressed under cap, expands over 100 MiB | must fail `downloaded file exceeds 104857600 bytes` (cap after decode) |
| upload-url-missing | drop, translate | upload 200 `{ok:true}` | `[invalid_provider_response] AppError: libretranslate: /translate_file response missing translatedFileUrl` |
| upload-error-matrix | drop, translate (6 runs) | 400 `Invalid request: file format not supported`; 403 `Files translation are disabled on this server.`; 403 `Invalid API key`; 429 `Too many requests`; 500 `boom`; 500 + 200k-char error | categories `unsupported_document_type`, `unsupported_document_type`, `authentication_failure`, `rate_limited`, `endpoint_unreachable`, `endpoint_unreachable`; rendered text `AppError: libretranslate: http <status> - `; last one < 300 chars total |
| output-name-case | drop, translate (target `ru`) | source `Report.TXT`, formats `.txt` | output path `Report.ru.translated.TXT` (ext case preserved) |
| output-collision | drop, translate x2 | pre-existing/first output present | second run replaces it; dir lists exactly the source + one output, no `.partial` left |
| output-symlink-at-target | drop, translate | symlink at output path -> victim file | victim unchanged; output is a regular file with translated bytes |
| output-unwritable | drop, translate | directory at output path | `[internal_app_error] ... could not save the translated file (EISDIR) - Check that the folder is writable and has free space.`; message has no dir path; no `.partial` entry remains |
| file-mutated-between-picks | drop(A), drop(B), translate(A) | two files | translate rejects not-selected (only latest pick trusted) |

## 12. Brief corrections

Found while reading; the code is the SoT here.

1. `electron/main/pick-file.ts` is the `settings:pick-file` credentials
   picker (`pick-file.ts:72-157`, channel wiring untouched by documents). It
   has NO part in `document:pick`; document pick uses
   `dialog.showOpenDialog` directly (`document-ipc.ts:19`).
2. There is no macOS quarantine WRITTEN by the code. The only attribute the
   code writes is the Windows-only `:Zone.Identifier` ADS with content
   `[ZoneTransfer]\r\nZoneId=3\r\n` (`output-file.ts:10,20-32`). macOS
   quarantine comes from the OS because the app declares
   `LSFileQuarantineEnabled: true` (`electron-builder.yml:37`); xattr name is
   `com.apple.quarantine`, the in-repo value-format assertion is the e2e
   regex `/^0\d{3};/` (`tests/e2e/packaged-documents.e2e.ts:38-44`). Exact
   value construction is Gatekeeper's, an external dependency.
3. "Open-once and no-follow of symlinks": realpath FOLLOWS symlinks; the
   no-follow (`O_NOFOLLOW` + dev/ino + `lstat`-is-not-symlink check) applies
   after resolution (`source-file.ts:121-153`). The file IS opened twice in
   the normal flow: once at pick/drop (`inspect`), once at translate (`load`).
4. "Size limits ... open-once": `inspect` checks stat size but reads no
   bytes; only `load` reads, bounded to `50 MiB + 1`
   (`source-file.ts:171-196`).
5. The state list "idle, picked, translating, done, failed" has no named
   states in code; section 6 maps refs to those names. Also nothing ever
   clears the main-side selection; it is only replaced or rendered invalid by
   adapter-identity checks (`handlers.ts:106-129`).
6. Capability gating for the Documents UI does NOT call
   `shared/capability-gate.ts` (zero callers on this path, grep). The gate is
   `document:status` round-tripping to the provider, per-call uncached.
7. `channels.ts:266-269` types the `document:translate` response as
   `DocumentTranslateResponseShape | null` and preload mirrors it
   (`electron/preload/index.ts:124-127`), but the handler never resolves null
   (`handlers.ts:157-171`). The renderer still guards `if (result)`
   (`useDocumentTranslation.ts:197`).
8. `docs/opentranslate-desktop-spec.md:315` says actions are "enabled only
   when the active provider supports" - true, plus the UI adds the
   per-extension/format/target-language reasons (section 9), which the spec
   does not enumerate.

## 13. Glossary

- channel - one of the five IPC names registered in `document-ipc.ts:24-32`.
- selection / allowlist entry - main's `{ filePath, adapter }` closure state;
  translate trusts only this, by path-string equality + adapter identity.
- inspect - validation-only open at pick/drop time; returns name, extension,
  size; no bytes read (`service.ts:169-177`).
- load - the translate-time open + bounded read of actual bytes
  (`source-file.ts:213-237`).
- formats - provider-reported, normalized, deduped, dot-prefixed lowercase
  extension list; single gate for what may be uploaded.
- resolveTarget - re-derives `{provider, formats}` at every inspect/translate
  (`service.ts:155-167`); the reason capability is re-probed on network.
- status - `{supported, formats, message}` verdict from `lookupStatus`
  (`service.ts:105-129`); the only capability signal the Documents UI reads.
- lastOutputPath - main's memory of the last successful output; sole input to
  reveal (`handlers.ts:89,168,172-181`).
- partial file - `<output>.<uuid>.partial` created with `wx`, renamed into
  place; the failure path deletes it (`output-file.ts:34-58`).
- Mark-of-the-Web (MotW) - "downloaded from internet" marker: Windows
  `:Zone.Identifier` ADS (code-written), macOS `com.apple.quarantine`
  (system-written via plist key).
- dev/ino identity - `(st_dev, st_ino)` pair proving the open handle and the
  path name point at the same object (`source-file.ts:88-99`).
- TOCTOU - time-of-check/time-of-use races; guarded per-open, deliberately NOT
  across pick→translate (section 10).
- rendered error - what the UI sees:
  `[<category>] AppError: <message>` after `safeHandler`
  (`safe-handler.ts:26-40`).
- upload cap / download cap - 50 MiB in, 100 MiB out
  (`shared/documents/limits.ts:4,7`).
- document timeout - `max(settings.requestTimeoutMs, 300000)` ms, applied to
  `/translate_file` and the download only (`http-client.ts:97-100`).
- oracle - the Electron implementation the parity harness replays cases
  against (ADR-003); this file is its documents contract.
