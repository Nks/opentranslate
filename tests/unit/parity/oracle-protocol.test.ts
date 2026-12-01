import {
  afterAll, afterEach, describe, expect, it, vi,
} from 'vitest'
import { existsSync } from 'node:fs'
import { writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { resetOracle } from '@tests/parity/oracle/entry'
import { resetClock } from '@tests/parity/oracle/clock'
import { app } from '@tests/parity/oracle/electron-stub'
import { field } from '@tests/parity/oracle/protocol'
import {
  instrumentVaultSecretReads, vaultReadEffectLine,
} from '@tests/parity/oracle/vault-effects'
import type {
  PresenceResult, SecretsVault, SetResult,
} from '@electron/services/secrets/vault'
import { SETTINGS_FILE } from '@electron/services/settings/store'
import {
  call,
  dump,
  numberField,
  parseLine,
  pinClockAt,
  queueDialogCancel,
  queueDialogPath,
  stringField,
} from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const RealDate: DateConstructor = Date
const PINNED_MS: number = 1700000000000
const PINNED_ISO: string = '2023-11-14T22:13:20.000Z'
const HISTORY_DB_FILE: string = 'history.db'

describe('oracle protocol fixes', () => {
  afterEach((): void => {
    resetOracle()
  })

  afterAll((): void => {
    resetClock()
  })

  it('returns a queued dialog path to the settings pick-file caller', async () => {
    resetOracle()

    await queueDialogPath('/abs/picked.json')

    const picked = await call(1, 'settings:pick-file', {})

    expect(stringField(picked, 't')).toBe('result')
    expect(stringField(picked.result, 'filePath')).toBe('/abs/picked.json')
  })

  it('returns no path when the queued dialog cancels', async () => {
    resetOracle()

    await queueDialogCancel()

    const picked = await call(1, 'settings:pick-file', {})

    expect(stringField(picked, 't')).toBe('result')
    expect(field(picked.result, 'filePath')).toBeNull()
  })

  it('answers an empty dialog queue as a cancel', async () => {
    resetOracle()

    const picked = await call(1, 'settings:pick-file', {})

    expect(stringField(picked, 't')).toBe('result')
    expect(field(picked.result, 'filePath')).toBeNull()
  })

  it('renders a corrupt settings file dump as a SyntaxError error line', async () => {
    resetOracle()

    await call(1, 'settings:update', {
      app: {
        debounceMs: 600,
      },
    })
    await writeFile(join(app.getPath('userData'), SETTINGS_FILE), '{ broken', 'utf8')

    const failed = await dump(2, 'settings')

    expect(stringField(failed, 't')).toBe('error')
    expect(numberField(failed, 'id')).toBe(2)
    expect(stringField(failed, 'category')).toBe('unknown')
    expect(stringField(failed, 'name')).toBe('SyntaxError')

    const message = stringField(failed, 'message')

    expect(message).not.toBeNull()
    expect(stringField(failed, 'rendered')).toBe(`[unknown] SyntaxError: ${message}`)
  })

  it('renders a corrupt history database dump as a SqliteError error line', async () => {
    resetOracle()

    await writeFile(join(app.getPath('userData'), HISTORY_DB_FILE), 'not a database', 'utf8')

    const failed = await dump(1, 'history')

    expect(stringField(failed, 't')).toBe('error')
    expect(numberField(failed, 'id')).toBe(1)
    expect(stringField(failed, 'category')).toBe('unknown')
    expect(stringField(failed, 'name')).toBe('SqliteError')

    const message = stringField(failed, 'message')

    expect(message).not.toBeNull()
    expect(stringField(failed, 'rendered')).toBe(`[unknown] SqliteError: ${message}`)
  })

  it('pins only the zero-argument Date form', async () => {
    resetOracle()

    await pinClockAt(PINNED_MS)

    expect(new Date().toISOString()).toBe(PINNED_ISO)
    expect(Date.now()).toBe(PINNED_MS)
    expect(new Date(1234567890123).getTime()).toBe(1234567890123)
    expect(new Date('2020-06-01T00:00:00.000Z').getTime())
      .toBe(new RealDate('2020-06-01T00:00:00.000Z').getTime())
    expect(new Date(new RealDate(987654321)).getTime()).toBe(987654321)
    expect(new Date(2024, 4).getTime()).toBe(new RealDate(2024, 4).getTime())
    expect(new Date(2024, 4, 17).getTime()).toBe(new RealDate(2024, 4, 17).getTime())
    expect(new Date(2024, 4, 17, 10).getTime()).toBe(new RealDate(2024, 4, 17, 10).getTime())
    expect(new Date(2024, 4, 17, 10, 30).getTime())
      .toBe(new RealDate(2024, 4, 17, 10, 30).getTime())
    expect(new Date(2024, 4, 17, 10, 30, 15).getTime())
      .toBe(new RealDate(2024, 4, 17, 10, 30, 15).getTime())
    expect(new Date(2024, 4, 17, 10, 30, 15, 250).getTime())
      .toBe(new RealDate(2024, 4, 17, 10, 30, 15, 250).getTime())
    expect(Date.parse('2020-06-01T00:00:00.000Z'))
      .toBe(new RealDate('2020-06-01T00:00:00.000Z').getTime())
  })

  it('emits a vault_read effect line before a wrapped secret read completes', async () => {
    const observed: string[] = []
    const fakeVault: SecretsVault = {
      set: async (): Promise<SetResult> => ({
        stored: true,
        ephemeral: false,
      }),
      test: async (): Promise<PresenceResult> => ({
        present: false,
        lastUpdated: null,
      }),
      delete: async (): Promise<void> => undefined,
      getMainOnly: async (providerId: string): Promise<string | null> => {
        observed.push(`read:${providerId}`)

        return 'fixture-secret'
      },
    }

    const instrumented: SecretsVault = instrumentVaultSecretReads(
      fakeVault,
      (providerId: string): void => {
        observed.push(`report:${providerId}`)
      },
    )

    const secret: string | null = await instrumented.getMainOnly('libretranslate')

    expect(secret).toBe('fixture-secret')
    expect(observed).toEqual([
      'report:libretranslate',
      'read:libretranslate',
    ])

    const effect = parseLine(vaultReadEffectLine(7, 'libretranslate'))

    expect(stringField(effect, 't')).toBe('vault_read')
    expect(numberField(effect, 'id')).toBe(7)
    expect(stringField(effect, 'provider_id')).toBe('libretranslate')
    expect(stringField(effect, 'field')).toBe('apiKey')
  })

  it('removes the boot userData directory when the oracle resets', async () => {
    resetOracle()

    await dump(1, 'settings')

    const bootDir: string = app.getPath('userData')

    expect(existsSync(bootDir)).toBe(true)

    resetOracle()

    expect(existsSync(bootDir)).toBe(false)
  })
})
