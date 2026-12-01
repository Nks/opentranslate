import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import {
  buildBundle, numberField, rows, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import { field } from '@tests/parity/oracle/protocol'
import {
  fakeRoute,
  httpLines,
  lineShapes,
  normalizedLanguages,
  outputLines,
  PINNED_MS,
  requestTarget,
  transcriptOf,
} from '@tests/unit/parity/oracle-fake-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const bundleTimeoutMs: number = 300_000
const fakeOriginPrefix: string = 'http://127.0.0.1:'

const libreRoutes: JsonLine[] = [
  fakeRoute('GET /languages', [
    {
      code: 'en',
      name: 'English',
    },
    {
      code: 'es',
      name: 'Spanish',
    },
  ]),
  fakeRoute('GET /frontend/settings', {
    filesTranslation: true,
    supportedFilesFormat: [
      'txt',
    ],
  }),
  fakeRoute('POST /translate', {
    translatedText: 'Hola mundo',
  }),
  fakeRoute('POST /detect', [
    {
      language: 'en',
      confidence: 0.9,
    },
  ]),
]

function libreTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: PINNED_MS,
    },
    {
      t: 'fake',
      routes: libreRoutes,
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
      channel: 'translation:translate',
      args: {
        text: 'Hello world',
        source: {
          mode: 'auto',
        },
        targetLanguage: 'es',
      },
    },
    {
      t: 'call',
      id: 3,
      channel: 'translation:detect',
      args: {
        text: 'Hello world',
      },
    },
    {
      t: 'dump',
      id: 4,
      what: 'settings',
    },
  ])
}

function effectIds(lines: JsonLine[], type: string): unknown[] {
  return lines
    .filter((entry: JsonLine): boolean => stringField(entry, 't') === type)
    .map((entry: JsonLine): unknown[] => [field(entry, 'id'), field(entry, 'provider_id')])
}

describe('oracle LibreTranslate through the fake provider', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('points the endpoint setting at the fake and logs every provider request', async (): Promise<void> => {
    buildBundle()

    const lines: JsonLine[] = outputLines(await runBundle(libreTranscript()))

    expect(lineShapes(lines)).toEqual([
      'http:1',
      'http:1',
      'result:1',
      'vault_read:2',
      'http:2',
      'result:2',
      'vault_read:3',
      'http:3',
      'result:3',
      'dump:4',
    ])

    const switchResult: unknown = field(lines[2], 'result')

    expect(field(switchResult, 'languages')).toEqual(normalizedLanguages)
    expect(field(switchResult, 'error')).toBeNull()
    expect(field(switchResult, 'selection')).toEqual({
      source: {
        mode: 'auto',
      },
      target: null,
    })
    expect(field(switchResult, 'capabilities')).toEqual({
      textTranslation: true,
      languageDetection: true,
      supportedLanguagesDiscovery: true,
      documentTranslation: true,
    })

    expect(field(lines[5], 'result')).toEqual({
      translatedText: 'Hola mundo',
      provider: 'libretranslate',
    })
    expect(field(lines[8], 'result')).toEqual({
      detectedLanguage: 'en',
      confidence: 0.9,
    })

    expect(httpLines(lines).map(requestTarget)).toEqual([
      'GET /languages',
      'GET /frontend/settings',
      'POST /translate',
      'POST /detect',
    ])
    expect(rows(field(httpLines(lines)[2], 'body_form'))).toEqual([
      'q=Hello world',
      'source=auto',
      'target=es',
      'format=text',
    ])
    expect(rows(field(httpLines(lines)[3], 'body_form'))).toEqual([
      'q=Hello world',
    ])
    expect(httpLines(lines).map(
      (entry: JsonLine): unknown => field(entry, 'auth'),
    )).toEqual([false, false, false, false])

    expect(effectIds(lines, 'vault_read')).toEqual([
      [2, 'libretranslate'],
      [3, 'libretranslate'],
    ])

    const settingsDump: unknown = field(lines[9], 'data')
    const libreSettings: unknown = field(field(settingsDump, 'providers'), 'libretranslate')
    const endpoint: string | null = stringField(libreSettings, 'endpoint')

    expect(endpoint?.startsWith(fakeOriginPrefix)).toBe(true)
    expect(numberField(settingsDump, 'schemaVersion')).toBeGreaterThan(0)
  }, bundleTimeoutMs)
})
