# Parity harness - design facts (ADR-003 layers 2 and 3)

Task RN-03 parity research (`rust/MAP.md`). Reads the Electron code at baseline
`feature/rust-next` (ADR-004) as checked out in `rn/rs-parity` at c37fa58.
Nothing was executed except the allowed lookups below. All facts are from files
read during this run, cited `path:line`, or from the saved rust-anything
v5.1.0 help text, cited `help:<line>`.

## Tooling stops (record first, they limit this doc)

- `WebFetch` and `ToolSearch("fetch web page URL http")` /
  `ToolSearch("web search internet browse")` return no tools: this session has
  no web fetch or web search tool. `https://github.com/erkamyaman/rust-anything`
  `docs/whole-apps.md` and `docs/research/whole-app-port.md`: not read, not
  verified here.
- `npx ctx7@latest library tsx "..."` failed with:
  `✖ Monthly quota reached. You'll receive 20 bonus API requests tomorrow.
  Upgrade to Context7 Pro for uninterrupted access and higher limits:
  https://context7.com/plans`
  So tsx tsconfig-path behavior, docs.rs pages and Node module-hook docs are
  not verified; claims about them are marked "not verified" or designed around.
- The rust-anything help text at the scratchpad path was read and is used
  throughout (cited `help:<line>`).
- Em dashes appear in this file only inside backticked verbatim strings copied
  from code (brief rule 6 requires verbatim quotes; rule 9 forbids them in
  prose). All prose here uses hyphen-minus.

## (a) Oracle: handler graph in plain Node

### Findings

Runtime `electron` imports on the oracle's import path:

| Module | Electron imports | What the graph uses |
|---|---|---|
| `electron/main/ipc-setup.ts:1-3` | `app`, `dialog`, `ipcMain`, `safeStorage` | `app.getVersion()` (ipc-setup.ts:67), `app.getPath('userData')` (ipc-setup.ts:71), `ipcMain.handle` (ipc-setup.ts:67-69, 108-132, 162-198, 236-269), `safeStorage` handed to `createSecretsVault` (ipc-setup.ts:76-79), `dialog.showOpenDialog` for `settings:pick-file` (ipc-setup.ts:191-198) |
| `electron/main/document-ipc.ts:1-3` (runtime-imported at ipc-setup.ts:46) | `dialog`, `ipcMain`, `shell` | `dialog.showOpenDialog` (document-ipc.ts:19), `shell.showItemInFolder` (document-ipc.ts:20), `ipcMain.handle` (document-ipc.ts:24-32) |

So a stub must provide exactly: `ipcMain.handle(channel, fn)`,
`app.getPath('userData')`, `app.getVersion()`,
`safeStorage.isEncryptionAvailable()/encryptString()/decryptString()`
(the contract the vault consumes, `electron/services/secrets/vault.ts:10-14`),
`dialog.showOpenDialog(options) -> { canceled, filePaths }`,
`shell.showItemInFolder(path)`. Nothing else on the graph reads `electron`.

- `clipboard` and `uiohook-napi` are NOT in the oracle graph: clipboard only in
  `electron/main/index.ts:2,85` and the quick-translate controller (type-only
  import in ipc-setup.ts:47; `require('uiohook-napi')` at
  `electron/main/quick-translate-controller.ts:196`,
  `electron/services/shortcuts/key-observer.ts:43`). The oracle passes
  `quickTranslateController: () => null` and a no-op `AppSettingsApplier`
  (deps interface `electron/main/ipc-setup.ts:50-54`).
- Known fact confirmed: `git grep -n "from 'electron'" -- electron/ shared/`
  shows non-type electron imports only in `electron/main/*` and
  `electron/preload/index.ts:3`; nothing under `electron/services` or
  `electron/providers`.
- This oracle already exists in embryo: `tests/support/document-ipc-harness.ts`
  stubs the same six members (`electronModule`, lines 38-64; its safeStorage
  stub prefixes `'enc:'`), collects handlers into a Map
  (`ipcMain.handle`, lines 54-57), boots `registerIpcHandlers` (lines 92-98)
  and invokes channels by name (`invoke`, lines 68-76). It runs under vitest
  with `vi.mock('electron', ...)`
  (`tests/integration/document-translation.test.ts:18`) and drives the real
  handler graph against a real local HTTP server. The parity oracle is this
  harness turned into a stdin/stdout daemon, minus vitest.
- Node runtime needs: `better-sqlite3` (loaded at
  `electron/services/history/store.ts:1`; `history.db` path
  `join(userDataDir, 'history.db')`, ipc-setup.ts:210). The existing bundler
  already treats it as external native: `external: ['electron',
  'better-sqlite3', 'uiohook-napi', 'node-gyp-build']`
  (`scripts/build-electron.mjs`). Provider HTTP goes through the named import
  `fetch as undiciFetch` from `'undici'`
  (`electron/services/http/provider-http.ts:2,116-123`), so `globalThis.fetch`
  patching would NOT intercept provider traffic.
- google-auth-library is only constructed for service-account mode
  (`electron/providers/google/adapter.ts:73-74`,
  `electron/providers/google/auth.ts:49-63`); api-key mode is pure-local
  (`auth.ts:116-133`).

### Can tsx run it with `@shared` / `@electron`?

- Both aliases are declared in `tsconfig.base.json:28-34`
  (`"@shared/*": ["./shared/*"]`, `"@electron/*": ["./electron/*"]`).
- `tsx` is a devDependency (`package.json:74`, `"tsx": "^4.23.15"`) but no
  script or config references it (grep finds it only in `package.json`).
- Whether tsx resolves tsconfig `paths` at runtime: not verified (ctx7 quota,
  no web tool). Do not design on it.
