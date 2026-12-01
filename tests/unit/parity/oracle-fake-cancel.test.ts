import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import { field } from '@tests/parity/oracle/protocol'
import {
  buildBundle, rows, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  delayedRoute,
  fakeRoute,
  lineShapes,
  outputLines,
  PINNED_MS,
  transcriptOf,
} from '@tests/unit/parity/oracle-fake-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const bundleTimeoutMs: number = 300_000
const translateDelayMs: number = 150
const overlapRuns: number = 20

const cancelRoutes: JsonLine[] = [
  fakeRoute('GET /languages', [
    {
      code: 'en',
      name: 'English',
    },
  ]),
  fakeRoute('GET /frontend/settings', {
    filesTranslation: false,
    supportedFilesFormat: [],
  }),
  delayedRoute('POST /translate', {
    translatedText: 'Hola mundo',
  }, translateDelayMs),
]

function translateArgs(text: string): JsonLine {
  return {
    text,
    source: {
      mode: 'auto',
    },
    targetLanguage: 'es',
  }
}

function cancelTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: PINNED_MS,
    },
    {
      t: 'fake',
      routes: cancelRoutes,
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
      t: 'start',
      id: 2,
      channel: 'translation:translate',
      args: translateArgs('Hello world'),
    },
    {
      t: 'call',
      id: 3,
      channel: 'translation:cancel',
      args: null,
    },
    {
      t: 'wait',
      id: 2,
    },
    {
      t: 'call',
      id: 4,
      channel: 'translation:translate',
      args: translateArgs('Again'),
    },
  ])
}

describe('oracle translation cancel through the fake provider', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('answers cancel while the provider request still completes', async (): Promise<void> => {
    buildBundle()

    for (let runIndex: number = 0; runIndex < overlapRuns; runIndex += 1) {
      const lines: JsonLine[] = outputLines(await runBundle(cancelTranscript()))

      expect(lineShapes(lines)).toEqual([
        'http:1',
        'http:1',
        'result:1',
        'result:3',
        'vault_read:2',
        'http:2',
        'result:2',
        'vault_read:4',
        'http:4',
        'result:4',
      ])

      expect(field(lines[3], 'result')).toBeNull()
      expect(field(lines[6], 'result')).toBeNull()
      expect(field(lines[9], 'result')).toEqual({
        translatedText: 'Hola mundo',
        provider: 'libretranslate',
      })

      const cancelledRequest: JsonLine = lines[5] ?? {}

      expect([stringField(cancelledRequest, 'method'), stringField(cancelledRequest, 'path')])
        .toEqual(['POST', '/translate'])
      expect(rows(field(cancelledRequest, 'body_form'))).toEqual([
        'q=Hello world',
        'source=auto',
        'target=es',
        'format=text',
      ])
      expect(rows(field(lines[8], 'body_form'))).toEqual([
        'q=Again',
        'source=auto',
        'target=es',
        'format=text',
      ])
    }
  }, bundleTimeoutMs)
})
