# IPC + storage contract: settings, secrets, history

Baseline: `feature/rust-next` port tree at `c37fa58`. Every claim below cites code opened at
this commit, as `path:line`. Quoted strings are byte-exact, including odd characters.
External dependencies (Electron internals, SQLite, OS keychain, Node JSON) are named as such
and not dug into.

Scope channels: `app:get-version`, `app:get-platform`, `settings:get`, `settings:update`,
`settings:reset`, `settings:pick-file`, `secrets:set`, `secrets:test`, `history:add`,
`history:list`, `history:search`, `history:delete`, `history:clear`, `history:toggle`.

## 1. On-disk formats

### 1.1 Directory

- Root for all three stores: Electron `app.getPath('userData')`, read once at
  `electron/main/ipc-setup.ts:71` and passed to all three services
  (`ipc-setup.ts:72-79`, `ipc-setup.ts:134` → `:210`).
- The repo never calls `app.setPath`, `app.setName` or similar (verified by `git grep` over
  `electron/main/` and `shared/`), so the directory name is pure Electron default behavior.
- Dependency (Electron internal, not verified here): `app.getPath('userData')` derives from
  the app name. `package.json:2` sets `"name": "opentranslate-desktop"` and package.json has
  no `productName` key (verified). `electron-builder.yml:2` sets `productName: OpenTranslate
  Desktop` for packaged builds. So dev and packaged runs may use different directories; a
  contract harness controls the directory itself (ADR-003 stubs `electron`).
- `history.db` is opened before any settings write, so the directory must already exist when
  `registerHistoryChannels` runs (`ipc-setup.ts:210`). Whether Electron pre-creates it is an
  Electron behavior; the settings store and vault only `mkdir` inside `save()`/`persistFile()`
  (`electron/services/settings/store.ts:324-326`, `electron/services/secrets/vault.ts:91-93`),
  never on construction or `load()`.

### 1.2 settings.json

- File name: `settings.json`, constant `SETTINGS_FILE` at `store.ts:20`. Full path
  `join(userDataDir, 'settings.json')` (`store.ts:235`). Temp path for writes:
  `${targetPath}.tmp` (`store.ts:219`), i.e. `settings.json.tmp`.
- Written by `createSettingsStore(...).save` / `.reset` only (`store.ts:312-344`). `load()`
  never writes. A fresh install has no settings.json until the first `settings:update` or
  `settings:reset`.
- Version field: `schemaVersion`, current value `CURRENT_SETTINGS_SCHEMA_VERSION = 1`
  (`shared/schemas/settings-file.ts:8`), re-exported as `CURRENT_SCHEMA_VERSION`
  (`store.ts:21`). Every write pins `schemaVersion` to 1 (`store.ts:131`, `store.ts:237`).
  There is no migration table or down-migration; migrations are ad-hoc shape backfills on
  load (section 1.2.3).
- Exact default content, as `JSON.stringify(defaults, null, 2)` (`store.ts:236-240`,
  `store.ts:340`). Key order below is the insertion order that `JSON.stringify` reproduces;
  defaults come from `shared/schemas/settings.ts:84-109`, `shared/schemas/provider-settings.ts:36-53`
  and provider order from `electron/providers/index.ts:32-35` (`google` first).

```json
{
  "schemaVersion": 1,
  "app": {
    "launchAtStartup": false,
    "theme": "system",
    "defaultTargetLanguage": null,
    "debounceMs": 350,
    "historyEnabled": true,
    "historyRetentionMode": "forever",
    "showTray": true,
    "closeBehavior": "ask",
    "shortcuts": {
      "quickTranslate": "CommandOrControl+C+C",
      "openMain": "CommandOrControl+Shift+T",
      "quickTranslateEnabled": true
    },
    "advanced": {
      "requestTimeoutMs": 15000
    },
    "activeProvider": {
      "providerId": null,
      "sourceSelection": {
        "mode": "auto"
      },
      "targetLanguage": null
    },
    "targetHistory": []
  },
  "providers": {
    "google": {
      "enabled": false,
      "authMode": "service-account",
      "projectId": "",
      "credentialsJsonPath": "",
      "apiKey": null,
      "edition": "basic",
      "location": null,
      "requestTimeoutMs": 15000
    },
    "libretranslate": {
      "enabled": false,
      "endpoint": "https://libretranslate.com",
      "apiKey": null,
      "requestTimeoutMs": 15000,
      "allowSelfSignedTls": false
    }
  }
}
```

- Byte format: UTF-8, 2-space indent (`null, 2` in both call sites `store.ts:327`,
  `store.ts:340`), no trailing newline (`JSON.stringify` adds none), `\n`-free top level is
  not meaningful, numbers are `JSON.stringify` output (`15000`, never `15_000`; `JSON.stringify`
  has no float control, see section 5).
- `apiKey` fields are `string | null` inside provider settings and default `null`
  (`shared/schemas/provider-settings.ts:17`, `:31`). The Google service-account JSON itself is
  never stored here; `credentialsJsonPath` is a plain `z.string()` path string, unvalidated
  shape, default `""` (`provider-settings.ts:16`, `:40`).

#### 1.2.1 Value schemas (what may legally be in the file)

Top-level `settingsFileSchema` (`shared/schemas/settings-file.ts:18-22`):

| key | rule |
|---|---|
| `schemaVersion` | `z.number().int().positive()` |
| `app` | `appSettingsSchema` (below), required |
| `providers` | `z.record(z.string(), z.unknown())`, required |

`appSettingsSchema` (`shared/schemas/settings.ts:69-82`), all keys required, no `.default()`:

| key | rule |
|---|---|
| `launchAtStartup` | `z.boolean()` |
| `theme` | enum `'system' \| 'light' \| 'dark'` (`:13`) |
| `defaultTargetLanguage` | `z.string().min(1).nullable()` |
| `debounceMs` | `z.number().int().min(0).max(5_000)` |
| `historyEnabled` | `z.boolean()` |
| `historyRetentionMode` | enum `'forever' \| 'last-30-days' \| 'last-100-entries'` (`:14`) |
| `showTray` | `z.boolean()` |
| `closeBehavior` | enum `'ask' \| 'hide' \| 'quit'` (`:15`) |
| `shortcuts` | `{ quickTranslate: validated accelerator, openMain: z.string().min(1), quickTranslateEnabled: z.boolean() }` (`:25-29`) |
| `advanced` | `{ requestTimeoutMs: z.number().int().positive() }` (`:31-33`) |
| `activeProvider` | `{ providerId: z.string().min(1).nullable(), sourceSelection: discriminated union on `mode`: `{mode:'auto'}` or `{mode:'explicit', code: z.string().min(1)}`, targetLanguage: z.string().min(1).nullable() }` (`:35-49`) |
| `targetHistory` | `z.array(z.string().min(1))` then transform: dedupe preserving first occurrence, stop after 5 kept (`TARGET_HISTORY_MAX = 5`, `shared/types/settings.ts:25`; transform `shared/schemas/settings.ts:51-67`) |

`shortcuts.quickTranslate` validation: non-empty string AND
`validateQuickTranslateShortcut(value, 'linux')` returns no issues
(`shared/schemas/settings.ts:17-23`). Note the platform is hardcoded `'linux'` in the schema,
never the host. Shortcut grammar lives in `shared/shortcuts/quick-translate.ts:109-174`
(`+`-separated tokens, trimmed, ≥1 modifier, 1 or 2 identical key tokens). Default accelerator:
`CommandOrControl+C+C` (`:51`).

Per-provider slices are validated by their own descriptor schema at load and at save
(`store.ts:286-296`, `:66-107`):

- `googleProviderSettingsSchema` (`shared/schemas/provider-settings.ts:12-21`): `enabled`
  boolean, `authMode` enum `'service-account' | 'api-key'`, `projectId` `z.string()` (empty ok),
  `credentialsJsonPath` `z.string()` (empty ok), `apiKey` `z.string().min(1).nullable()`,
  `edition` enum `'basic' | 'advanced'`, `location` `z.string().nullable()`,
  `requestTimeoutMs` int positive.