- Recommended instead, all repo-verified: build the oracle with esbuild the way
  `scripts/build-electron.mjs` builds main: `bundle: true`, `platform: 'node'`,
  `target: 'node24'`, `tsconfig`, `alias: { '@shared': ..., '@electron': ... }`
  (lines of the same file), plus two oracle-only changes: point
  `alias.electron` at `tests/parity/oracle/electron-stub.ts` and keep
  `better-sqlite3` external. Output is plain JS run by node; the node version
  constraint is `engines: { "node": ">=24.0.0 <25" }` (`package.json:17`).
  Second supported route: run the oracle as vitest code (aliases resolve via
  `vitest.config.ts:13-19`), as the existing integration tests do; weaker fit
  for a long-lived stdin daemon, fine for bring-up.

### Stubbing safeStorage so oracle and Rust compare (ADR-005)

- The vault keys by providerId, stores `{ cipher, lastUpdated }` as base64 of
  `safeStorage.encryptString(secret)` in `secrets.json`
  (`electron/services/secrets/vault.ts:8,42-47,98,111-118`), and when
  `isEncryptionAvailable()` is false keeps secrets ephemeral in memory
  (vault.ts:74,100-110, result `{ stored: true, ephemeral: true }`).
- Oracle stub: `isEncryptionAvailable() -> true` and a deterministic reversible
  `encryptString`/`decryptString` pair (precedent: document-ipc-harness.ts:59-63).
- ADR-005 says Rust reads the same `settings.json` and `history.db` but NOT
  safeStorage blobs, and a settings/secrets file carrying an old encrypted
  secret must load reporting the key missing. Consequence for the harness:
  compare only the channel results (`{ stored, ephemeral }`,
  `{ present, lastUpdated }`, `secrets:test` shape
  `electron/ipc/channels.ts:136-153`) and a fake-vault-mode `getMainOnly`
  behavior; never compare `secrets.json` bytes. The Rust harness injects a fake
  keychain with the same interface. Cases that pre-seed an Electron-format
  secrets file exercise the "key missing" path on the Rust side only.

### Recommendation (a)

`tests/parity/oracle/`: `build.mjs` (esbuild, cloned options from
`scripts/build-electron.mjs`, `alias: { electron: ... stub ... }`),
`electron-stub.ts` (the six stub members plus a scriptable dialog queue and a
reveal log, same shape as document-ipc-harness.ts:38-64), `entry.ts` (reads one
JSON line per request from stdin, dispatches to the handler Map like
`invoke()` at document-ipc-harness.ts:68-76, writes one JSON line per
response). Pass `isDev: false` to `registerIpcHandlers` so error strings match
packaged behavior; `isDev: true` appends stack traces
(`electron/services/ipc/safe-handler.ts:34-36`).

### Traps (a)

- History boot failure changes registered channels: if `createHistoryStore`
  throws, handlers stay registered but reject with the fixed string built at
  `ipc-setup.ts:227-230`: `` `History store is unavailable. better-sqlite3
  failed to initialise: ${cause}. ` + 'Reinstall (pnpm install) - postinstall
  rebuilds the native module against the current Electron ABI.' `` The oracle
  must run the real `better-sqlite3` (N-API prebuild, no rebuild step), like
  the Rust side runs a real DB; never mock it in the oracle.
- `dialog.showOpenDialog` is called with `.bind(dialog)` (ipc-setup.ts:194);
  the stub must not depend on `this`.
- Two different `safeHandler` instances wrap different channel groups:
  translation/app channels use `deps.isDev` (ipc-setup.ts:61-63), settings and
  history groups hardcode `false` (ipc-setup.ts:147, 204). Pin `isDev` to
  `false` or the compare boundary moves per channel.
- `shell.showItemInFolder` opens Finder real: the stub records, it must never
  call a real shell (same recording pattern as document-ipc-harness.ts:50-53).

## (b) Protocol

### Findings

- `electron/ipc/channels.ts:55-81` registers 25 invoke/handle channels:
  `app:get-version`, `app:get-platform`, `providers:list`, `provider:switch`,
  `settings:get`, `settings:update`, `settings:reset`, `settings:pick-file`,
  `secrets:set`, `secrets:test`, `translation:translate`,
  `translation:cancel`, `translation:detect`, `language:list`,
  `history:add`, `history:list`, `history:search`, `history:delete`,
  `history:clear`, `history:toggle`, `document:pick`, `document:drop`,
  `document:translate`, `document:status`, `document:reveal` (channels.ts:56-80).
  `ChannelContract` (channels.ts:177-278) types every
  request/response. Every response is plain JSON-able data (provider DTO is
  `id, displayName, description, settingsFields, secretFields`,
  `shared/providers/descriptor.ts:100-105`; document shapes are all strings,
  `electron/ipc/document-shapes.ts:6-39`).
- Event channels `window:close-request` / `window:close-response`
  (channels.ts:92-95) are `ipcMain.on`/`webContents.send` traffic
  (`electron/main/index.ts:182`, preload/index.ts:153-160). Not
  invoke/handle: they do NOT fit a request/response harness. They belong to
  window lifecycle, handled in layer 3 (f), not here.
- `quick-translate:open-full`, `quick-translate:close`,
  `quick-translate:text` are invoked/listened by preload
  (`electron/preload/index.ts:142-151`) but absent from `channels` and not
  registered by `ipc-setup.ts`: they also do NOT fit (outside the channel
  registry; layer 3 territory).
