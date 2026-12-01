import {
  afterAll, afterEach, describe, expect, it, vi,
} from 'vitest'
import { resetOracle } from '@tests/parity/oracle/entry'
import { resetClock } from '@tests/parity/oracle/clock'
import {
  control,
  numberField,
  pinClockAt,
  send,
  stringField,
  terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

vi.mock('node:crypto', async (importOriginal) => {
  const realCrypto = await importOriginal<Record<string, unknown>>()
  const oracleIds = await import('@tests/parity/oracle/ids')

  return {
    ...realCrypto,
    randomUUID: oracleIds.randomUUID,
  }
})

const INVALID: string = 'oracle: invalid request line'

function keyLine(id: number, key: string, meta: boolean, ctrl: boolean): JsonLine {
  return {
    t: 'key',
    id,
    key,
    meta,
    ctrl,
    alt: false,
    shift: false,
  }
}

async function controlKey(id: number, key: string, meta: boolean, ctrl: boolean): Promise<void> {
  return control(keyLine(id, key, meta, ctrl))
}

async function applyDisabledShortcut(id: number): Promise<void> {
  return control({
    t: 'shortcut',
    id,
    accelerator: 'Cmd+C+C',
    enabled: false,
    platform: 'darwin',
  })
}

async function tray(): Promise<void> {
  return control({
    t: 'tray_quick_translate',
  })
}

async function settle(): Promise<JsonLine> {
  return send({
    t: 'settle',
  })
}

describe('oracle quick-translate lines', () => {
  afterEach((): void => {
    resetOracle()
  })

  afterAll((): void => {
    terminateOracleChildren()
    resetClock()
  })

  it('settles with zero events when idle', async () => {
    const settled = await settle()

    expect(stringField(settled, 't')).toBe('settled')
    expect(numberField(settled, 'events')).toBe(0)
  })

  it('tray reads the clipboard at once and settles with the event count', async () => {
    await control({
      t: 'clipboard',
      text: 'Bonjour le monde',
    })
    await tray()

    const settled = await settle()

    expect(numberField(settled, 'events')).toBe(1)
  })

  it('a failed clipboard read emits nothing', async () => {
    await control({
      t: 'clipboard',
      text: 'Bonjour',
    })
    await control({
      t: 'clipboard',
      fail: true,
    })
    await tray()

    const settled = await settle()

    expect(numberField(settled, 'events')).toBe(0)
  })

  it('a whitespace-only clipboard emits nothing', async () => {
    await control({
      t: 'clipboard',
      text: ' \n\t ',
    })
    await tray()

    const settled = await settle()

    expect(numberField(settled, 'events')).toBe(0)
  })

  it('a disabled shortcut answers nothing and ignores keys', async () => {
    await applyDisabledShortcut(1)
    await pinClockAt(1000)
    await controlKey(2, 'C', true, false)
    await controlKey(3, 'C', true, false)

    const settled = await settle()

    expect(numberField(settled, 'events')).toBe(0)
  })

  it('malformed shortcut clipboard and key lines answer invalid', async () => {
    const withoutAccelerator = await send({
      t: 'shortcut',
      id: 1,
      enabled: true,
    })
    const withoutEnabled = await send({
      t: 'shortcut',
      id: 2,
      accelerator: 'Cmd+C+C',
    })
    const badPlatform = await send({
      t: 'shortcut',
      id: 3,
      accelerator: 'Cmd+C+C',
      enabled: true,
      platform: 'plan9',
    })
    const clipboardWithoutFields = await send({
      t: 'clipboard',
    })
    const clipboardBothFields = await send({
      t: 'clipboard',
      text: 'Hola',
      fail: true,
    })
    const keyWithoutName = await send({
      t: 'key',
      id: 4,
      meta: true,
    })
    const keyWithBadModifier = await send({
      t: 'key',
      id: 5,
      key: 'C',
      meta: 'yes',
    })

    expect(stringField(withoutAccelerator, 'rendered') ?? '').toContain(INVALID)
    expect(stringField(withoutEnabled, 'rendered') ?? '').toContain(INVALID)
    expect(stringField(badPlatform, 'rendered') ?? '').toContain(INVALID)
    expect(stringField(clipboardWithoutFields, 'rendered') ?? '').toContain(INVALID)
    expect(stringField(clipboardBothFields, 'rendered') ?? '').toContain(INVALID)
    expect(stringField(keyWithoutName, 'rendered') ?? '').toContain(INVALID)
    expect(stringField(keyWithBadModifier, 'rendered') ?? '').toContain(INVALID)
  })

  it('a key with no registered shortcut answers nothing', async () => {
    await pinClockAt(1000)
    await controlKey(1, 'C', true, false)

    const settled = await settle()

    expect(numberField(settled, 'events')).toBe(0)
  })

  it('reset clears the clipboard and the event count', async () => {
    await control({
      t: 'clipboard',
      text: 'Hola',
    })
    await tray()

    const beforeReset = await settle()

    expect(numberField(beforeReset, 'events')).toBe(1)

    resetOracle()

    await tray()

    const afterReset = await settle()

    expect(numberField(afterReset, 'events')).toBe(0)
  })
})