- `libreTranslateProviderSettingsSchema` (`:23-34`): `enabled` boolean, `endpoint`
  `z.string().url()` plus refine `startsWith('http://') || startsWith('https://')` with message
  `'endpoint must use http or https'`, `apiKey` `z.string().min(1).nullable()`,
  `requestTimeoutMs` int positive, `allowSelfSignedTls` boolean.

Zod version pinned: `package.json:82` `"zod": "^4.6.7"`. Zod v4 objects strip unknown keys by
default on parse.

#### 1.2.2 How writes happen

- `atomicWrite` (`store.ts:218-222`): `writeFile(target + '.tmp', data, 'utf8')` then
  `rename(tmp, target)`. No `fsync`. No durability guarantee beyond rename.
- Serialized writes (commit `3b6db8e` "fix(settings): serialize settings writes to kill .tmp
  rename race", seen in `git show --stat`): every `save()` and `reset()` runs through
  `enqueueWrite` (`store.ts:244-249`). Implementation: `next = writeChain.then(task, task)`;
  `writeChain = next.catch(() => undefined)`. Consequences, pinned by
  `tests/unit/electron/settings-store.test.ts:365-471`:
  - tasks run strictly one at a time, in enqueue order;
  - a failing task rejects its own caller but the chain keeps draining (test `:425-442`);
  - the last enqueued write is what lands on disk (test `:383-400`);
  - no `.tmp` file remains after a burst (test `:402-423`);
  - `reset()` and `save()` serialize against each other (test `:444-471`).
- `load()` is NOT in the write chain (`store.ts:251`). Reads may run concurrently with writes;
  rename atomicity means a read sees either the old or new full file.
- In-memory `current` (`store.ts:241`) is the merge basis for `save()`. `load()` refreshes it;
  `save()` sets it to the written value (`store.ts:328`); `reset()` sets it to defaults
  (`store.ts:336`). `save()` never re-reads the file, so the store is not multi-process safe.

#### 1.2.3 Read path: missing / corrupt / unknown-version files

`load()` order (`store.ts:251-310`):

1. `readFile`. `ENOENT` → treated as absent: `current = defaults`, returned, file NOT created,
   no quarantine (`store.ts:253-265`). Any other read error propagates to the outer
   `catch` → `current = defaults`, returned, no quarantine (`store.ts:305-309`; pinned by
   `settings-store.test.ts:231-239`).
2. `JSON.parse` failure → `quarantine()` then defaults (`store.ts:268-275`; pinned by test
   `:170-184`). `quarantine` renames the file to
   `settings.json.corrupted-<stamp>` where stamp is
   `new Date().toISOString().replace(/[:.]/g, '-')` (e.g.
   `settings.json.corrupted-2026-11-30T12-34-56-789Z`); best-effort, rename failures ignored
   (`store.ts:224-232`). Pinned prefix match in test `:181`.
3. `migrate()` (`store.ts:187-216`), shape backfills before validation:
   - non-object top level (string/number/null): returned untouched, then fails validation →
     quarantine. An array passes `typeof === 'object'`, spreads to `{}` + injected
     `schemaVersion`, fails (no `app`) → quarantine.
   - missing top-level `schemaVersion` → set to `1` (`store.ts:200-202`).
   - `app.activeProvider` as a plain string → rewritten to
     `{ providerId: raw, sourceSelection: { mode: 'auto' }, targetLanguage: null }`
     (`store.ts:140-157`; pinned by test `:291-315`).
   - `app.showTray` or `app.closeBehavior` missing → backfilled from defaults
     (`store.ts:159-173`).
   - `app.targetHistory` missing → backfilled to `[]` (`store.ts:175-185`; pinned by test
     `:317-342`, which also pins: no quarantine for this case).
   - nothing else is backfilled. A partial `app` object missing any other required key fails
     validation → quarantine.
4. `settingsFileSchema.safeParse(migrated)`; failure → quarantine + defaults
   (`store.ts:277-284`; app-level example pinned by test `:186-206`).
   - This means `providers` must be present as an object (required key), even `{}`.
   - Unknown top-level keys are stripped by zod but are NOT removed from disk (load never
     writes); they persist until the next `save()`/`reset()` rewrites the file from the
     in-memory (stripped) value. Exception: unknown `app.*` keys written by a `save()` (see
     1.2.4) are on disk but stripped in memory at next load.
5. Unknown version: `schemaVersion: 2` is `int().positive()`, so it passes. `migrate` leaves
   it. The in-memory `current` is then forced to `schemaVersion: 1`
   (`store.ts:298-302`), while the file still says `2` until the next write, which rewrites
   it as `1`. No forward migration, no refusal.
6. Per-provider slices after shell parse (`store.ts:286-296`): unknown provider ids in the
   file are dropped from `current`; a known slice that fails its schema is silently replaced
   by that provider's defaults (no quarantine, no error). Missing slice → defaults
   (`slice ?? descriptor.defaultSettings`).

#### 1.2.4 Save path details

`save(patch)` (`store.ts:312-332`) inside the queue:

1. `mergeSettings` (`store.ts:125-138`):
   - `schemaVersion`: always `1`.
   - `app`: shallow spread `{ ...current.app, ...patch.app }`. Shallow means nested objects
     (`shortcuts`, `advanced`, `activeProvider`) must be supplied whole; a patch of
     `{ shortcuts: { quickTranslate: '...' } }` fails validation for the missing
     `shortcuts.openMain` / `shortcuts.quickTranslateEnabled`.
   - `providers`: rebuilt from the registry only (`store.ts:109-123`); ids absent from the
     registry are dropped silently, ids present in the registry but absent from both maps
     fall back to defaults.
   - provider slice merge (`validateProviderSlice` `store.ts:66-107`): patch slice
     `undefined` (key absent) → parse `current ?? default`, on failure fall back to defaults
     (no error). Patch key present → if basis and patch are both plain objects, shallow-merge
     and parse; else parse patch alone; on failure throw (section 3.4). Note: basis after any
     successful load/save is always a plain object, so the non-object branches are only
     reachable with descriptor defaults that are not plain objects (dead path for the two
     shipped providers).
2. Validate merged app with `settingsFileSchema.shape.app.safeParse(merged.app)`
   (`store.ts:315`). Only `.success` is checked; the stripped/transformed `data` is thrown
   away. Consequences:
   - unknown `app.*` keys from the patch survive into `merged` and into the response and into
     the file on disk (they are stripped only at the next `load()`);
   - `targetHistory` dedupe/cap is NOT applied to what `save()` returns or writes; the raw
     patched array goes to disk and to the renderer, and is deduped at next `load()`.
3. Validation error message (verbatim template, `store.ts:318-321`):
   `Invalid settings update at app.${pathLabel}: ${issue?.message}` where `pathLabel` is
   `issue.path.join('.')` of the FIRST zod issue, or the literal `'unknown'` if there is no
   issue object. Example shape: `Invalid settings update at app.debounceMs: <zod v4 message>`.
   For a missing nested key the label is dotted, e.g. `app.shortcuts.openMain`.
   Pinned loosely by `settings-store.test.ts:109-127` (matches `/debounceMs/i`).
4. Only after validation: `mkdir(userDataDir, { recursive: true })` then atomic write
   (`store.ts:324-327`). A failed validation writes nothing (test `:109-127` pins: no file
   created).
5. `current = merged`, returns `merged` (`store.ts:328-330`).
6. `reset()` (`store.ts:334-344`): sets `current = defaults`, mkdirs, writes defaults, returns
   defaults. It does NOT delete the file, does NOT touch `providers` beyond defaults built from
   the registry (`store.ts:236-240`), and does NOT touch `secrets.json` (verified: no vault
   import in store.ts; `settings-reset-handler.test.ts:94-101` pins reset returns
   default app + both provider defaults).

### 1.3 secrets.json

- File name `secrets.json` (`electron/services/secrets/vault.ts:8`), path
  `join(userDataDir, 'secrets.json')` (`vault.ts:72`). Temp/rename identical to settings
  (`vault.ts:65-69`). Also written with `JSON.stringify(file, null, 2)` (`vault.ts:94`).
- Contents: a JSON object keyed by provider id, each value
  `{ "cipher": string, "lastUpdated": string }` (`vault.ts:42-45`, `:47`):
  - `cipher`: base64 (`toString('base64')`) of `safeStorage.encryptString(secret)` bytes
    (`vault.ts:111`). The encryption is Electron `safeStorage` (macOS Keychain / Linux
    libsecret or kwallet; Windows DPAPI): an OS-boundary dependency. The plaintext never
    appears in the file (`tests/unit/electron/secrets-vault.test.ts:81-83` pins disk
    containment).
  - `lastUpdated`: `new Date().toISOString()` captured at `set` time
    (`vault.ts:98`), format `YYYY-MM-DDTHH:mm:ss.sssZ`.
  - Key order in file: insertion order of first write; re-setting an existing provider keeps
    its position.
- When encryption is unavailable (`safeStorage.isEncryptionAvailable() === false`): the vault
  checks availability ONCE at construction (`vault.ts:74`) and stays in ephemeral mode for the
  lifetime of the instance. `set` stores the plaintext in an in-memory `Map`
  (`vault.ts:99-110`), returns `{ stored: true, ephemeral: true }`, and writes nothing to disk
  (pinned: `secrets-vault.test.ts:121-137`, file read rejects). `test` reads the same map
  (`vault.ts:126-140`). Restart loses the secret.
- Read behavior: `loadFile()` returns `{}` on `ENOENT` only (`vault.ts:76-88`). A corrupt
  (unparseable) `secrets.json` throws the raw `SyntaxError` out of every vault operation that
  reads (set/test/getMainOnly/delete) - unlike settings there is NO quarantine and NO fallback.
  Pinned nowhere; derived from code.
- `delete(providerId)` (`vault.ts:157-166`): remove from map or from file + persist. Exported
  on the `SecretsVault` interface but not wired to any IPC channel and, per `git grep`, has no
  caller in `electron/` (`secrets-boundary.test.ts` exercises it through direct vault use).
- `getMainOnly(providerId)` (`vault.ts:168-183`): main-process-only plaintext read
  (`decryptString`), used by translation flows to hand secrets to adapters. It is not reachable
  over IPC: no `secrets:get` channel exists (`electron/ipc/channels.ts:50-53` doc block,
  registry `:55-81`), preload exposes none (`electron/preload/index.ts:91-96`; pinned by
  `tests/unit/electron/preload-surface.test.ts:19-32` and
  `tests/integration/secrets-boundary.test.ts:115-132`).
- Contract-test note (ADR-005, `rust/DECISIONS.md`): the Rust core will not decrypt Electron
  safeStorage blobs. A settings/secrets file carrying an Electron `cipher` must load as
  "no key available" in Rust; the Electron contract above only defines the file SHAPE.

### 1.4 history.db

- Path: `join(userDataDir, 'history.db')` (`electron/main/ipc-setup.ts:210`). Opened once per
  app run at IPC registration; one `better-sqlite3` connection, default flags
  (`electron/services/history/store.ts:64-65`; version `package.json:85` `"^13.0.3"`).
- PRAGMA, verbatim (`store.ts:66`): `journal_mode = WAL` via `db.pragma(...)`. WAL persists in
  the DB header; sidecar files `history.db-wal` and `history.db-shm` appear while open. No
  other PRAGMA is set.
- Schema, created via `db.exec(SCHEMA_SQL)` on every open, verbatim from `store.ts:39-50`
  (string starts with a newline; SQL text is what matters):

```sql

CREATE TABLE IF NOT EXISTS history (
  id              TEXT PRIMARY KEY,
  source_text     TEXT NOT NULL,
  translated_text TEXT NOT NULL,
  source_lang     TEXT NOT NULL,
  target_lang     TEXT NOT NULL,
  provider        TEXT NOT NULL,
  created_at      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_history_created ON history (created_at DESC);

```

- No `user_version`, no migrations, no FTS.
- SQL statements, prepared at open, verbatim from `store.ts:69-86` (leading newline + indent
  is part of the JS string, harmless to SQLite):

| name | SQL | parameters (named `@x`) |
|---|---|---|
| insert (`:69-72`) | `INSERT INTO history (id, source_text, translated_text, source_lang, target_lang, provider, created_at) VALUES (@id, @sourceText, @translatedText, @sourceLang, @targetLang, @provider, @createdAt)` | all from the new entry (`:116-124`) |
| list (`:73-75`) | `SELECT * FROM history ORDER BY created_at DESC LIMIT @limit OFFSET @offset` | `limit` = `input.limit ?? 50`, `offset` = `input.offset ?? 0` (`:132-135`) |
| search (`:76-78`) | `SELECT * FROM history WHERE source_text LIKE @pattern OR translated_text LIKE @pattern ORDER BY created_at DESC LIMIT @limit` | `pattern` = `` `%${input.query}%` `` (`:141`), `limit` = `input.limit ?? 50` (`:144`) |
| delete (`:79`) | `DELETE FROM history WHERE id = @id` | `{ id }` |
| clear (`:80`) | `DELETE FROM history` | none |
| pruneOld (`:81-83`) | `DELETE FROM history WHERE created_at < @cutoff` | `cutoff` = ISO of `Date.now() - 30 * 24 * 60 * 60 * 1000` (`:90`) |
| pruneExcess (`:84-86`) | `DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY created_at DESC LIMIT @keep)` | `{ keep: 100 }` (`:93`) |

- Row → object mapping `mapRow` (`store.ts:52-62`): `id→id`, `source_text→sourceText`,
  `translated_text→translatedText`, `source_lang→sourceLanguageCode`,
  `target_lang→targetLanguageCode`, `provider→provider` (typed `ProviderId` by cast only),
  `created_at→createdAt`.
- Search semantics: SQL `LIKE` with no `ESCAPE` clause. `%` and `_` typed by the user act as
  wildcards; `%` in a query matches anything, `_` matches exactly one character. There is no
  backslash escaping (SQLite `LIKE` has no default escape character). Case folding is
  whatever SQLite's ASCII-only `LIKE` folding does (dependency on SQLite; a full-text
  Unicode case-insensitive match does NOT exist). Query string is interpolated into the
  pattern with a template literal: non-string values (e.g. `null`, `42`) are coerced by
  JavaScript to their text (`"null"`, `"42"`). An empty query pattern `%%` matches every row.
  The fake store used in `tests/unit/electron/history-handlers.test.ts:79-90` lowercases both
  sides (Unicode-insensitive, no wildcard behavior) - the unit test pins handler wiring, NOT
  real SQL semantics. Do not read the fake as contract.