- Error surface: `safeHandler` converts any thrown value to a rethrown plain
  `Error` whose message is `` `[${category}] ${message}` `` with
  `message = err.name + ': ' + err.message` and `category` defaulting to
  `'unknown'` (`electron/services/ipc/safe-handler.ts:26-41`). Categories are
  the 10 fixed ids in `shared/types/errors.ts:1-12`: `network_unavailable`,
  `endpoint_unreachable`, `tls_error`, `authentication_failure`,
  `unsupported_language`, `unsupported_document_type`, `quota_exceeded`,
  `rate_limited`, `invalid_provider_response`, `internal_app_error`.
  Preload then adds `` `[${channel}] ` `` (preload/index.ts:69): pick ONE
  compare boundary - recommend the safe-handler string, the preload prefix is
  mechanical.
- `history:delete` returns explicit `null` (ipc-setup.ts:256-261);
  `translation:cancel`, `history:clear`, `history:toggle`, `document:reveal`
  resolve `undefined` (ipc-setup.ts:122-124, 263-269; document-ipc.ts:32).
  JSON has no `undefined`: both sides must map void results to `null`.
- State that must be shared across lines within one case: language catalog
  cache (`electron/services/language-catalog/catalog.ts:26-35`), document
  selection allowlist + `lastOutputPath`
  (`electron/main/document-ipc.ts:14-16`; handlers keep it in closure),
  orchestrator adapter + sequence + controller
  (`electron/services/translation/orchestrator.ts:22-24`).
- Cancel/stale semantics need out-of-order dispatch: `translate` aborts the
  previous in-flight request and both stale and aborted runs resolve `null`
  (orchestrator.ts:33-70). A case must be able to send a second
  `translation:translate` line while the first is unanswered. So the runner
  must NOT wait for a response before reading the next request; responses
  match by `id`.
- Settings file path and name: `join(userDataDir, 'settings.json')`
  (`electron/services/settings/store.ts:20,235`); corrupted files are renamed
  to `` `${targetPath}.corrupted-${stamp}` `` (store.ts:226-227).
  `app.getPath('userData')` is read once at registration (ipc-setup.ts:71).

### Findings - per-channel fit against
`{"id","channel","payload"}` / `{"id","ok","result"|"error"}` + control lines

Control set used below: `set-clock`, `set-ids`, `set-user-data`,
`set-version`, `answer-dialog` (queues `{canceled, filePaths}`),
`vault-mode` (real|fake), `dump-settings`, `dump-history`,
`dump-provider-requests`, `dump-reveals`, `path-base` (strip case dir from any
absolute path in results).

| Group | Fit | Needs |
|---|---|---|
| `providers:list`, `provider:switch`, `settings:*` (get/update/reset), `secrets:set/test`, `translation:*`, `language:list`, `history:*` (6), `document:drop`, `document:translate`, `document:status` | fit | plain JSON lines; `document:translate` also `path-base` (result embeds `outputPath`, `electron/ipc/document-shapes.ts:25-28`) |
| `app:get-version` | fits only with control | stub returns a pinned string; package version is `"version": "0.1.1"` (`package.json:3`); the Rust harness must report the same or it is normalized out (open question 1) |
| `app:get-platform` | fits | both implementations run on the same host (ADR-007); value is `process.platform` (ipc-setup.ts:68) |
| `settings:pick-file` | fits only with control | `answer-dialog` + fixed fixture file; validation profile `'google-service-account'` reads the file (ipc-setup.ts:191-198 -> `electron/main/pick-file.ts:85-157`); error tokens `permission-denied` / `not-a-file` / `unreadable` / `too-large` (pick-file.ts:26-29), limit `MAX_CREDENTIALS_FILE_BYTES = 1_000_000` (pick-file.ts:11) |
| `document:pick` | fits only with control | `answer-dialog` (document-ipc.ts:19); filters derived from provider formats (`electron/services/documents/handlers.ts:69-81,133-146`) |
| `document:reveal` | fits as effect-only | response void; the observable is `shell.showItemInFolder(path)` (document-ipc.ts:20) captured by `dump-reveals`; fixed precondition error string `document:reveal: no translated file to show yet` (`electron/services/documents/handlers.ts:172-181`) |
| `window:close-*`, `quick-translate:*` | do NOT fit | not in the invoke/handle registry; excluded, layer 3 |
| history row shape | fits only with injection | rows carry `id` from `randomUUID()` and `createdAt` from `new Date()` (`electron/services/history/store.ts:107,113`); needs `set-clock` + deterministic ids (section e) |

Summary: all 25 registry channels fit the two line shapes once the ten control
lines above exist. The two event channels and the three unregistered
quick-translate names do not fit and are out of contract-layer scope.

### Traps (b)

- zod error strings inside settings failures are Node/zod-specific text, e.g.
  `` `Invalid settings patch for provider "${descriptor.id}": ` `` +
  `issues[0].message` (`electron/services/settings/store.ts:87-90, 103-106`)
  and `endpoint must use http or https`
  (`shared/schemas/provider-settings.ts:28-30`). The Rust core must reproduce
  every such message byte-for-byte or the protocol case must assert category
  only. Inventory them case by case; do not compare arbitrary zod output.
- Case-ordering IS state: `provider:switch` before `translation:translate`,
  `document:pick` before `document:translate` (`documents/handlers.ts:118-129`
  rejects with `document:translate: file was not selected through the document
  picker`), etc. A recorded transcript encodes the order; replay runs the same
  order. Fine - but a runner that parallelizes lines by id breaks semantics.
  Rule: within a case, dispatch is in-order, responses may lag.
- `dump-settings` must read the file off disk (`JSON.stringify(..., null, 2)`
  writes, store.ts:327) and additionally compare the parsed result; ADR-003
  compares "the settings file as parsed JSON", so dump parsed JSON, not bytes.
- `dump-provider-requests` reads the fake server's log (section c), not
  in-process state, so both implementations are measured by the same witness.

## (c) Fake providers

### Findings

