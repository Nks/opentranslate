import {
  afterAll, afterEach, describe, expect, it, vi,
} from 'vitest'
import { resetOracle } from '@tests/parity/oracle/entry'
import { resetClock } from '@tests/parity/oracle/clock'
import { field } from '@tests/parity/oracle/protocol'
import {
  addRow,
  booleanField,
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
  setVaultEncryption,
  stringField,
  terminateOracleChildren,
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
const PINNED_ISO: string = '2023-11-14T22:13:20.000Z'
const SECOND_MS: number = 1700000060000
const SECOND_ISO: string = '2023-11-14T22:14:20.000Z'
const FIRST_ID: string = '5f7f0d2a-0000-4000-8000-000000000001'
const SECOND_ID: string = '5f7f0d2a-0000-4000-8000-000000000002'
const FIXTURE_SECRET: string = 'SENSITIVE-FIXTURE-8d2f41aa-73c0-4e15'
const DEBOUNCE_REJECT_APP_TEXT: string = 'Invalid settings update at app.debounceMs: '
const NOT_WIRED: string = 'oracle: not wired yet'
const bundleTimeoutMs: number = 180_000

describe('node oracle storage slice', () => {
  afterEach((): void => {
    resetOracle()
  })

  afterAll((): void => {
    terminateOracleChildren()
    resetClock()
  })

  it('round trips settings through the handlers and dumps the file', async () => {
    resetOracle()

    const fresh = await call(1, 'settings:get', null)

    expect(stringField(fresh, 't')).toBe('result')
    expect(numberField(field(fresh.result, 'app'), 'debounceMs')).toBe(350)

    const updated = await call(2, 'settings:update', {
      app: {
        debounceMs: 600,
      },
    })

    expect(numberField(field(updated.result, 'app'), 'debounceMs')).toBe(600)

    const afterUpdate = await dump(3, 'settings')

    expect(stringField(afterUpdate, 'what')).toBe('settings')
    expect(numberField(field(afterUpdate.data, 'app'), 'debounceMs')).toBe(600)

    const reset = await call(4, 'settings:reset', null)

    expect(numberField(field(reset.result, 'app'), 'debounceMs')).toBe(350)

    const afterReset = await dump(5, 'settings')

    expect(numberField(afterReset.data, 'schemaVersion')).toBe(1)
    expect(numberField(field(afterReset.data, 'app'), 'debounceMs')).toBe(350)
  })

  it('stores secrets in the vault when encryption is available', async () => {
    resetOracle()

    await pinClockAt(PINNED_MS)

    const stored = await call(1, 'secrets:set', {
      providerId: 'libretranslate',
      secret: FIXTURE_SECRET,
    })

    expect(booleanField(stored.result, 'stored')).toBe(true)
    expect(booleanField(stored.result, 'ephemeral')).toBe(false)

    const presence = await call(2, 'secrets:test', {
      providerId: 'libretranslate',
    })

    expect(booleanField(presence.result, 'present')).toBe(true)
    expect(stringField(presence.result, 'lastUpdated')).toBe(PINNED_ISO)

    const fileDump = await dump(3, 'secrets')
    const entry = field(fileDump.data, 'libretranslate')

    expect(stringField(entry, 'lastUpdated')).toBe(PINNED_ISO)
    expect(stringField(entry, 'cipher')).not.toBeNull()
    expect(JSON.stringify(fileDump.data)).not.toContain(FIXTURE_SECRET)
  })

  it('keeps secrets in memory when encryption is unavailable', async () => {
    resetOracle()

    await setVaultEncryption(false)
    await pinClockAt(PINNED_MS)

    const stored = await call(1, 'secrets:set', {
      providerId: 'google',
      secret: FIXTURE_SECRET,
    })

    expect(booleanField(stored.result, 'stored')).toBe(true)
    expect(booleanField(stored.result, 'ephemeral')).toBe(true)

    const presence = await call(2, 'secrets:test', {
      providerId: 'google',
    })

    expect(booleanField(presence.result, 'present')).toBe(true)
    expect(stringField(presence.result, 'lastUpdated')).toBe(PINNED_ISO)

    const fileDump = await dump(3, 'secrets')

    expect(fileDump.data).toBeNull()
  })

  it('records history rows on the pinned clock and pinned ids', async () => {
    resetOracle()

    await pinClockAt(PINNED_MS)
    await pinId(FIRST_ID)

    const first = await addRow(1, 'Hello world', 'Hola mundo')

    expect(stringField(first.result, 'id')).toBe(FIRST_ID)
    expect(stringField(first.result, 'createdAt')).toBe(PINNED_ISO)

    await pinClockAt(SECOND_MS)
    await pinId(SECOND_ID)

    const second = await addRow(2, 'Goodbye', 'Adios')

    expect(stringField(second.result, 'id')).toBe(SECOND_ID)
    expect(stringField(second.result, 'createdAt')).toBe(SECOND_ISO)

    const listed = await call(3, 'history:list', {})
    const listedRows = rows(listed.result)

    expect(listedRows?.length).toBe(2)
    expect(stringField(listedRows?.[0], 'id')).toBe(SECOND_ID)
    expect(stringField(listedRows?.[1], 'id')).toBe(FIRST_ID)

    const searched = await call(4, 'history:search', {
      query: 'hello',
    })
    const searchedRows = rows(searched.result)

    expect(searchedRows?.length).toBe(1)
    expect(stringField(searchedRows?.[0], 'id')).toBe(FIRST_ID)

    const removed = await call(5, 'history:delete', {
      id: FIRST_ID,
    })

    expect(stringField(removed, 't')).toBe('result')
    expect(removed.result).toBeNull()

    const historyDump = await dump(6, 'history')
    const dumpedRows = rows(historyDump.data)

    expect(dumpedRows?.length).toBe(1)
    expect(stringField(dumpedRows?.[0], 'sourceText')).toBe('Goodbye')

    const disabled = await call(7, 'history:toggle', {
      enabled: false,
    })
    const blocked = await addRow(8, 'Suppressed', 'Suprimido')
    const afterDisable = await dump(9, 'settings')

    expect(disabled.result).toBeNull()
    expect(blocked.result).toBeNull()
    expect(booleanField(field(afterDisable.data, 'app'), 'historyEnabled')).toBe(false)

    const enabled = await call(10, 'history:toggle', {
      enabled: true,
    })
    const cleared = await call(11, 'history:clear', null)
    const clearedRows = await call(12, 'history:list', {})

    expect(enabled.result).toBeNull()
    expect(cleared.result).toBeNull()
    expect(rows(clearedRows.result)?.length).toBe(0)
  })

  it('renders a rejected settings update as an error line', async () => {
    resetOracle()

    const rejected = await call(1, 'settings:update', {
      app: {
        debounceMs: 5001,
      },
    })

    expect(stringField(rejected, 't')).toBe('error')
    expect(numberField(rejected, 'id')).toBe(1)
    expect(stringField(rejected, 'category')).toBe('unknown')
    expect(stringField(rejected, 'name')).toBe('Error')
    expect(stringField(rejected, 'app_text')).toBe(DEBOUNCE_REJECT_APP_TEXT)
    expect(stringField(rejected, 'detail')).not.toBeNull()

    const message = stringField(rejected, 'message')

    expect(message?.startsWith(DEBOUNCE_REJECT_APP_TEXT)).toBe(true)
    expect(stringField(rejected, 'rendered')).toBe(`[unknown] Error: ${message}`)

    const untouched = await dump(2, 'settings')

    expect(untouched.data).toBeNull()
  })

  it('answers unwired channels and lines with a not-wired error', async () => {
    resetOracle()

    const providersList = await call(1, 'providers:list', null)

    expect(stringField(providersList, 't')).toBe('error')
    expect(stringField(providersList, 'category')).toBe('unknown')
    expect(stringField(providersList, 'name')).toBe('Error')
    expect(stringField(providersList, 'message')).toBe(NOT_WIRED)
    expect(stringField(providersList, 'app_text')).toBe(NOT_WIRED)
    expect(providersList.detail).toBeNull()
    expect(stringField(providersList, 'rendered')).toBe(`[unknown] Error: ${NOT_WIRED}`)

    const endpointOverride = await send({
      t: 'endpoint_override',
      libretranslate: 'http://127.0.0.1:9',
    })

    expect(stringField(endpointOverride, 't')).toBe('error')
    expect(numberField(endpointOverride, 'id')).toBeNull()
    expect(stringField(endpointOverride, 'message')).toBe(NOT_WIRED)

    const fakeLine = await send({
      t: 'fake',
      routes: [],
    })

    expect(stringField(fakeLine, 'message')).toBe(NOT_WIRED)
  })

  it('answers two protocol lines as a child process', async () => {
    buildBundle()

    const transcript = `${JSON.stringify({
      t: 'call',
      id: 1,
      channel: 'app:get-version',
      args: null,
    })}\n${JSON.stringify({
      t: 'call',
      id: 2,
      channel: 'app:get-platform',
      args: null,
    })}\n`

    const stdout = await runBundle(transcript)
    const lines = stdout.trim().split('\n')

    expect(lines.length).toBe(2)

    const version = parseLine(lines[0] ?? '')
    const platform = parseLine(lines[1] ?? '')

    expect(stringField(version, 't')).toBe('result')
    expect(numberField(version, 'id')).toBe(1)
    expect(stringField(version, 'result')).toBe('0.1.1')
    expect(numberField(platform, 'id')).toBe(2)
    expect(stringField(platform, 'result')).not.toBeNull()
  }, bundleTimeoutMs)
})