- Ordering: `ORDER BY created_at DESC` on an ISO-8601 UTC string column. `created_at` values
  are written by `new Date().toISOString()` (`store.ts:113`), so lexical order equals time
  order for app-written rows; hand-seeded rows in another format can misorder. Ties (same
  millisecond) are not broken by id: list/paging/pruning among equal `created_at` rows is
  unspecified SQLite order.
- Retention (`applyRetention`, `store.ts:88-95`), runs after EVERY successful insert
  (`store.ts:126`), driven by the `app.historyRetentionMode` read fresh from settings at each
  `history:add` (`electron/services/history/handlers.ts:30-36`):
  - `forever`: nothing.
  - `last-30-days`: `pruneOld`, comparing `created_at < cutoff` as TEXT (lexicographic).
  - `last-100-entries`: `pruneExcess`, keeps 100 by `created_at DESC` (ties unspecified).
  - any other mode value: nothing pruned (the else-if chain ignores it; settings schema keeps
    mode in range anyway).
- Disabling history (`app.historyEnabled: false` via `settings:update` or `history:toggle`):
  `add` returns `null` and inserts nothing, no retention runs (`store.ts:101-104`;
  `history-handlers.test.ts:141-157`). Existing rows stay; `list`/`search`/`delete`/`clear`
  still work. Re-enabling starts inserting again.