- A working template already exists: `tests/support/libre-emulator.ts` - a real
  `node:http` server listening on `server.listen(0, '127.0.0.1', ...)` with
  origin `` `http://127.0.0.1:${port}` `` (lines 148-170); it records
  `{ method, path, headers, form }` per request (lines 8-13, 80-85); it serves
  `/languages`, `/frontend/settings`, `/translate_file`,
  `/download_file/<name>` and answers everything else
  `404 { error: 'not found' }` (lines 87-145); scenario knobs include
  `uploadStatus`, `uploadError`, `downloadRedirect`, `translatedFileUrl`,
  `translatedBytes` (lines 15-22). The e2e suite uses the SAME emulator against
  the packaged app (`tests/e2e/packaged-documents.e2e.ts:100`), proving one
  server can front Electron, and later, the Rust apps.
- LibreTranslate needs NO code override: its base URL is the user setting
  (`electron/providers/libretranslate/http-client.ts:77`:
  `stripTrailingSlash(input.settings.endpoint)`), and the schema accepts
  `http://` URLs (`shared/schemas/provider-settings.ts:23-34`: `z.string()
  .url()` plus a refine whose message is `endpoint must use http or https`).
  Point it by a normal `settings:update` line. Production default is
  `https://libretranslate.com` (provider-settings.ts:49).
- Google needs an override: `V2_BASE =
  'https://translation.googleapis.com/language/translate/v2'` is a module
  constant (`electron/providers/google/http-client.ts:36`) and the handler
  graph passes only `{ settings, getSecret }` to `createAdapter`
  (`electron/services/translation/handlers.ts:92-101`), although
  `GoogleAdapterDeps` supports an injected `fetchImpl`
  (`electron/providers/google/adapter.ts:29-37`) that nothing in the graph
  supplies. Auth: api-key mode appends `?key=` (google/http-client.ts:58-67)
  with no extra network; service-account mode hits Google's token endpoint via
  google-auth-library (`electron/providers/google/auth.ts:60-63`) - that host
  is a named outside dependency, keep cases in api-key mode.
- `google`'s document capability is hardcoded false:
  `supportsDocumentTranslation()` returns `false` "for every auth mode"
  (`electron/providers/google/adapter.ts:106-115`). Document cases are
  LibreTranslate-only by construction.
- Behavior the fake server must script, from code:
  - status -> category mapping is `shared/errors/http-mapper.ts:23-49`:
    401/403 -> `authentication_failure`; 402 -> `quota_exceeded`;
    429 -> `rate_limited`; 400 -> `invalid_provider_response`; 404 ->
    `endpoint_unreachable`; 5xx -> `endpoint_unreachable`; anything else ->
    `invalid_provider_response`.
  - Google 400 body disambiguation (`electron/providers/google/mapper.ts:152-181`):
    `INVALID_ARGUMENT` + message matching
    `/language|locale|not\s+supported/i` -> `unsupported_language`;
    `PERMISSION_DENIED` or `UNAUTHENTICATED` -> `authentication_failure`;
    `RESOURCE_EXHAUSTED` -> `quota_exceeded`. Detail string comes from
    `error.message` else `http ${status}` (mapper.ts:147) and is truncated to
    `MAX_PROVIDER_DETAIL_CHARS: number = 200` + `…`
    (`shared/errors/http-mapper.ts:5-15`); final messages are
    `` `google: ${detail}` `` (google/mapper.ts:149) and
    `` `libretranslate: http ${status} - ${truncateProviderDetail(detail)}` ``
    (`electron/providers/libretranslate/mapper.ts:158`).
  - redirects: `redirect: 'manual'` (provider-http.ts:160,232) and
    `rejectResponse` throws with `endpoint_unreachable` and the exact string
    `` `${config.providerId}: endpoint answered with a redirect (HTTP ${response.status}) - Redirects are not followed; use the final URL as the endpoint in Settings.` ``
    (provider-http.ts:111-113, 137-146).
  - oversized JSON success body: bounded at `MAX_JSON_BODY_BYTES: number = 1024 * 1024`
    with `invalid_provider_response` and
    `` `${providerId}: response body exceeds ${MAX_JSON_BODY_BYTES} bytes` ``;
    invalid body: `response body is not valid JSON`; interrupted:
    `response interrupted - ` prefix with `endpoint_unreachable`
    (`electron/services/http/response-body.ts:8-9, 33-62`). Error bodies are
    bounded at `MAX_ERROR_BODY_BYTES: number = 64 * 1024`, and a too-large or
    failed error body yields `null` parsed detail (response-body.ts:21-31).
  - gzip: undici's fetch decompresses transparently and `readBoundedBody`
    counts the DECOMPRESSED stream (`electron/services/http/bounded-body.ts:8-47`),
    so the gzip-bomb script must assert the decoded-size caps above, not wire
    size. The Rust core must enforce the same decoded caps; its HTTP stack is
    not chosen yet (see `rust/MAP.md` RN-03 core-crates) - the case pins the
    requirement.
  - document download: same-origin enforced
    (`isSameOrigin`, provider-http.ts:96-109, 219-225, error
    `download URL is not on the configured endpoint origin`), declared length
    and streamed bytes both capped at `MAX_DOCUMENT_DOWNLOAD_BYTES: number =
    100 * MEBIBYTE` with `downloaded file exceeds ${maxBytes} bytes`
    (`shared/documents/limits.ts:7`; provider-http.ts:240-253); upload side
    capped at `MAX_DOCUMENT_UPLOAD_BYTES: number = 50 * MEBIBYTE` with label
    `50 MiB` in `document: file is too large - Maximum size is ${UPLOAD_LIMIT_LABEL}.`
    (`shared/documents/limits.ts:4`;
    `electron/services/documents/source-file.ts:52, 68-73`); empty file
    rejected `document: file is empty - Pick a non-empty document.`
    (source-file.ts:109-114); network paths rejected
    `document: network paths are not supported - Copy the file to a local folder.`
    (source-file.ts:75-81).
  - timeouts use real clocks: `AbortSignal.timeout` composed with the
    external abort (`provider-http.ts:70-90`), and a fetch rejection becomes
    `` `${config.providerId}: network error - ${String(err.message)}` ``
    (provider-http.ts:125-135). The embedded Node error text cannot be forced
    onto the Rust side verbatim (open question 2).

