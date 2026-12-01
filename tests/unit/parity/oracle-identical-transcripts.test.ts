import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import { dirname } from 'node:path'
import { field } from '@tests/parity/oracle/protocol'
import { normalizeTranscriptLine } from '@tests/parity/normalize'
import type { TranscriptContext } from '@tests/parity/normalize'
import {
  buildBundle, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  fakeRoute,
  googleFakeRoutes,
  googleSettingsUpdate,
  outputLines,
  PINNED_MS,
  transcriptOf,
  withServiceAccountFile,
} from '@tests/unit/parity/oracle-fake-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const bundleTimeoutMs: number = 600_000
const fakeOriginPrefix: string = 'http://127.0.0.1:'

const translateArgs: JsonLine = {
  text: 'Hi',
  source: {
    mode: 'auto',
  },
  targetLanguage: 'es',
}

const libreDumpRoutes: JsonLine[] = [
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
  fakeRoute('POST /translate', {
    translatedText: 'Hola mundo',
  }),
]

interface NormalizedRun {
  raw: string
  normalized: string
}

function saTranscript(credentialsPath: string): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: PINNED_MS,
    },
    {
      t: 'fake',
      routes: googleFakeRoutes,
    },
    googleSettingsUpdate('service-account', {
      credentialsJsonPath: credentialsPath,
    }),
    {
      t: 'call',
      id: 2,
      channel: 'provider:switch',
      args: {
        providerId: 'google',
      },
    },
    {
      t: 'call',
      id: 3,
      channel: 'translation:translate',
      args: translateArgs,
    },
    {
      t: 'dump',
      id: 4,
      what: 'settings',
    },
  ])
}

function libreDumpTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: PINNED_MS,
    },
    {
      t: 'fake',
      routes: libreDumpRoutes,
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
      args: translateArgs,
    },
    {
      t: 'dump',
      id: 3,
      what: 'settings',
    },
  ])
}

function fakeOriginFrom(lines: JsonLine[]): string {
  const dumpLine: JsonLine | undefined = lines.find(
    (entry: JsonLine): boolean => stringField(entry, 't') === 'dump',
  )
  const settings: unknown = field(dumpLine ?? {}, 'data')
  const providers: unknown = field(field(settings, 'providers'), 'libretranslate')
  const endpoint: string | null = stringField(providers, 'endpoint')

  if (!endpoint?.startsWith(fakeOriginPrefix)) {
    throw new Error(`no fake origin found in the settings dump: ${JSON.stringify(endpoint)}`)
  }

  return endpoint
}

function normalizeRun(stdout: string, runDataDir: string): NormalizedRun {
  const lines: JsonLine[] = outputLines(stdout)
  const context: TranscriptContext = {
    fakeOrigin: fakeOriginFrom(lines),
    dataDir: runDataDir,
  }

  return {
    raw: stdout,
    normalized: lines
      .map((entry: JsonLine): string => normalizeTranscriptLine(JSON.stringify(entry), context))
      .join('\n'),
  }
}

async function runSaNormalized(): Promise<NormalizedRun> {
  return withServiceAccountFile(async (credentialsPath: string): Promise<NormalizedRun> => {
    const raw: string = await runBundle(saTranscript(credentialsPath))

    return normalizeRun(raw, dirname(credentialsPath))
  })
}

async function runLibreNormalized(): Promise<NormalizedRun> {
  return normalizeRun(await runBundle(libreDumpTranscript()), '')
}

describe('oracle run-to-run transcript equality after normalization', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('keeps the service-account transcript byte-identical across two fresh runs', async (): Promise<void> => {
    buildBundle()

    const first: NormalizedRun = await runSaNormalized()
    const second: NormalizedRun = await runSaNormalized()

    expect(first.normalized).toBe(second.normalized)
    expect(first.raw).not.toBe(second.raw)
    expect(first.normalized).toContain('<fake>')
    expect(first.normalized).toContain('<data>/credentials.json')
    expect(first.normalized).toContain('.<signature>')
  }, bundleTimeoutMs)

  it('keeps the LibreTranslate dump transcript byte-identical across two fresh runs', async (): Promise<void> => {
    buildBundle()

    const first: NormalizedRun = await runLibreNormalized()
    const second: NormalizedRun = await runLibreNormalized()

    expect(first.normalized).toBe(second.normalized)
    expect(first.normalized).toContain('<fake>')
  }, bundleTimeoutMs)
})
