import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import { createHash } from 'node:crypto'
import {
  buildBundle,
  runBundle,
  terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  field,
  isRecord,
} from '@tests/parity/oracle/protocol'
import {
  fakeRoute,
  httpLines,
  lineShapes,
  outputLines,
  PINNED_MS,
  requestTarget,
  transcriptOf,
} from '@tests/unit/parity/oracle-fake-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const bundleTimeoutMs: number = 300_000
const notesPath: string = '<data>/docs/notes.txt'
const outputPathSuffix: string = 'docs/notes.ru.translated.txt'
const downloadUrl: string = '<fake>/download_file/out1'
const translatedBytes: string = 'Ola'

function sha256(text: string): string {
  return createHash('sha256').update(text, 'utf8').digest('hex')
}

function documentRoutes(): JsonLine[] {
  return [
    fakeRoute('GET /languages', [
      {
        code: 'en',
        name: 'English',
      },
    ]),
    fakeRoute('GET /frontend/settings', {
      filesTranslation: true,
      supportedFilesFormat: [
        '.txt',
      ],
    }),
    fakeRoute('POST /translate_file', {
      translatedFileUrl: downloadUrl,
    }),
    {
      ...fakeRoute('GET /download_file/out1', translatedBytes),
      raw: true,
    },
  ]
}

function happyTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: PINNED_MS,
    },
    {
      t: 'fake',
      routes: documentRoutes(),
    },
    {
      t: 'file',
      path: 'docs/notes.txt',
      text: 'Hello',
    },
    {
      t: 'uuid',
      value: '5f7f0d2a-0000-4000-8000-0000000000f1',
    },
    {
      t: 'dialog',
      path: notesPath,
    },
    {
      t: 'call',
      id: 1,
      channel: 'provider:switch',
      args: {
        providerId: 'libretranslate',
      },
    },
    {
      t: 'call',
      id: 2,
      channel: 'document:status',
      args: null,
    },
    {
      t: 'call',
      id: 3,
      channel: 'document:pick',
      args: null,
    },
    {
      t: 'call',
      id: 4,
      channel: 'document:translate',
      args: {
        filePath: notesPath,
        sourceLanguage: {
          mode: 'auto',
        },
        targetLanguage: 'ru',
      },
    },
    {
      t: 'call',
      id: 5,
      channel: 'document:reveal',
      args: {
        outputPath: '/etc/passwd',
      },
    },
    {
      t: 'dump',
      id: 6,
      what: 'documents',
    },
  ])
}

function httpLineForTarget(lines: JsonLine[], target: string): JsonLine {
  const found: JsonLine | undefined = httpLines(lines).find(
    (entry: JsonLine): boolean => requestTarget(entry) === target,
  )

  if (found === undefined) {
    throw new Error(`no http line for ${target} in ${JSON.stringify(lines)}`)
  }

  return found
}

function lineWithId(lines: JsonLine[], type: string, id: number): JsonLine {
  const found: JsonLine | undefined = lines.find(
    (entry: JsonLine): boolean => entry.t === type && entry.id === id,
  )

  if (found === undefined) {
    throw new Error(`no ${type} line for id ${String(id)} in ${JSON.stringify(lines)}`)
  }

  return found
}

describe('oracle document flow through the fake provider', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('picks, translates, reveals and dumps the documents tree', async (): Promise<void> => {
    buildBundle()

    const lines: JsonLine[] = outputLines(await runBundle(happyTranscript(), {
      timeoutMs: bundleTimeoutMs,
    }))

    expect(lineShapes(lines)).toEqual([
      'http:1',
      'http:1',
      'result:1',
      'http:2',
      'result:2',
      'http:3',
      'http:3',
      'result:3',
      'vault_read:4',
      'http:4',
      'http:4',
      'http:4',
      'result:4',
      'reveal:5',
      'result:5',
      'dump:6',
    ])

    const status: JsonLine = lineWithId(lines, 'result', 2)

    expect(status.result).toEqual({
      supported: true,
      formats: [
        '.txt',
      ],
      message: 'Document translation available',
    })

    const picked: JsonLine = lineWithId(lines, 'result', 3)
    const pickedValue: unknown = picked.result

    expect(isRecord(pickedValue)).toBe(true)
    expect(field(pickedValue, 'fileName')).toBe('notes.txt')
    expect(field(pickedValue, 'extension')).toBe('.txt')
    expect(String(field(pickedValue, 'filePath')).endsWith('/docs/notes.txt')).toBe(true)

    const upload: JsonLine = httpLineForTarget(lines, 'POST /translate_file')
    const parts: unknown = field(upload, 'multipart')

    expect(Array.isArray(parts)).toBe(true)

    const named: Record<string, unknown> = {}

    for (const part of parts as JsonLine[]) {
      named[String(field(part, 'name'))] = part
    }

    expect(Object.keys(named)).toEqual([
      'file',
      'source',
      'target',
    ])
    expect(field(named.file, 'filename')).toBe('notes.txt')
    expect(field(named.file, 'size')).toBe(5)
    expect(field(named.file, 'sha256')).toBe(sha256('Hello'))
    expect(field(named.source, 'sha256')).toBe(sha256('auto'))
    expect(field(named.target, 'sha256')).toBe(sha256('ru'))

    const download: JsonLine = httpLineForTarget(lines, 'GET /download_file/out1')

    expect(download.auth).toBe(false)
    expect(download.headers).toEqual({})

    const translated: JsonLine = lineWithId(lines, 'result', 4)
    const translatedValue: unknown = translated.result

    expect(field(translatedValue, 'provider')).toBe('libretranslate')
    expect(String(field(translatedValue, 'outputPath')).endsWith(outputPathSuffix)).toBe(true)

    const reveal: JsonLine = lineWithId(lines, 'reveal', 5)

    expect(String(reveal.path).endsWith(outputPathSuffix)).toBe(true)

    const revealed: JsonLine = lineWithId(lines, 'result', 5)

    expect(revealed.result).toBeNull()

    const documents: JsonLine = lineWithId(lines, 'dump', 6)

    expect(documents.documents).toEqual([
      {
        path: 'docs/notes.ru.translated.txt',
        kind: 'file',
        size: Buffer.byteLength(translatedBytes, 'utf8'),
        sha256: sha256(translatedBytes),
      },
      {
        path: 'docs/notes.txt',
        kind: 'file',
        size: 5,
        sha256: sha256('Hello'),
      },
    ])
  }, bundleTimeoutMs)

  it('rejects reveal without an output and writes no reveal line', async (): Promise<void> => {
    buildBundle()

    const lines: JsonLine[] = outputLines(await runBundle(transcriptOf([
      {
        t: 'clock',
        ms: PINNED_MS,
      },
      {
        t: 'call',
        id: 1,
        channel: 'document:reveal',
        args: null,
      },
      {
        t: 'dump',
        id: 2,
        what: 'documents',
      },
    ]), {
      timeoutMs: bundleTimeoutMs,
    }))

    expect(lineShapes(lines)).toEqual([
      'error:1',
      'dump:2',
    ])

    const rejected: JsonLine = lines[0] as JsonLine

    expect(rejected.category).toBe('internal_app_error')
    expect(rejected.name).toBe('AppError')
    expect(rejected.message).toBe('document:reveal: no translated file to show yet')
    expect((lines[1] as JsonLine).documents).toEqual([])
  }, bundleTimeoutMs)
})