### Recommendation (c) - the smallest override that cannot reach production

- One harness-local fake provider process (grow `libre-emulator.ts`): it also
  serves the Google v2 paths (`/language/translate/v2/languages`, `/detect`,
  POST root) and keeps a per-run ordered request log queryable by the
  `dump-provider-requests` control line. Started fresh per case by the case
  runner, so both implementations hit byte-identical scripts.
- Node side, zero production-code edits: the oracle registers a
  harness-local descriptor. Sequence: `registerIpcHandlers(...)` first (this
  runs the real `bootstrapProviderRegistry()`, ipc-setup.ts:65); then
  `resetProviderRegistryForTest()` (`electron/providers/index.ts:51-54`) and
  re-register two descriptors: the untouched
  `libreTranslateProviderDescriptor` and a clone of
  `googleProviderDescriptor` (fields copied 1:1 so `providers:list` DTO and
  settings defaults are unchanged; `listProviders()` feeds the settings store
  at ipc-setup.ts:72-75, and both use the same defaultSettings object) whose
  `createAdapter` calls `createGoogleAdapter({ ...deps, fetchImpl })` with a
  `fetchImpl` that rewrites only the origin of `V2_BASE` to the fake server and
  delegates to the real undici fetch (socket-level, so the fake server is the
  true witness). `descriptor.createAdapter` wraps zod parsing before the
  factory (`shared/providers/descriptor.ts:137-144`); the clone keeps the same
  `settingsSchema`, so validation stays identical. The registry's duplicate-id
  guard (`electron/providers/registry.ts:18-21`) makes ordering mistakes fail
  loudly.
- Why this cannot reach production: the clone and the rewrite live only under
  `tests/parity/`; no env var, no flag, no branch in any shipped file;
  production main never imports the harness; the whole tree is deleted at
  cutover (ADR-006).
- Rust side, same principle: the core is a library (ADR-009); its Google
  transport takes the base URL as a construction parameter defaulting to the
  same constant. `rust/harness` (ADR-009) passes the fake origin; the macOS
  and GTK binaries construct with the default. No env var reaches a shipped
  binary. If the owner prefers one shared mechanism, the fallback is an env
  var honored only when an explicit harness flag is also set - weaker
  guarantee, same effect (open question 3).

### Traps (c)

- The rewrite must preserve method, headers, body and query exactly
  (api-key cases carry `?key=<token>`); the case token must be a fixed fake,
  precedent `HARNESS_API_KEY` (tests/support/document-ipc-harness.ts:66), and
  `dump-provider-requests` may print its presence as a boolean plus the `key`
  param presence, never the value, to keep transcripts secret-free (AGENTS
  security rule 4; `--redact` exists for reports, help:74).
- The download URL the fake returns must be on the fake origin
  (same-origin rule above); `libre-emulator.ts:122-124` already builds
  `${emulator.origin}/download_file/...` - keep that invariant when the log
  prints paths, they are relative.
- One server instance per case run; the emulator's `close()` also calls
  `server.closeAllConnections()` (`libre-emulator.ts:164-167`) because undici
  keep-alive would otherwise delay exit.
- Never route service-account Google mode through the fake: the OAuth token
  host is untouched by the fake server (named outside dependency).

## (d) rust-anything fit

### Findings (from the saved v5.1.0 help text; GitHub docs unreadable, this run)

- `app record`: "Run the original CLI or server on cases (its own examples,
  `--inputs`, semantic traps), twice each, and store them in
  `<repo>/rust/app-cases/`: trycmd files for a CLI, HTTP cases in `http/` for a
  server" (help:1-2). Cases can also come from `--inputs`: JSONL of
  `{"name", "args": [...], "stdin", "env": {...}, "files": {path: text},
  "remove": [paths]}` (help:11-12). Timeout default 30 s (help:19-20).
  `--normalize`: `timestamps`, `uuids`, `key-order`, or `name=regex`,
  "Repeatable; saved with the cases" (help:13-14). `--fresh`: "snapshotted into
  `files/` ... and copied into a fresh working directory before every case ...
  A CLI's written files are what differs from it afterwards, and the files it
  removed are compared too" (help:31-34). `--effects http`: "runs a local sink
  that answers every request (set as HTTP_PROXY, http_proxy and
  RUST_ANYTHING_HTTP_SINK)" (help:45-46). `--db-reset` / `--db-dump`: shell
  commands run per case; dump output "is recorded with the effects"
  (help:51-54).
- `app replay`: "Run a build against `<repo>/rust/app-cases/`, print
  passed/total, write a report with a diff per failing case; exits non-zero on
  any mismatch" (help:61-62); `--build` names the Rust binary
  (help:70); `--case` is the single-case fix loop (help:73); `--redact`
  redacts outputs (help:74).
- `app front-door` / `app wire` / `app lift`: scaffold a Rust CLI/server/library
  that proxies to the original, then hand commands or routes to gated units,
  then drop fallbacks (help:77-116). The model is "a Rust binary that
  incrementally replaces the original CLI". `record --pin-clock` pins
  `Date.now()`, `new Date()` and `Math.random` for the UNIT-level
  bridge/record/gate flow (help:117-189); the `app record` option set has no
  clock pinning, only the normalizers.

### Findings - fit against our specifics

