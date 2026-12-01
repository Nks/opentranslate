import {
  afterEach, describe, expect, it, vi,
} from 'vitest'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { resetOracle } from '@tests/parity/oracle/entry'
import { app } from '@tests/parity/oracle/electron-stub'
import { field } from '@tests/parity/oracle/protocol'
import {
  call,
  control,
  dump,
  numberField,
  pinClockAt,
  queueDialogCancel,
  send,
  stringField,
} from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const INVALID_LINE: string = 'oracle: invalid request line'
const SEED_AFTER_BOOT: string = 'oracle: seed after boot'
const RAW_SETTINGS_TEXT: string = '{ not valid json, verbatim trap'

function legacySettingsText(activeProvider: unknown): string {
  return JSON.stringify({
    schemaVersion: 1,
    app: {
      launchAtStartup: false,
      theme: 'dark',
      defaultTargetLanguage: null,
      debounceMs: 350,
      historyEnabled: true,
      historyRetentionMode: 'forever',
      showTray: true,
      closeBehavior: 'ask',
      shortcuts: {
        quickTranslate: 'CommandOrControl+C+C',
        openMain: 'CommandOrControl+Shift+T',
        quickTranslateEnabled: true,
      },
      advanced: {
        requestTimeoutMs: 15000,
      },
      activeProvider,
      targetHistory: [
        'es',
      ],
    },
    providers: {},
  })
}

describe('oracle seed line', () => {
  afterEach((): void => {
    resetOracle()
  })

  it('writes settings.json verbatim into the data directory before boot', async () => {
    resetOracle()

    await control({
      t: 'seed',
      name: 'settings.json',
      text: RAW_SETTINGS_TEXT,
    })

    const written: string = await readFile(
      join(app.getPath('userData'), 'settings.json'),
      'utf8',
    )

    expect(written).toBe(RAW_SETTINGS_TEXT)
  })

  it('writes secrets.json verbatim into the data directory before boot', async () => {
    resetOracle()

    await control({
      t: 'seed',
      name: 'secrets.json',
      text: '{"google":{"cipher":"plain-text-fixture"}}',
    })

    const written: string = await readFile(
      join(app.getPath('userData'), 'secrets.json'),
      'utf8',
    )

    expect(written).toBe('{"google":{"cipher":"plain-text-fixture"}}')
  })

  it('seeds a legacy settings file that boot then migrates on read', async () => {
    resetOracle()

    await control({
      t: 'seed',
      name: 'settings.json',
      text: legacySettingsText('libretranslate'),
    })

    const loaded = await call(1, 'settings:get', null)
    const active: unknown = field(field(loaded.result, 'app'), 'activeProvider')

    expect(stringField(loaded, 't')).toBe('result')
    expect(stringField(active, 'providerId')).toBe('libretranslate')
    expect(stringField(field(active, 'sourceSelection'), 'mode')).toBe('auto')

    const fileDump = await dump(2, 'settings')

    expect(numberField(fileDump.data, 'schemaVersion')).toBe(1)
    expect(stringField(field(fileDump.data, 'app'), 'activeProvider'))
      .toBe('libretranslate')
  })

  it('stays allowed after non-boot control lines', async () => {
    resetOracle()

    await pinClockAt(1700000000000)
    await queueDialogCancel()

    await control({
      t: 'seed',
      name: 'settings.json',
      text: legacySettingsText('google'),
    })

    const loaded = await call(1, 'settings:get', null)

    expect(stringField(field(field(loaded.result, 'app'), 'activeProvider'), 'providerId'))
      .toBe('google')
    expect(stringField(field(loaded.result, 'app'), 'theme')).toBe('dark')
  })

  it('answers an unknown file name with the invalid-request-line error', async () => {
    resetOracle()

    const rejected = await send({
      t: 'seed',
      id: 9,
      name: 'history.db',
      text: 'x',
    })

    expect(stringField(rejected, 't')).toBe('error')
    expect(numberField(rejected, 'id')).toBe(9)
    expect(stringField(rejected, 'message')).toBe(INVALID_LINE)
    expect(stringField(rejected, 'rendered')).toBe(`[unknown] Error: ${INVALID_LINE}`)
  })

  it('answers a non-string name or text with the invalid-request-line error', async () => {
    resetOracle()

    const missingText = await send({
      t: 'seed',
      id: 10,
      name: 'settings.json',
    })

    expect(stringField(missingText, 'message')).toBe(INVALID_LINE)

    const numericText = await send({
      t: 'seed',
      id: 11,
      name: 'secrets.json',
      text: 42,
    })

    expect(stringField(numericText, 'message')).toBe(INVALID_LINE)

    const numericName = await send({
      t: 'seed',
      id: 12,
      name: [],
      text: 'x',
    })

    expect(stringField(numericName, 'message')).toBe(INVALID_LINE)
  })

  it('answers a seed after boot with the seed-after-boot error', async () => {
    resetOracle()

    const booted = await call(1, 'app:get-version', null)

    expect(stringField(booted, 't')).toBe('result')

    const late = await send({
      t: 'seed',
      id: 2,
      name: 'settings.json',
      text: 'too-late',
    })

    expect(stringField(late, 't')).toBe('error')
    expect(numberField(late, 'id')).toBe(2)
    expect(stringField(late, 'message')).toBe(SEED_AFTER_BOOT)
    expect(stringField(late, 'app_text')).toBe(SEED_AFTER_BOOT)
    expect(stringField(late, 'rendered')).toBe(`[unknown] Error: ${SEED_AFTER_BOOT}`)
  })

  it('rejects a seed after a start line has booted the oracle', async () => {
    resetOracle()

    await control({
      t: 'start',
      id: 1,
      channel: 'app:get-version',
      args: null,
    })

    const late = await send({
      t: 'seed',
      id: 2,
      name: 'settings.json',
      text: 'too-late',
    })

    expect(stringField(late, 'message')).toBe(SEED_AFTER_BOOT)

    const drained = await send({
      t: 'wait',
      id: 1,
    })

    expect(stringField(drained, 't')).toBe('result')
    expect(stringField(drained, 'result')).toBe('0.1.1')
  })
})