- `shared/schemas/history-entry.ts:10-20` defines `historyEntrySchema` (id/sourceText min 1,
  provider enum `['google','libretranslate']`, `createdAt` `z.string().datetime({ offset: true })`).
  `git grep` shows no consumer in `electron/` or `app/` - only
  `tests/unit/shared/history-entry.test.ts`. The store performs NO validation of add inputs.

## 2. Wiring and global rules

- Registration: `registerIpcHandlers` (`ipc-setup.ts:60-138`) on app start; one `ipcMain.handle`
  per channel. Electron passes an `IpcMainInvokeEvent` as first argument; every handler in
  scope ignores it (`ipc-setup.ts:109`, `:164`, `:181`, `:237` ...).
- Payload validation at the boundary: NONE for these channels. `ipc-setup.ts` casts the raw
  payload (`patch as {...}` `:165-168`, `input as {...}` `:182-185`, `:238-240`). There are no
  zod request schemas on these channels. Validation happens inside the services, over merged
  state (settings) or never (history/secrets values).
- The only renderer-side gate is the preload channel allowlist (`preload/index.ts:50`); an
  unknown channel name throws in preload with the message (verbatim, `:57`):
  `preload: channel "${channel}" is not registered`.
- Error category: none of the settings/secrets/history code paths attach a `category` property.
  Everything reaching `safeHandler` from these channels therefore reports category `unknown`
  (see section 4). Classified `AppError` categories (`shared/types/errors.ts:1-13`) come only
  from provider/translation paths, out of scope here.
- `safeHandler` dev flag per registration:
  - `app:get-version`, `app:get-platform` (`ipc-setup.ts:61-68`): flag = `deps.isDev`;
  - settings, secrets, pick-file (`ipc-setup.ts:145-147`): always `false`;
  - history (`ipc-setup.ts:202-204`): always `false`.

## 3. Channel-by-channel

Conventions: "Response" = value the main handler resolves with (what a Rust core must return
from its equivalent call). "Thrown" = error surfaced after `safeHandler` wrapping, message
shown post-wrap: `[unknown] <Name>: <raw message>` (section 4).

### 3.1 `app:get-version`

- Handler: `ipc-setup.ts:67`; body `() => app.getVersion()`.
- Request: none declared (`channels.ts:178-181` `request: void`); extra args ignored.
- Response: `string` from Electron `app.getVersion()`. Dependency: Electron; in dev it reports
  `package.json:3` `"version": "0.1.1"`, in packaged builds the bundle metadata. A harness
  stubs the electron module (ADR-003).
- Thrown: none realistically.
- Side effects: none. Ordering: stateless.

### 3.2 `app:get-platform`

- Handler: `ipc-setup.ts:68`; body `() => process.platform`.
- Request: none (`channels.ts:182-185`).
- Response: `NodeJS.Platform` string: the Node value for the running host, e.g. `"darwin"`,
  `"linux"`, `"win32"`. Dependency: Node. Rust core must map `macos→"darwin"`,
  `linux→"linux"` to stay byte-identical.
- Thrown: none. Side effects: none.

### 3.3 `settings:get`

- Handler: `ipc-setup.ts:162` → `settings/handlers.ts:52-59` → `store.load()`
  (`store.ts:251-310`).
- Request: none (`channels.ts:194-196`).
- Response: `{ app: AppSettings, providers: Record<string, unknown> }`
  (`settings/handlers.ts:11-14`, `:55-58`). `providers` carries registry-id keys only, each
  value zod-validated+stripped (transformed) because `load()` runs schemas (`store.ts:298-302`).
- Errors: effectively none. `load()` swallows every failure into defaults (`store.ts:305-309`),
  so the channel always resolves. The safeHandler wrapper is present but cannot see a service
  throw for this path.
- Side effects: may rename a corrupt `settings.json` to
  `settings.json.corrupted-<stamp>` (section 1.2.3). Never creates a file.
- Ordering/concurrency: re-reads disk on every call, NOT in the write chain; interleaves with
  `save()`/`reset()` and sees old-or-new file atomically.

### 3.4 `settings:update`

- Handler: `ipc-setup.ts:163-173` → `settings/handlers.ts:60-67` → `store.save()`
  (`store.ts:312-332`), merge/validation logic 1.2.4.
- Request shape (typed, not validated): `{ app?: Partial<AppSettings>,
  providers?: Record<string, unknown> }` (`store.ts:28-31`, cast `ipc-setup.ts:165-168`).
  A non-object payload behaves like an empty patch (spread of undefined-ish values); no
  error. Nested `app` objects must be complete (shallow merge). Unknown top-level patch keys
  are ignored (only `app` and `providers` are read).
- Constraints that can reject (first zod issue wins for the message): see 1.2.1 table; the
  merged app is validated whole, so an invalid `theme` string, `debounceMs: -5` /
  `debounceMs: 5001` / `debounceMs: 1.5`, bad enum, `defaultTargetLanguage: ""`, bad shortcut
  accelerator, `providerId: ""`, `sourceSelection` missing `code` when `mode: "explicit"`,
  empty-string entry in `targetHistory`, etc. each throw.
- Response: the full `{ app, providers }` AFTER merge, as stored in `current` (raw merge, NOT
  zod-stripped, see 1.2.4 step 2).
- Errors (all `[unknown]`):
  1. `Error: Invalid settings update at app.${pathLabel}: ${zodMessage}`
     (`store.ts:318-321`) - app-level validation failure.
  2. `Error: Invalid settings patch for provider "${descriptor.id}": ${zodMessage}`
     (`store.ts:87-90` direct-parse branch, `store.ts:103-106` merge branch). Pinned loosely
     by `settings-store.test.ts:129-145` (`/libretranslate/i`). `${zodMessage}` is the first
     zod v4 issue message text (version-pinned by `package.json:82`; contract tests should pin
     the wrapper text and treat the zod tail as version-locked).
  3. Raw fs errors from `mkdir`/`writeFile`/`rename` (`Error` with `code` such as `EACCES`);
     message is Node's own text.
- Side effects: writes `settings.json` atomically (creating `userDataDir` if needed); applies
  nothing at rest - re-application to live app state happens in the IPC wrapper (below).
- Wrapper side effects (`ipc-setup.ts:163-173` + `reapplyAppSettings` `:149-160`): after a
  successful update only, re-registers the quick-translate shortcut
  (`controller.applyFromSettings(result.app.shortcuts.quickTranslate,
  result.app.shortcuts.quickTranslateEnabled)`) and re-applies tray/close behavior
  (`applier.apply({ showTray, closeBehavior })`). Failures of these are outside the try? No:
  they run inside the safeHandler-wrapped function, so a throw there also surfaces as
  `[unknown]`.
- Ordering/concurrency: serialized via `enqueueWrite` with `reset()` and other `update`s; FIFO
  by call order; failures don't stall the queue (1.2.2).

### 3.5 `settings:reset`

- Handler: `ipc-setup.ts:174-179` → `settings/handlers.ts:68-75` → `store.reset()`
  (`store.ts:334-344`).
- Request: none (`channels.ts:202-204`).
- Response: `{ app, providers }` = defaults (app from `defaultAppSettings`, providers seeded
  from registry) (`settings-store.test.ts` not applicable; pinned via
  `settings-reset-handler.test.ts:67-101`).
- Errors: only fs write/mkdir errors (`[unknown]`).
- Side effects: writes defaults to `settings.json` (file is rewritten, not deleted); then
  `reapplyAppSettings` with the default values (`ipc-setup.ts:176`).
- Does NOT clear `secrets.json`, history DB, or quarantined files.
- Ordering: same serialized queue as `save()`.

### 3.6 `settings:pick-file`

- Handler: `ipc-setup.ts:191-198` → `handlePickFile` (`electron/main/pick-file.ts:85-157`)
  with deps bound to Electron `dialog.showOpenDialog`, `node:fs/promises` `stat` and
  `readFile`.
- Request: `{ filters?: readonly { name: string, extensions: string[] }[],
  validate?: 'google-service-account' }` (`channels.ts:111-124`). Validation: none applied to
  the request itself; `validate === 'google-service-account'` (exact string) is the only
  behavior switch; any other/absent value = plain pick.