- Oracle as "the original CLI": yes. One case = one stdin transcript, trycmd
  files with `stdin` (help:2,12). Channel state carries within a transcript;
  a fresh process per case resets in-process state (catalog cache, document
  selection, orchestrator) exactly like ADR-003 wants per-case runs.
- `--effects http` cannot see our provider traffic: it routes apps via proxy
  env vars, but the Node transport builds a plain `new Agent()`
  (google/http-client.ts:38) and undici's named fetch does not consult
  HTTP_PROXY by default; the shared scripted server (section c) is the
  requirement, so record the request log INSIDE the transcript via the control
  line instead.
- `--db-dump` via `sqlite3 history.db .dump` is tempting but the dump is text
  produced by the SQLite embedded in better-sqlite3 (package.json:85) vs the
  one the Rust core embeds; version/format drift would create false diffs. Use
  the `dump-history` control line (rows as JSON) as the compared witness;
  `--db-dump` may run as a human-only extra.
- ADR-003's compare rule "object key order ignored, array order kept" maps
  exactly onto `--normalize key-order` (help:13-14): per-JSON-object within a
  line, arrays keep order. Transcript lines are one JSON object each, so
  line-wise diffing under that normalizer implements the rule.
- `--fresh` fits ADR-005 seed cases: snapshot a `tests/parity/fixtures/userdata`
  (settings.json + history.db written by Node) into a fresh working directory
  per case, and `--inputs` `"files"`/`"remove"` (help:12) let one case delete
  the secrets file, another corrupt settings.json (store.ts:224-232 quarantine
  path).
- front-door/wire/lift do NOT fit layer 2: `rust/app` is a library front door
  per ADR-009, not a CLI proxying to the original; the parity binary is
  `rust/harness`. Those subcommands belong to the layer-1 unit flow
  (`bridge`/`record`/`diff`/`gate`, help:117-245).

### Recommendation (d)

Use rust-anything for layer 2; do not hand-roll the diff:

1. `rust-anything app record . -- <oracle start command>` with `--fresh
   tests/parity/fixtures/userdata` (if seeds are needed), `--normalize
   key-order`, and a raised `--timeout` for document cases; case corpus from
   `--inputs` JSONL while the corpus is young, trycmd files once stable (both
   are stdin transcripts).
2. `rust-anything app replay --build <cargo-built rust/harness>`.
3. Determinism by injection (section e), with `--normalize timestamps,uuids`
   kept as a belt-and-suspenders net recorded "with the cases" (help:14).
4. The oracle must be idempotent "twice each" (help:2): identical stdout per
   case on two consecutive runs; this is a design requirement on the clock/id
   injection, and the first cheap parity signal we get for free.
5. Skip `--effects`, `--db-dump`, `--pin-clock`, `--sandbox` for layer 2.
   Leave `front-door`/`wire`/`lift` to layer 1 units.

### Traps (d)

- trycmd runs each case as a new invocation: any case relying on a leftover
  catalog cache from a previous case breaks; transcripts must be
  self-contained from a fresh process.
- Absolute paths (userData dir, docs dir, `outputPath` in results) differ
  between the record run and the replay run and between
  `/var` -> `/private/var` realpath resolution on macOS
  (`electron/services/documents/source-file.ts:128` realpaths the source).
  Countermeasure: `path-base` control line makes every result path
  case-dir-relative, AND/OR a `name=regex` normalizer (help:13-14) scrubs the
  case-root prefix. Decide one and record it with the cases.
- `app record` also injects "semantic traps" by default (help:2,17-18); for a
  protocol stdin harness those are just extra case files; review or use
  `--no-traps`.
- Replay compares the oracle's stdout including the dumped provider request
  log; log fields must be normalized (lower-cased header keys are what
  `node:http` records, `libre-emulator.ts:11` - Rust's server must log
  likewise, or the dump normalizes case itself).
- rust-anything internals of trycmd storage beyond the help text: not verified
  (docs unreadable this run). Validate against a 3-case pilot before writing
  the full corpus.

## (e) Determinism

### Findings - every nondeterministic read in `electron/` and `shared/`

Grep `Date\.now|new Date|performance\.now|Math\.random|randomUUID|crypto\.`
over both trees (results exhaustive for these patterns):

| # | Location | Read | In oracle graph? |
|---|---|---|---|
| 1 | `electron/services/history/store.ts:2` | `import { randomUUID } from 'node:crypto'` | yes |
| 2 | `electron/services/history/store.ts:90` | `new Date(Date.now() - 30 * 24 * 60 * 60 * 1000).toISOString()` (retention cutoff, runs on every add under `last-30-days`) | yes |
| 3 | `electron/services/history/store.ts:107` | `id: randomUUID()` (history row id) | yes |
| 4 | `electron/services/history/store.ts:113` | `createdAt: new Date().toISOString()` | yes |
| 5 | `electron/services/secrets/vault.ts:98` | `const lastUpdated = new Date().toISOString()` | yes |
| 6 | `electron/services/settings/store.ts:226` | `new Date().toISOString().replace(/[:.]/g, '-')` (quarantine file name, best-effort rename at store.ts:224-232) | yes, only on corrupted-settings load |
| 7 | `electron/services/documents/output-file.ts:1` | `import { randomUUID } from 'node:crypto'` | yes |
| 8 | `electron/services/documents/output-file.ts:39` | `` `${outputPath}.${randomUUID()}.partial` `` (transient; renamed away at output-file.ts:42-46) | yes |
| 9 | `electron/services/shortcuts/chord-detector.ts:31` | `const now = Date.now()` (chord window) | no - global-shortcut path only, never loaded by `ipc-setup.ts` |

- `performance.now`: none. `Math.random`: none. `crypto.randomUUID` (as
  `crypto.*`): none (use sites are the named imports 1 and 7).
