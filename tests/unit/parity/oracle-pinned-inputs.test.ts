import {
  afterAll, afterEach, describe, expect, it, vi,
} from 'vitest'
import { resetOracle } from '@tests/parity/oracle/entry'
import { resetClock } from '@tests/parity/oracle/clock'
import {
  addRow,
  buildBundle,
  call,
  dump,
  numberField,
  parseLine,
  pinClockAt,
  pinId,
  rows,
  runBundle,
  send,
  stringField,
  terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type {
  JsonLine,
} from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

vi.mock('node:crypto', async (importOriginal) => {
  const realCrypto = await importOriginal<Record<string, unknown>>()
  const oracleIds = await import('@tests/parity/oracle/ids')

  return {
    ...realCrypto,
    randomUUID: oracleIds.randomUUID,
  }
})

const PINNED_MS: number = 1700000000000
const FIRST_ID: string = '5f7f0d2a-0000-4000-8000-000000000001'
const SECOND_ID: string = '5f7f0d2a-0000-4000-8000-000000000002'
const THIRD_ID: string = '5f7f0d2a-0000-4000-8000-000000000003'
const NO_PINNED_UUID: string = 'oracle: no pinned uuid'
const NO_PINNED_CLOCK: string = 'oracle: no pinned clock'
const VAULT_AFTER_BOOT: string = 'oracle: vault_encrypt_available after boot'
const bundleTimeoutMs: number = 180_000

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

function assertErrorShape(line: JsonLine, id: number | null, message: string): void {
  expect(stringField(line, 't')).toBe('error')
  expect(numberField(line, 'id')).toBe(id)
  expect(stringField(line, 'category')).toBe('unknown')
  expect(stringField(line, 'name')).toBe('Error')
  expect(stringField(line, 'message')).toBe(message)
  expect(stringField(line, 'app_text')).toBe(message)
  expect(line.detail).toBeNull()
  expect(stringField(line, 'rendered')).toBe(`[unknown] Error: ${message}`)
}

describe('oracle pinned input guards', () => {
  afterEach((): void => {
    resetOracle()
  })

  afterAll((): void => {
    terminateOracleChildren()
    resetClock()
  })

  it('answers history:add with no queued uuid as a no-pinned-uuid error', async () => {
    resetOracle()

    await pinClockAt(PINNED_MS)

    const failed = await addRow(1, 'Hello world', 'Hola mundo')

    assertErrorShape(failed, 1, NO_PINNED_UUID)
  })

  it('answers an in-process history:add with no clock line as a no-pinned-clock error', async () => {
    resetOracle()

    await pinId(FIRST_ID)

    const failed = await addRow(1, 'Hello world', 'Hola mundo')

    assertErrorShape(failed, 1, NO_PINNED_CLOCK)
  })

  it('dumps rows added on one pinned clock newest first', async () => {
    resetOracle()

    await pinClockAt(PINNED_MS)
    await pinId(FIRST_ID)
    await pinId(SECOND_ID)
    await pinId(THIRD_ID)

    await addRow(1, 'First row', 'Primera fila')
    await addRow(2, 'Second row', 'Segunda fila')
    await addRow(3, 'Third row', 'Tercera fila')

    const listing = await dump(4, 'history')
    const dumpedRows = rows(listing.data)

    expect(stringField(listing, 't')).toBe('dump')
    expect(dumpedRows?.length).toBe(3)
    expect(stringField(dumpedRows?.[0], 'id')).toBe(THIRD_ID)
    expect(stringField(dumpedRows?.[1], 'id')).toBe(SECOND_ID)
    expect(stringField(dumpedRows?.[2], 'id')).toBe(FIRST_ID)
  })

  it('answers vault_encrypt_available after boot with an after-boot error', async () => {
    resetOracle()

    const version = await call(1, 'app:get-version', null)

    expect(stringField(version, 't')).toBe('result')

    const late = await send({
      t: 'vault_encrypt_available',
      value: false,
    })

    assertErrorShape(late, null, VAULT_AFTER_BOOT)
  })

  it('answers a bundled history:add with no clock line as a no-pinned-clock error', async () => {
    buildBundle()

    const transcript: string = transcriptOf([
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
    ])

    const stdout: string = await runBundle(transcript)
    const lines: string[] = stdout.trim().split('\n')

    expect(lines.length).toBe(1)

    const failed = parseLine(lines[0] ?? '')

    assertErrorShape(failed, 1, NO_PINNED_CLOCK)
  }, bundleTimeoutMs)
})