- Flow:
  1. Filters sent to dialog: validated mode ignores renderer filters and always uses
     `[{ name: 'JSON', extensions: ['json'] }]` (`pick-file.ts:13-18`, `:92-94`; pinned
     `tests/unit/electron/main/pick-file.test.ts:123-145`); unvalidated mode passes
     `input.filters ?? []` through (`:94`).
  2. `showOpenDialog({ properties: ['openFile'], filters })`. Canceled OR empty
     `filePaths` → `{ filePath: null }` (no `validation` key at all) (`:103-107`; pinned test
     `:255-271`). Dependency: Electron native file dialog.
  3. Unvalidated pick → `{ filePath: filePaths[0] }`, no read, no validation key
     (`:111-115`; pinned test `:297-305`).
  4. Validated mode: `stat` first. `size > MAX_CREDENTIALS_FILE_BYTES` (`1_000_000`,
     `pick-file.ts:11`) → `{ filePath, validation: { ok: false, error: 'too-large' } }`,
     readFile never called (`:117-128`; pinned test `:147-159`; size exactly at cap is
     allowed, test `:161-172`).
  5. `stat` or `readFile` throw → `{ filePath, validation: { ok: false, error: code } }`
     with codes from `resolvePickFileErrorCode` (`:54-70`): `ENOENT`/`EACCES`/`EPERM` →
     `'permission-denied'`; `EISDIR` → `'not-a-file'`; everything else (missing `code`,
     non-object, unknown code) → `'unreadable'` (pinned test `:83-109`). Raw message never
     crosses the boundary (pinned test `:187-202`, `:204-230`).
  6. Contents parsed by `validateGoogleServiceAccountJson`
     (`electron/services/settings/credentials-validator.ts:32-74`): returns
     `{ ok: true }` or one of the exact errors:
     - `'File is not valid JSON.'` (`:40-44`),
     - `'JSON root must be an object.'` (null or array root, `:46-51`),
     - `` `Missing required key${missing.length > 1 ? 's' : ''}: ${missing.join(', ')}.` ``
       (`:64-68`) - required keys checked in order `client_email`, `private_key`,
       `project_id` (`:14-18`); "missing" = absent, non-string, or empty string.
- Response shape: `{ filePath: string | null, validation?: { ok: boolean, error?: string } }`
  (`channels.ts:131-134`). In-band errors, not thrown (except dialog-layer rejections, which
  surface through safeHandler as `[unknown]`).
- Side effects: reads a user-chosen file (bounded to 1 000 000 bytes by pre-stat); writes
  nothing. No path is persisted here - the caller stores the path via `settings:update`.
- `readFile` decodes UTF-8 with Node's lossy default (`'utf8'` mode replaces invalid bytes; no
  `fatal` flag), so invalid UTF-8 reaches the JSON parser as replacement characters.
- Concurrency: no locking; two opens = two dialogs; no shared state.

### 3.7 `secrets:set`

- Handler: `ipc-setup.ts:180-186` → `settings/handlers.ts:76-85` → `vault.set`
  (`secrets/vault.ts:97-123`).
- Request: `{ providerId: string, secret: string }` (`channels.ts:136-139`). Validation: NONE.
  Any string providerId (including unknown ones, `'__proto__'` edge see section 5) is stored;
  empty-string secret is stored (presence then reports present); non-string secret reaches
  `safeStorage.encryptString` (throw → `[unknown] TypeError`) or is stored raw in the ephemeral
  map.
- Response: `{ stored: true, ephemeral: boolean }` (`vault.ts:100-123`). `stored` is always
  `true` when no throw; `ephemeral` = true only when encryption was unavailable at vault
  construction (`vault.ts:74`).
- Persisted mode steps: encrypt → base64 → read file → set `file[providerId] = { cipher,
  lastUpdated }` → mkdir + atomic write. Ephemeral mode: Map.set, no fs access.
- Errors: `[unknown] SyntaxError: ...` on corrupt existing `secrets.json` (1.3); fs write
  errors; `safeStorage` encrypt failures.
- Side effects: creates/rewrites `secrets.json` (persisted mode only). Never logs the secret;
  plaintext never in responses (`tests/integration/secrets-boundary.test.ts:106-112` pins the
  echo check).
- Concurrency: NO serialization (contrast settings store): read-modify-write per call; two
  concurrent `secrets:set` for different providers can lose one update (last writer wins on
  the whole file). Clock: one `new Date().toISOString()` per call (`vault.ts:98`).

### 3.8 `secrets:test`

- Handler: `ipc-setup.ts:187-190` → `settings/handlers.ts:86-90` → `vault.test`
  (`vault.ts:125-155`).
- Request: `{ providerId: string }` (`channels.ts:146-148`). No validation.
- Response: `{ present: boolean, lastUpdated: string | null }`. Absent → `{ present: false,
  lastUpdated: null }` (`vault.ts:129-134`, `:144-149`; pinned `secrets-vault.test.ts:59-67`).
  Present → stored `lastUpdated` verbatim, which matches ISO with `T` after year+month+day
  (test pins regex `/^\d{4}-\d{2}-\d{2}T/`, `:79`).
- Reads the file fresh on every call (persisted mode); ephemeral mode reads the Map.
- Errors: corrupt file → `[unknown] SyntaxError: ...` (same as 3.7). Unknown providerId →
  `present: false`, no error.
- Side effects: none (pure read). No secret material in output
  (`secrets-boundary.test.ts:93-97`).

### 3.9 `history:add`

- Handler: `ipc-setup.ts:236-241` → `history/handlers.ts:29-37` → `store.add`
  (`history/store.ts:97-129`).
- Request (typed only, `channels.ts:280-286`): `{ sourceText: string, translatedText: string,
  sourceLanguageCode: string, targetLanguageCode: string, provider: string }`. No validation;
  `provider` is any string (cast to `ProviderId`, `handlers.ts` passes it through;
  `store.ts:112`). Missing/`undefined` fields hit better-sqlite3 binding rules → native
  `TypeError` (numbers must be finite, etc. for null/undefined: `undefined` binding throws,
  `null` violates `NOT NULL` with a `SqliteError`) - dependency: better-sqlite3 messages, not
  quoted here.
- Behavior: `settings.load()` (fresh disk read) → `add(input, app.historyRetentionMode,
  app.historyEnabled)`.
- Response: full stored `HistoryEntry` (`shared/types/history.ts:5-13`) or `null` when
  `historyEnabled` false (`store.ts:101-104`; pinned `history-handlers.test.ts:141-157`).
  Fields: `id` = `crypto.randomUUID()` (lowercase UUIDv4, `store.ts:107`); `createdAt` =
  `new Date().toISOString()` (`store.ts:113`); all other fields echo input verbatim.
- Errors: history-unavailable (init failure) throw - see 3.10 common rule; retention is part
  of add: after insert, `applyRetention` runs (1.4). Side effect may delete older rows.
- Side effects: one INSERT (+prune DELETEs) per add; WAL sidecar churn; reads settings file.
- Concurrency: handlers are synchronous DB calls on the main process event loop; two adds race
  on the awaited `settings.load()` but inserts serialize by the main thread. Row order =
  completion order.

### 3.10 History channels: common init-failure rule

`registerHistoryChannels` (`ipc-setup.ts:201-234`) opens the DB once at startup. If
`createHistoryStore` throws, the error is caught, logged via
`console.error('[history] better-sqlite3 initialization failed', err)` (`:215-219`), and every
history channel later throws (verbatim template, `ipc-setup.ts:227-230`; note the string
itself contains a U+2014 em dash character, quoted byte-exact):

`History store is unavailable. better-sqlite3 failed to initialise: ${cause}. Reinstall (pnpm install) - postinstall rebuilds the native module against the current Electron ABI.`

`${cause}` = the init error's `.message` (or `String(err)`). Over IPC this becomes
`[unknown] Error: History store is unavailable. ...`. Applies to all six history channels.

### 3.11 `history:list`