- `process.platform` is read at `electron/main/ipc-setup.ts:68` (the
  `app:get-platform` handler) and as a default arg at
  `electron/services/documents/output-file.ts:37` (win32 Mark-of-the-Web skip;
  targets per ADR-002 are darwin/linux so it never fires). Same host runs both
  implementations (ADR-007), so it is equal by construction, not by injection.
- No nondeterministic reads at all in `shared/`.

### Recommendation (e)

- One clock source, injected. Control line `set-clock <epochMs>` at case start;
  the oracle installs a replacement `Date` (class with fixed `now`) before any
  handler module loads - trivial inside the esbuild oracle bundle since the
  entry file runs first. `toISOString()` stays the formatter. The Rust core
  gets a `Clock` dependency in the same place the base URL override lives
  (core API, harness-provided).
- One id source, injected. Control line `set-ids <seed>` starts a counter UUID
  scheme (fixed prefix + 12-hex counter, valid v4 shape). Oracle: esbuild plugin
  that resolves the `node:crypto` specifier in the oracle bundle to a stub
  re-exporting the real module except `randomUUID` (bundle-internal; shipped
  code untouched). Rust: injectable id generator in core. Ids then appear
  identically in `history:add` results and `dump-history`, and `history:delete`
  cases can reference ids from earlier responses.
