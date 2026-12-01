import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import { field } from '@tests/parity/oracle/protocol'
import {
  buildBundle, rows, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  fakeRoute,
  googleFakeRoutes,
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

const providerRoutes: JsonLine[] = [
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
    filesTranslation: false,
    supportedFilesFormat: [],
  }),
  ...googleFakeRoutes,
]

function providerTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: PINNED_MS,
    },
    {
      t: 'fake',
      routes: providerRoutes,
    },
    {
      t: 'call',
      id: 1,
      channel: 'providers:list',
      args: null,
    },
    {
      t: 'call',
      id: 2,
      channel: 'language:list',
      args: {
        providerId: 'libretranslate',
      },
    },
    {
      t: 'call',
      id: 3,
      channel: 'provider:switch',
      args: {
        providerId: 'libretranslate',
      },
    },
    {
      t: 'call',
      id: 4,
      channel: 'language:list',
      args: {
        providerId: 'libretranslate',
      },
    },
    {
      t: 'call',
      id: 5,
      channel: 'language:list',
      args: {
        providerId: 'google',
      },
    },
    {
      t: 'call',
      id: 6,
      channel: 'settings:update',
      args: {
        providers: {
          google: {
            authMode: 'api-key',
            projectId: 'fake-project',
          },
        },
      },
    },
    {
      t: 'call',
      id: 7,
      channel: 'provider:switch',
      args: {
        providerId: 'google',
      },
    },
    {
      t: 'call',
      id: 8,
      channel: 'translation:detect',
      args: {
        text: 'Bonjour',
      },
    },
  ])
}

function fieldOfEntries(entries: unknown, name: string): unknown[] {
  return (rows(entries) ?? []).map(
    (entry: unknown): unknown => field(entry, name),
  )
}

describe('oracle provider registry and language catalog through the fake', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('lists the shipped descriptors and switches providers without an extra request', async (): Promise<void> => {
    buildBundle()

    const lines: JsonLine[] = outputLines(await runBundle(providerTranscript()))

    expect(lineShapes(lines)).toEqual([
      'result:1',
      'result:2',
      'http:3',
      'http:3',
      'result:3',
      'result:4',
      'result:5',
      'result:6',
      'vault_read:7',
      'http:7',
      'result:7',
      'http:8',
      'result:8',
    ])

    const descriptors: unknown = field(lines[0], 'result')

    expect(fieldOfEntries(descriptors, 'id')).toEqual(['google', 'libretranslate'])

    const googleDescriptor: unknown = rows(descriptors)?.[0]

    expect(stringField(googleDescriptor, 'displayName')).toBe('Google Cloud Translation')
    expect(fieldOfEntries(field(googleDescriptor, 'settingsFields'), 'key')).toEqual([
      'enabled',
      'authMode',
      'projectId',
      'credentialsJsonPath',
      'edition',
      'location',
      'requestTimeoutMs',
    ])
    expect(fieldOfEntries(field(googleDescriptor, 'secretFields'), 'key')).toEqual(['apiKey'])

    expect(field(lines[1], 'result')).toEqual([])
    expect(field(lines[5], 'result')).toEqual(normalizedLanguages)
    expect(field(lines[6], 'result')).toEqual([])

    const libreSwitch: unknown = field(lines[4], 'result')

    expect(field(libreSwitch, 'languages')).toEqual(normalizedLanguages)
    expect(field(libreSwitch, 'capabilities')).toEqual({
      textTranslation: true,
      languageDetection: true,
      supportedLanguagesDiscovery: true,
      documentTranslation: false,
    })
    expect(field(libreSwitch, 'error')).toBeNull()

    const googleSwitch: unknown = field(lines[10], 'result')

    expect(field(googleSwitch, 'languages')).toEqual(normalizedLanguages)
    expect(field(googleSwitch, 'capabilities')).toEqual({
      textTranslation: true,
      languageDetection: true,
      supportedLanguagesDiscovery: true,
      documentTranslation: false,
    })
    expect(field(lines[12], 'result')).toEqual({
      detectedLanguage: 'fr',
      confidence: 0.95,
    })

    expect(httpLines(lines).map(requestTarget)).toEqual([
      'GET /languages',
      'GET /frontend/settings',
      'GET /language/translate/v2/languages',
      'POST /language/translate/v2/detect',
    ])
  }, bundleTimeoutMs)
})
