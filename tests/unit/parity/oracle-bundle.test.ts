import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import {
  mkdtemp, readdir, rm,
} from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import {
  buildBundle,
  numberField,
  parseLine,
  rows,
  runBundle,
  startBundleRun,
  stringField,
  terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type {
  BundleRun,
  JsonLine,
} from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const PINNED_MS: number = 1700000000000
const PINNED_ISO: string = '2023-11-14T22:13:20.000Z'
const SECOND_MS: number = 1700000060000
const SECOND_ISO: string = '2023-11-14T22:14:20.000Z'
const FIRST_ID: string = '5f7f0d2a-0000-4000-8000-000000000001'
const SECOND_ID: string = '5f7f0d2a-0000-4000-8000-000000000002'
const USERDATA_DIR_PREFIX: string = 'translator-rn-oracle-userdata-'
const TMP_ROOT_PREFIX: string = 'translator-rn-oracle-tmproot-'
const bundleTimeoutMs: number = 180_000
const dirWaitTimeoutMs: number = 15_000

function historyAddArgs(sourceText: string, translatedText: string): JsonLine {
  return {
    sourceText,
    translatedText,
    sourceLanguageCode: 'en',
    targetLanguageCode: 'es',
    provider: 'libretranslate',
  }
}

function transcriptOf(requests: JsonLine[]): string {
  return `${requests.map((entry: JsonLine): string => JSON.stringify(entry)).join('\n')}\n`
}

function settingsGetTranscript(): string {
  return transcriptOf([{
    t: 'call',
    id: 1,
    channel: 'settings:get',
    args: null,
  }])
}

function delay(ms: number): Promise<void> {
  return new Promise<void>((resolveDelay): void => {
    setTimeout(resolveDelay, ms)
  })
}

async function listUserDataDirs(root: string): Promise<string[]> {
  const names: string[] = await readdir(root)

  return names.filter((name: string): boolean => name.startsWith(USERDATA_DIR_PREFIX))
}

async function waitForUserDataDirs(root: string): Promise<string[]> {
  const deadline: number = Date.now() + dirWaitTimeoutMs

  for (;;) {
    const found: string[] = await listUserDataDirs(root)

    if (found.length > 0 || Date.now() > deadline) {
      return found
    }

    await delay(50)
  }
}

describe('oracle bundle child process', () => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('applies clock and uuid lines in transcript order inside one stdin chunk', async () => {
    buildBundle()

    const transcript: string = transcriptOf([
      {
        t: 'clock',
        ms: PINNED_MS,
      },
      {
        t: 'uuid',
        value: FIRST_ID,
      },
      {
        t: 'call',
        id: 1,
        channel: 'history:add',
        args: historyAddArgs('Hello world', 'Hola mundo'),
      },
      {
        t: 'clock',
        ms: SECOND_MS,
      },
      {
        t: 'uuid',
        value: SECOND_ID,
      },
      {
        t: 'call',
        id: 2,
        channel: 'history:add',
        args: historyAddArgs('Goodbye', 'Adios'),
      },
      {
        t: 'dump',
        id: 3,
        what: 'history',
      },
    ])

    const stdout: string = await runBundle(transcript)
    const lines: string[] = stdout.trim().split('\n')

    expect(lines.length).toBe(3)

    const first = parseLine(lines[0] ?? '')
    const second = parseLine(lines[1] ?? '')
    const listing = parseLine(lines[2] ?? '')

    expect(numberField(first, 'id')).toBe(1)
    expect(stringField(first.result, 'id')).toBe(FIRST_ID)
    expect(stringField(first.result, 'createdAt')).toBe(PINNED_ISO)
    expect(numberField(second, 'id')).toBe(2)
    expect(stringField(second.result, 'id')).toBe(SECOND_ID)
    expect(stringField(second.result, 'createdAt')).toBe(SECOND_ISO)
    expect(stringField(listing, 't')).toBe('dump')

    const dumpedRows = rows(listing.data)

    expect(dumpedRows?.length).toBe(2)
    expect(stringField(dumpedRows?.[0], 'createdAt')).toBe(SECOND_ISO)
    expect(stringField(dumpedRows?.[0], 'id')).toBe(SECOND_ID)
    expect(stringField(dumpedRows?.[1], 'createdAt')).toBe(PINNED_ISO)
    expect(stringField(dumpedRows?.[1], 'id')).toBe(FIRST_ID)
  }, bundleTimeoutMs)

  it('removes the boot userData directory when stdin closes', async () => {
    buildBundle()

    const root: string = await mkdtemp(join(tmpdir(), TMP_ROOT_PREFIX))

    try {
      const run: BundleRun = startBundleRun(settingsGetTranscript(), {
        env: {
          ORACLE_TMP_ROOT: root,
        },
      })

      const dirs: string[] = await waitForUserDataDirs(root)

      expect(dirs.length).toBe(1)

      run.endInput()

      const stdout: string = await run.output

      expect(stringField(parseLine(stdout.trim()), 't')).toBe('result')
      expect(await listUserDataDirs(root)).toEqual([])
    } finally {
      await rm(root, {
        recursive: true,
        force: true,
      })
    }
  }, bundleTimeoutMs)

  it('removes the boot userData directory on SIGTERM', async () => {
    buildBundle()

    const root: string = await mkdtemp(join(tmpdir(), TMP_ROOT_PREFIX))

    try {
      const run: BundleRun = startBundleRun(settingsGetTranscript(), {
        env: {
          ORACLE_TMP_ROOT: root,
        },
      })

      await run.firstStdoutLine()

      const dirs: string[] = await waitForUserDataDirs(root)

      expect(dirs.length).toBe(1)

      terminateOracleChildren()

      const stdout: string = await run.output

      expect(stringField(parseLine(stdout.trim()), 't')).toBe('result')
      expect(await listUserDataDirs(root)).toEqual([])
    } finally {
      await rm(root, {
        recursive: true,
        force: true,
      })
    }
  }, bundleTimeoutMs)
})