- Why injection beats normalization: the retention cutoff (#2) DELETES rows by
  comparing stored timestamps, and quarantine naming (#6) renames a file, so a
  normalizer fixes only the transcript, not the behavior. Both sides must
  actually run at the same clock.
- Site #8 stays hidden (transient file, renamed before any dump); #9 and
  `process.platform` need nothing in layer 2; #9 matters in layer 3 (chord
  timing scenarios), where it is an OS-input property, not a comparison input.
- Keep `--normalize timestamps,uuids` (help:13-14) recorded with the cases; if
  an injected value leaks, the diff says so instead of hiding it... no: the
  normalizer HIDES it. Use it only for the two known-unknowable strings (open
  question 2), not as a substitute for injection.

### Traps (e)

- Timeout/abort timing stays wall-clock (`AbortSignal.timeout`,
  provider-http.ts:70-90; injected Date does not touch it). Cases must avoid
  delay scripts near `requestTimeoutMs` (default `15_000` for both providers,
  `shared/schemas/provider-settings.ts:44,52`; document floor
  `DOCUMENT_REQUEST_TIMEOUT_MS: number = 5 * 60 * 1000`,
  `shared/documents/limits.ts:10`), or set a case-local small timeout and
  assert category only.
- `new Date().toISOString()` is UTC; no TZ dependence. File mtimes, sqlite
  internals and socket ordering are NOT in compared outputs by construction -
  keep `dump-history` row order = query order (`ORDER BY created_at DESC`,
  store.ts:73-75; ties broken by insertion are not - keep case timestamps
  distinct).
- An injected `Date` must survive `structuredClone`-free paths - the oracle has
  none (safeHandler strips `cause`, safe-handler.ts:38-39), fine.

## (f) Layer 3: one scenario list, three runners

### Findings

- Playwright style to translate from: `tests/e2e/app-launch.e2e.ts` launches
  via `_electron.launch` with `ELECTRON_SMOKE_TEST: '1'`, `NODE_ENV: 'test'`
  (lines 15-25), asserts window count and renderer security invariants through
  `window.evaluate` (31-56), then round-trips preload channels
  (`host.api.getVersion()` etc., 59-80). `tests/e2e/packaged-documents.e2e.ts`
  shows the UI-facing idiom: `getByRole('link', { name: 'Documents' })` (95),
  `getByRole('button', { name: 'Swap languages' })` (110), heading `'Configure
  a provider to start translating'` (115-117), button `'Choose file'` (118);
  it stubs `dialog.showOpenDialog` and `shell.showItemInFolder` inside the
  running main via `app.evaluate` (51-68); configures providers through the
  preload API (70-92); points at the same `libre-emulator` fake (100); and
  self-skips on a missing packaged path with the message `'Set
  OPENTRANSLATE_PACKAGED_APP to a packaged executable to run this smoke test'`
  (36). Project split: `electron-dev` vs `electron-packaged`
  (`playwright.config.ts` projects).
- Linux UI tests are AT-SPI-based per plan (`rust/MAP.md` RN-03/RN-04 rows:
  "AT-SPI tests", "Xvfb + AT-SPI"); macOS via XCUITest (`rust/MAP.md` RN-03
  macos row; ADR-003 point 3).
- ADR-003 point 3: "the spec's E2E scenarios as one list, run on Electron
  (Playwright), macOS (XCUITest), Linux (AT-SPI), against the same fake
  provider; results in one parity matrix."

### Recommendation (f)

- Format: `tests/parity/scenarios/<id>.json`, one list, neutral verbs only:
  `launch(app)`, `fake-provider(script-id)`, `configure-provider(settings
  payload)`, `switch-provider(id)`, `type(into, text)`, `press(name)`,
  `pick-file(fixture)`, `reveal-expect(path-suffix)`, `wait(text|count)`,
  `expect-text(screen, string)`, `expect-button(name, state)`,
  `expect-history-rows(n)`, `expect-file-exists(name)`. Payload-bearing steps
  embed the same JSON as layer-2 lines, so a scenario and a contract case
  share fixtures.
- Adapters: three thin runners (playwright config addition; an XCUITest
  driver reading the JSON; an AT-SPI driver in Rust under `rust/linux` test
  support). Each maps `(role, name)` steps to its own locator language and
  implements verbs; the scenario file never mentions DOM, XCUIElement or
  AtspiAccessible.
- Selector/name binding lives in one per-app table (`selectors/electron.json`
  etc.): Nuxt UI role/name pairs are the source copy; the Swift and GTK
  screens must reuse the same visible strings, which is also the
  "Product Boundary: preserve visible copy" rule of AGENTS.md.
- The fake provider from (c) is a shared binary all three runners start
  locally; scenario files reference its script by id.
- Expected outputs: one matrix row per (scenario, app, pass/fail), written by
  the runners to `tests/parity/results/<run>/`.

### Traps (f)

- Role/name equivalence across UI kits is the whole risk: Nuxt UI emits ARIA
  roles; SwiftUI maps accessibility labels; gtk4-rs emits ATK/AT-SPI names.
  Keep scenario assertions on visible strings + coarse roles (button/link/
  heading/text field), never on structure.
- Quick-translate scenarios depend on OS globals (uiohook today, per-platform
  equivalent later, clipboard read at explicit invocation, AGENTS security
  rule 5; accessibility permission flow,
  `electron/main/accessibility.ts`) - named OS dependencies; mark those
  scenarios `env-dependent` and never blame parity for a permission dialog.
- The window-close event channels (`window:close-*`) and quit flow exist only
  in UI space (main/index.ts:181-200); they are layer-3 scenarios, another
  reason they were excluded in (b).
- Playwright cannot drive Swift/GTK and vice versa; XCUITest cannot drive
  Electron. No runner is "the" oracle: each app is judged against the same
  scenario + fake-provider script, and Electron's recorded result is the
  reference row (ADR-006: Electron stays oracle until green).
- ADR-007 splits hosts (mac on owner's Mac, GTK + Node on homelab): the matrix
  merges artifacts across hosts; fake provider must run per-host
  loopback-only, never a shared network service.

## Proposed layout

```
tests/parity/
  oracle/
    entry.ts            stdin loop: read case line, dispatch handler Map, write result line
    electron-stub.ts    app/ipcMain/safeStorage/dialog/shell stubs + dialog queue + reveal log
    clock.ts            settable Date replacement installed before handler import
    ids-plugin.mjs      esbuild plugin: node:crypto -> real, randomUUID -> seeded counter
    build.mjs           esbuild bundle (options cloned from scripts/build-electron.mjs)
    registry-swap.ts    harness-local google descriptor (fetchImpl origin rewrite)
  fake-provider/
    server.mts          grew from tests/support/libre-emulator.ts: google v2 + libre routes
    scripts.ts          per-case scripts: status, headers, body, delay, oversized, gzip, redirect
  protocol/
    types.ts            request/response/control line types (mirrors ChannelContract)
    dumps.ts            dump-settings / dump-history / dump-provider-requests / dump-reveals
  scenarios/
    <id>.json           layer-3 scenario list (neutral verbs)
    selectors/electron.json   (+ macos.json, linux.json in the native repos' test dirs)
  fixtures/
    documents/          tiny .txt/.pdf sources, oversized + gzip-bomb inputs
    userdata/           --fresh snapshot: settings.json, history.db, corrupted + ADR-005 seed cases
rust/app-cases/         rust-anything recorded transcripts (trycmd) + saved normalizers
rust/harness/           main.rs: same stdin protocol over the Rust core
```

(`rust/app`/`rust/ffi` names fixed by ADR-009; case corpus location fixed by
ADR-003 point 2.)

## Brief corrections (code beat the brief)

1. Brief: "tests fake HTTP with msw". Code: zero msw references under
   `tests/` (`git grep -n "msw" -- tests/` = no output). HTTP is faked by an
   injected `fetchImpl` (e.g.
   `tests/unit/electron/google-adapter.test.ts:104`,
   `tests/unit/electron/libretranslate-documents.test.ts:54-73`) plus the real
   `node:http` emulator `tests/support/libre-emulator.ts`. msw appears only as
   an intent line (`docs/architecture.md:933`) and an unused devDependency
   (`package.json:70`).
2. Confirmed as brief said: `ipc-setup.ts` is 270 lines, `channels.ts` is 299
   lines (`wc -l`); services/providers have no electron imports; `V2_BASE` is
   at `electron/providers/google/http-client.ts:36`.
3. `rust/MAP.md` RN-04 homelab image says "node 22"; `package.json:17` requires
   `">=24.0.0 <25"` and `scripts/build-electron.mjs` targets `node24`. The
   oracle cannot run on node 22. Needs owner/coordination fix (open question 6).
4. Brief mentions `clipboard` among stub needs: not needed - clipboard never
   enters the IPC-handler import graph (see a).

## Open questions for the owner

1. `app:get-version`: pin the stub to whatever the Rust harness reports, or
   exclude the channel from strict compare? (Electron value source:
   `package.json:3` `0.1.1`; first Rust build version will differ.)
2. Error-message fidelity vs wall-clock noise: where Node embeds its own error
   text (fetch rejection wrap `network error - ${message}`,
   provider-http.ts:131; abort/timeouts), does the Rust core have to
   reproduce that text verbatim, or do those cases assert category only
   (protocol carries a `category-only` flag)?
3. Google override mechanism: harness-local registry swap (recommended, zero
   shipped-code change) vs a guarded env var read in both implementations
   (simpler symmetry, one shipped branch). Rust constructor-parameter default
   is assumed; confirm the core may take the base URL as a dependency.
4. Layer 3 string equality: enforce identical visible strings across
   Vue/Swift/GTK, or allow a per-app copy-mapping table in scenario adapters?
5. Service-account Google mode: confirm it is OUT of parity scope (its token
   host `accounts.google.com` via google-auth-library, auth.ts:60-63, is an
   outside dependency the fake does not cover).
6. Homelab node version contradiction (correction 3): update RN-04 to node 24?
7. Case-dir path normalization: `path-base` control line vs
   `--normalize name=regex` scrubbing. One mechanism must be chosen before the
   corpus is recorded, because normalizers are "saved with the cases"
   (help:14).
