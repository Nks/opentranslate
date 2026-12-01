import { app } from './electron-stub'
import { collectDocumentEntries } from './documents-tree'
import {
  documentsDumpLine,
  dumpLine,
  isEnoent,
  NOT_WIRED_MESSAGE,
  plainError,
  readString,
} from './protocol'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import Database from 'better-sqlite3'
import { SETTINGS_FILE } from '@electron/services/settings/store'
import { SECRETS_FILE } from '@electron/services/secrets/vault'

const HISTORY_DB_FILE: string = 'history.db'
const HISTORY_DUMP_SQL: string = 'SELECT id AS id, source_text AS sourceText, ' +
  'translated_text AS translatedText, source_lang AS sourceLanguageCode, ' +
  'target_lang AS targetLanguageCode, provider AS provider, created_at AS createdAt ' +
  'FROM history ORDER BY created_at DESC, rowid DESC'

async function dumpJsonFile(name: string): Promise<unknown> {
  const targetPath = join(app.getPath('userData'), name)

  try {
    return JSON.parse(await readFile(targetPath, 'utf8'))
  } catch (err: unknown) {
    if (isEnoent(err)) {
      return null
    }

    throw err
  }
}

function dumpHistoryRows(): unknown[] {
  const db = new Database(join(app.getPath('userData'), HISTORY_DB_FILE), {
    readonly: true,
  })

  try {
    return db.prepare(HISTORY_DUMP_SQL).all()
  } finally {
    db.close()
  }
}

export async function handleDump(id: number | null, what: unknown): Promise<string> {
  const target = readString(what)

  if (target === 'settings') {
    return dumpLine(id, target, await dumpJsonFile(SETTINGS_FILE))
  }

  if (target === 'secrets') {
    return dumpLine(id, target, await dumpJsonFile(SECRETS_FILE))
  }

  if (target === 'history') {
    return dumpLine(id, target, dumpHistoryRows())
  }

  if (target === 'documents') {
    return documentsDumpLine(id, await collectDocumentEntries())
  }

  return plainError(id, NOT_WIRED_MESSAGE)
}