- Handler: `ipc-setup.ts:242-248` → `history/handlers.ts:38` → `store.list`
  (`store.ts:131-138`).
- Request (`channels.ts:288-291`): `{ limit?: number, offset?: number }`. The object is
  REQUIRED (calling with `undefined` throws `TypeError: Cannot read properties of undefined`
  at `store.ts:133`). No value validation: negatives, floats, huge numbers pass to SQLite /
  better-sqlite3 binding rules (dependencies; `LIMIT -1` in SQLite means unbounded, float/NaN
  bindings throw in better-sqlite3).
- Defaults: `limit` 50, `offset` 0 (`store.ts:133-134`; the handler test fake mirrors the
  defaults, `history-handlers.test.ts:73-77`).
- Response: `HistoryEntry[]`, newest-first by `created_at DESC` (ties unspecified), `SELECT *`
  columns mapped via `mapRow` (1.4).
- Errors: unavailable-store throw (3.10); SQLite errors (corrupt DB).
- Side effects: none.

### 3.12 `history:search`

- Handler: `ipc-setup.ts:249-255` → `history/handlers.ts:39` → `store.search`
  (`store.ts:140-148`).
- Request (`channels.ts:293-296`): `{ query: string, limit?: number }`; object required; no
  validation; non-string `query` coerced by `` `%${input.query}%` `` template.
- Response: `HistoryEntry[]` like list, `limit ?? 50`, no offset support. Semantics (LIKE,
  wildcards, case, escaping) per 1.4 "Search semantics".
- Errors/side effects: same as list. Read-only.

### 3.13 `history:delete`

- Handler: `ipc-setup.ts:256-262` → `history/handlers.ts:40` → `store.deleteEntry`
  (`store.ts:150-152`).
- Request (`channels.ts:246-249`): `{ id: string }` (object required; no validation; unknown
  id = no-op, no error, changes = 0 ignored).
- Response: the wrapper discards the store's `void` and returns `null`
  (`ipc-setup.ts:257-260`). The declared contract says `void` (`channels.ts:248`); the ACTUAL
  value is `null` (brief correction, section 7).
- Side effect: `DELETE FROM history WHERE id = @id`. No settings interaction.

### 3.14 `history:clear`

- Handler: `ipc-setup.ts:263-265` → `history/handlers.ts:41` → `store.clear`
  (`store.ts:154-156`).
- Request: none (`channels.ts:250-252`).
- Response: `undefined` (void resolved through the wrapper).
- Side effect: deletes every row; does NOT touch settings (`historyEnabled` unchanged), does
  NOT VACUUM, does NOT shrink the DB file.

### 3.15 `history:toggle`

- Handler: `ipc-setup.ts:266-269` → `history/handlers.ts:42-44` → `store.save({ app: {
  historyEnabled: enabled } })` (`settings/store.ts:312-332`).
- Request (`channels.ts:254-257`): `{ enabled: boolean }` (object required). Validation only
  indirectly through the settings merge: non-boolean → `[unknown] Error: Invalid settings
  update at app.historyEnabled: <zod message>`.
- Response: `undefined`.
- Side effects: writes `settings.json` through the settings write chain (so it serializes
  against `settings:update`). It does NOT run `reapplyAppSettings` (that wrapper lives only on
  the `settings:update`/`settings:reset` IPC handlers, `ipc-setup.ts:149-179`); nothing outside
  the settings file changes at toggle time.
- Interaction: the NEXT `history:add` re-reads settings and sees the new flag (3.9).

## 4. How errors reach the renderer

### 4.1 safeHandler (verbatim logic)

`electron/services/ipc/safe-handler.ts:22-42`. On throw inside any wrapped handler:

```ts
const message = err instanceof Error
  ? `${err.name}: ${err.message}`
  : String(err)
const category = (err as { category?: string }).category ?? 'unknown'
const detail = isDev
  ? `[${category}] ${message}\n${(err as Error).stack ?? ''}`
  : `[${category}] ${message}`

throw new Error(detail)
```

- Non-Error throws (string/number/null) are stringified. Pinned examples
  (`tests/unit/electron/safe-handler.test.ts`): categorized error →
  `[auth] ProviderFailure: bad key` (`:43-48`), no `cause` own-property ever (`:50-56`),
  no `\n` outside dev (`:58-62`), dev appends stack after `\n` (`:64-70`),
  string throw → `[unknown] boom` (`:72-77`).
- For every channel in section 3 the category is always `unknown` (2. bullets).
- Dev stacks: only the `ipc-setup.ts:61-68` registrations can append (flag `deps.isDev`).

### 4.2 Electron invoke wrapper + preload re-wrap

Between main and renderer Electron adds its own prefix for rejected `ipcMain.handle` calls;
the repo's own stripping regex proves the expected shape (`shared/errors/format.ts:43-44`):
`Error invoking remote method '<channel>': Error: ...` (Electron behavior; harness-level
tests that drive the handler directly do NOT see it).

Preload then re-throws (`electron/preload/index.ts:64-72`, verbatim template `:69`):

```ts
throw new Error(`[${channel}] ${message}`, { cause: err })
```

So a `settings:update` zod failure ends up in the renderer as message (composition of
`store.ts:321` + 4.1 + Electron + 4.2):

`[settings:update] Error invoking remote method 'settings:update': Error: [unknown] Error: Invalid settings update at app.debounceMs: <zod message>`

(preload also logs `[IPC:${channel}]` + message + raw error to the dev console first,
`preload/index.ts:66-67`.)

### 4.3 Renderer display parsing (for message parity, UI-side)

`formatErrorMessage` (`shared/errors/format.ts:79-103`): strips the Electron wrapper
(`stripIpcWrapper`, `:57-59`), extracts `[category]` via `/^\[([a-z_]+)\]\s*/` (`:45`), drops
an `AppError: ` prefix (`:46`), unknown category → label `Unknown error` (`:41`) and short
text = `'Something went wrong. See details for the underlying error.'`
(`:24-25`, used via `:91-93`); provider hints after ` - ` (a U+2014 em dash in the regex
`/\s-\s+(.+)$/`, `:47`) are appended to a friendly label. `detail` = the stripped string.

## 5. Traps for a Rust port

1. JSON file layout: key order = JS insertion order (`store.ts` spread order in 1.2.4), indent
   2, no trailing newline, UTF-8 no BOM. A byte-exact oracle diff must reproduce it; ADR-003
   compares parsed JSON, but pick byte compare only with this in mind. `15000` not `15_000`.
2. JSON.stringify drops `undefined`-valued keys silently; zod treats them as missing → a
   patch like `{ app: { theme: undefined } }` fails with `...app.theme: Required`.
3. zod numbers are JS doubles: `.int()` rejects NaN/Infinity/1.5; a Rust `i64` vs `f64`
   choice changes what `debounceMs: 2.0` (JSON `2.0`) validates. JSON `2.0` parses to
   `Number.isInteger` true in JS. Also `>2^53` integers lose precision before validation.
4. `save()` returns/stores the RAW merged object (unknown `app.*` keys included, no zod
   transform); `load()` returns the zod-stripped+transformed object. So `targetHistory`
   dedupe/cap-at-5 (`shared/schemas/settings.ts:51-67`) and unknown-key stripping are
   READ-time behaviors. A naive "always validate what you write" Rust port diverges.
5. `schemaVersion` unknown-but-positive (e.g. `2`) loads successfully, is forced to `1` in
   memory, and the next write rewrites the file to `1`. `schemaVersion: 0`/`1.5`/missing-with
   -no-app → quarantine. No forward compatibility check exists.
6. `providers` is a REQUIRED key for a valid settings file; a legacy file without it gets
   quarantined. Legacy `providers` with extra/removed ids: extras dropped at load.
7. Migration set is exactly: inject `schemaVersion`, scalar `activeProvider` → structured
   object, backfill `showTray`/`closeBehavior`/`targetHistory`. Nothing else; partial
   `activeProvider` objects (e.g. missing `sourceSelection`) are NOT migrated → quarantine.
8. Timestamps: everywhere `new Date().toISOString()` → fixed-width `YYYY-MM-DDTHH:mm:ss.sssZ`
   (always 3 fractional digits, always `Z`). Retention cutoff math is `Date.now() -
   30*24*60*60*1000` (exactly 2 592 000 000 ms) and compared as TEXT, lexicographic. A Rust
   port must serialize identically or string comparisons drift. Quarantine stamp additionally
   replaces `:` and `.` with `-`.
9. Tie ordering: rows sharing one `created_at` millisecond have unspecified relative order in
   list/paging/pruning. Deterministic contract tests need distinct timestamps per row (ADR-003
   clock injection).
10. `history:search`: `%` and `_` are live wildcards (no `ESCAPE` clause, no pre-escaping,
    `store.ts:76-78`, `:141`); LIKE case folding is ASCII-only (SQLite dependency);
    `query` coerced via `%${query}%`. The unit-test fake (`history-handlers.test.ts:79-90`)
    is case-insensitive and wildcard-free - do not copy its semantics.
11. `limit`/`offset`/`keep`: unvalidated JS numbers handed to SQLite as-is; `-1` LIMIT means
    "no limit" in SQL; float/NaN binding behavior is better-sqlite3 native (dependency).
    Default 50 is applied in JS (`?? 50`), so explicit `null` → 50 but `0` → 0 rows.
12. History ids: lowercase UUIDv4 from `crypto.randomUUID()` (`store.ts:107`); compare by
    regex, not value. `createdAt`/`lastUpdated` come from wall clock; harness must stub
    `Date` (the three clock sites: `history/store.ts:113`, `secrets/vault.ts:98`,
    `settings/store.ts:226` + `:90` cutoff).
13. `historyEntrySchema` (`shared/schemas/history-entry.ts`) is dead weight: the main path
    never validates entries (no enum check on `provider`, empty strings allowed in
    `sourceText` despite min(1) - a Rust "port" that enforces the schema will reject inputs
    Electron accepts).
14. `providerId` on `secrets:set`/`secrets:test` is unvalidated: unknown ids store fine and
    report present. `'__proto__'`-style ids hit JS object semantics
    (`file['__proto__'] = {...}` at `vault.ts:113` is a prototype assignment, and the entry
    then vanishes from `JSON.stringify`) - a JS artifact a `BTreeMap`-based Rust core cannot
    and should not replicate; the honest port path is to validate provider ids against the
    registry and document the deviation.
15. `secrets:test`/`set`/`get` do a fresh full-file read each call; `vault` never re-checks
    `isEncryptionAvailable` after construction (`vault.ts:74`). Ephemeral secrets die on
    restart; persisted mode never consults the ephemeral map (mixed state is impossible per
    instance but a Rust port unifying both paths must pick one visible behavior per run).
16. Corrupt `secrets.json` throws raw `SyntaxError` through every operation (no quarantine,
    no fallback) while corrupt `settings.json` self-heals to defaults + quarantine file. The
    asymmetry is real behavior.
17. Node's `SyntaxError` and `TypeError` messages (and the Electron/Node error text in
    `[unknown] Name: message`) vary across V8/Node versions; contract comparisons should pin
    the `[category] Name: ` prefix and treat tail text as version-pinned, except the repo's
    OWN strings (1.2.3 quarantine name, 3.4/1.2.4 error templates, 3.6 codes, 3.10 history
    message) which are byte-pinned here. The 3.10 message and the `HINT_RE` (`format.ts:47`)
    contain a literal U+2014 em dash inside quoted strings - reproduce byte-exactly; this
    document's prose avoids em dashes but these quotes keep them.
18. Path handling: only `path.join(userDataDir, <fixed name>)` (`store.ts:235`,
    `vault.ts:72`, `ipc-setup.ts:210`); no user path ever joins settings/secrets/history
    writes. `credentialsJsonPath` and picked paths are stored/returned verbatim, never
    screened, canonicalized, or tilde-expanded by these services. Unicode in paths is
    Node/OS-normalized (macOS NFD), not app-normalized (OS dependency, not dug).
19. Shortcut validation uses platform `'linux'` regardless of host
    (`shared/schemas/settings.ts:21`); `CommandOrControl` therefore validates as `ctrl`
    structure. The stored string itself is untouched (no normalization, no trim persistence -
    trimming happens inside parse only, `quick-translate.ts:117-120`).
20. No trimming anywhere on: secret values, history texts, `projectId`, language
    codes. `z.string().min(1)` passes `" "`. A Rust port using `.trim()` validators diverges.
    Exception, `endpoint`: zod 4.6.7 `.url()` replaces the value with the trimmed text minus tabs
    and newlines (`node_modules/zod/v4/core/schemas.js:268,292,318`), so the stored endpoint is
    trimmed; the `http(s)` refine then runs on that output.
21. `dialog.showOpenDialog`, `safeStorage` availability + cipher bytes, `app.getVersion()`,
    `process.platform`, SQLite `LIKE`/`LIMIT` semantics, better-sqlite3 binding errors,
    `JSON.parse`/`stringify` message text: all external dependencies, named and not
    reproduced from memory here. The parity harness stubs `electron` (ADR-003) so 1-3 above
    are harness-controlled for Electron; the Rust side must match the stubbed values.
22. `app:platform` strings: Node spellings (`"darwin"`, `"linux"`) vs Rust
    `std::env::consts::OS` (`"macos"`, `"linux"`). Map on the Rust side.
23. Write-race posture differs per service: settings serialized (`enqueueWrite`), secrets
    unsynchronized read-modify-write, history single-sync-connection. A Rust core that adds
    a global lock changes observable interleaving (test 3.7 concurrency).

## 6. Proposed contract cases

Format: `name | calls in order | what to compare`. Oracle = Electron handlers driven directly
(electron stubbed, clock + uuid controlled per ADR-003); "file" = parsed JSON unless noted.

| # | case | calls | compare |
|---|---|---|---|
| 1 | fresh dir get | `settings:get` | full response = 1.2 default JSON, file still absent |
| 2 | plain update + byte check | `settings:update {app:{debounceMs:600}}`, then `settings:get` | response merged (debounceMs 600, others default); `settings.json` byte-exact vs 1.2 JSON with only that value changed (indent/order/no-newline) |
| 3 | update reject | `settings:update {app:{debounceMs:5001}}` | thrown message `Invalid settings update at app.debounceMs: <zod>` + no file created |
| 4 | update missing nested | `settings:update {app:{shortcuts:{quickTranslate:'CommandOrControl+Shift+X'}}}` | reject mentions `shortcuts` (openMain required path); `current` unchanged; file unchanged |
| 5 | unknown app key passthrough | `settings:update {app:{zzExtra:1}}`, then `settings:get` | update response HAS `zzExtra`; file HAS it; get response strips it (next save drops from file) |
| 6 | provider https patch | `settings:update {providers:{libretranslate:{endpoint:'https://x.example'}}}` | slice = defaults + endpoint, other fields intact |
| 7 | provider bad url patch | `settings:update {providers:{libretranslate:{endpoint:'ftp://nope.example'}}}` | thrown `Invalid settings patch for provider "libretranslate": <zod>` + file untouched |
| 8 | unknown provider patch | `settings:update {providers:{bogus:{a:1}}}` | resolves; response has no `bogus` |
| 9 | targetHistory write-vs-read asymmetry | `settings:update {app:{targetHistory:['a','a','b']}}`, then `settings:get` | update response/file keep `['a','a','b']`; get response `['a','b']` |
| 10 | targetHistory cap | update with 7 unique codes, then `settings:get` | get response = first 5 |
| 11 | empty string in targetHistory | update `{app:{targetHistory:[''] }}` | reject at `app.targetHistory` |
| 12 | reset | update debounceMs 999; `settings:reset`; read file | response = defaults; file = 1.2 default JSON |
| 13 | corrupt file | write `'{ not valid json'` to settings.json; `settings:get` | defaults returned; quarantine file matching `settings.json.corrupted-*` exists; original gone |
| 14 | app-level invalid | write file with `debounceMs:'x'`; `settings:get` | defaults; quarantine exists |
| 15 | legacy scalar provider | write file with `activeProvider:'google'`; `settings:get` | structured `{providerId:'google',sourceSelection:{mode:'auto'},targetLanguage:null}`; NO quarantine |
| 16 | missing backfills | write valid file minus `showTray`,`closeBehavior`,`targetHistory`; get | backfilled defaults, no quarantine |
| 17 | schemaVersion 0 | write with `schemaVersion:0`; get | defaults + quarantine |
| 18 | schemaVersion 2 | write valid file with `schemaVersion:2`; get; update `{app:{debounceMs:400}}`; read file | get succeeds (app as file); file after update has `schemaVersion:1` |
| 19 | missing schemaVersion | write valid file without key; get | loads, response `schemaVersion` 1 |
| 20 | missing providers key | write valid file without `providers`; get | defaults + quarantine (required key) |
| 21 | bad provider slice heals | write file with `providers.libretranslate.endpoint:'ftp://x'`; get | that slice = defaults, other data kept, no quarantine |
| 22 | burst serialization | 3 parallel updates closeBehavior ask/hide/quit | all resolve; file = last enqueued; no `.tmp` left |
| 23 | queue drains after reject | failing `{app:{debounceMs:-42}}` then valid `{app:{closeBehavior:'hide'}}` | first rejects, second resolves and lands |
| 24 | reset vs save | update debounceMs 777; parallel `settings:reset` + save closeBehavior 'hide' | file: debounceMs 350 + closeBehavior 'hide' |
| 25 | secrets stored mode | `secrets:set {providerId:'google',secret:S}`; `secrets:test google`; read file | `{stored:true,ephemeral:false}`; present + clock-pinned `lastUpdated` ISO; file has `cipher` base64, NOT `S` |
| 26 | secrets absent | `secrets:test {providerId:'google'}` first | `{present:false,lastUpdated:null}`; no file |
| 27 | secrets ephemeral | stub encryption unavailable; set; test; read dir | `{stored:true,ephemeral:true}`; present true; no `secrets.json` on disk |
| 28 | secrets unknown id | set `{providerId:'bogus'}`; test | stored true; present true (no registry check) |
| 29 | corrupt secrets.json | write `secrets.json` = `'{x'`; `secrets:test` | rejected, message starts `[unknown] SyntaxError`; no quarantine file |
| 30 | secret not echoed | set; then `settings:get` + `secrets:test` | response JSONs contain neither plaintext nor its base64 (secrets-boundary rule) |
| 31 | add roundtrip | `history:add` valid input | entry: uuid-v4 shape, clock `createdAt`, fields echo; row via `history:list {}` identical |
| 32 | add while disabled | `history:toggle {enabled:false}`; `history:add` | `null`; settings file has historyEnabled false; row count 0 |
| 33 | add missing field | `history:add` without `sourceText` | rejects with binding/constraint error (pin category + name, not full text) |
| 34 | list paging/order | seed 3 rows clock 10:00/11:00/12:00; `history:list {limit:2}`, `{limit:2,offset:2}`, `{}` | DESC order; 2+1; default limit 50 all 3 |
| 35 | search semantics | seed `'Hello world'` + `'50% off'`; search `query:'hello'`, `'%'`, `'_off'`, `''` | pin actual SQLite matches (ASCII fold, wildcards) |
| 36 | delete | add; `history:delete {id}`; `history:delete {id:'nope'}` | first response null + row gone; second null, no error |
| 37 | clear | add 2; `history:clear`; `history:list {}` | empty; toggle state untouched |
| 38 | retention 30d | mode `last-30-days` in settings; seed old row (clock -31d) + add new | old row pruned by the add; add returns normally |
| 39 | retention 100 | mode `last-100-entries`; seed 100 distinct-time rows + add 1 | count 100, oldest dropped |
| 40 | retention forever | mode `forever`; seed old rows + add | nothing pruned |
| 41 | app:get-version / platform | both calls | equal to stubbed electron version string and Node-spelling platform string |
| 42 | pick cancel | stub dialog `{canceled:true,filePaths:[]}`; `settings:pick-file {validate:'google-service-account'}` | `{filePath:null}`, no `validation` key, no stat/read |
| 43 | pick validated ok | stub valid service-account JSON | `{filePath,validation:{ok:true}}` |
| 44 | pick too large | stub size 1_000_001 | validation `{ok:false,error:'too-large'}`, readFile never called; at exactly 1_000_000: ok |
| 45 | pick stat EISDIR / read EACCES | stub errors | codes `not-a-file` / `permission-denied`; response contains no raw message/path |
| 46 | pick missing keys | stub JSON lacking `private_key` + empty `project_id` | error text `Missing required keys: private_key, project_id.` (note: order follows required-key order `client_email`,`private_key`,`project_id`) |
| 47 | history unavailable | stub DB open failure; any history call | message matches 3.10 template byte-exact incl. U+2014 |
| 48 | dev stack flag | with isDev=true call `app:get-version` stub throwing vs `settings:update` failing | app channel message contains `\n` stack; settings channel never does |

That is 48 rows (above the 20-40 guide): cases 42-46 collapse if one pick-file case is desired
instead of five, and 38-40 collapse to a retention matrix row.

## 7. Brief corrections

1. Brief lists `shared/schemas/history-entry.ts` among constraint sources; it is not applied
   anywhere in the main process (`git grep` → only `tests/unit/shared/history-entry.test.ts`).
   The store validates nothing on add.
2. `history:delete` declared response `void` (`electron/ipc/channels.ts:246-249`) but the
   registered handler returns `null` (`electron/main/ipc-setup.ts:257-260`).
3. `settings:pick-file` is not in `settings/handlers.ts`; it lives in
   `electron/main/pick-file.ts` wired at `ipc-setup.ts:191-198`. The credentials validator is
   used ONLY by that handler path.
4. `vault.delete` is exported but never called by any production code in the repo (verified by
   `git grep`); it exists on the interface for tests/`secrets-boundary.test.ts` style use.
5. Brief implies history/search "escaping of % and _" exists; it does not. Pattern is raw
   `%${query}%` with no `ESCAPE` clause (`electron/services/history/store.ts:76-78`, `:141`).
6. The `3b6db8e` serialization fix is present and is `enqueueWrite`
   (`electron/services/settings/store.ts:244-249`); secrets has no equivalent (stated 3.7/5.23).
7. Zod is v4 (`package.json:82`), not v3; message tails quoted from zod depend on 4.6.x.

## 8. Glossary

| term | meaning |
|---|---|
| userData | Electron's per-app writable config dir; root for settings.json, secrets.json, history.db |
| safeStorage | Electron's OS-keychain-backed string encryption helper (`encryptString`/`decryptString`/`isEncryptionAvailable`) |
| cipher | base64 of the safeStorage-encrypted secret bytes, one of the two stored fields per provider |
| ephemeral mode | vault behavior when encryption unavailable: plaintext kept in process memory only, nothing on disk |
| quarantine | rename of an unparseable settings file to `settings.json.corrupted-<stamp>` before falling back to defaults |
| write chain | the settings store's FIFO promise queue serializing save/reset (`enqueueWrite`) |
| atomic write | write to `<file>.tmp` then `rename` onto the target |
| provider slice | the per-provider object under `providers.<id>` in settings.json, validated by that provider's own zod schema |
| descriptor | `ProviderDescriptor` record per provider: id, zod schema, default settings, form fields, adapter factory |
| retention mode | `'forever' \| 'last-30-days' \| 'last-100-entries'`; pruning policy applied after every history insert |
| WAL | SQLite journal mode set on the history DB; produces `-wal`/`-shm` sidecar files |
| accelerator | text shortcut like `CommandOrControl+C+C` stored in `app.shortcuts` |
| `AppError` / category | main-side typed error with `category` id (section 4); absent on all channels here, so `unknown` |
| oracle | the Electron main-process behavior the Rust core must reproduce (ADR-003) |
| contract case | one scripted call sequence with compared outputs (section 6) |
| mapRow | the SQL-column → camelCase-field function for history entries (`history/store.ts:52-62`) |
