import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import {
  buildBundle,
  numberField,
  parseLine,
  runBundle,
  stringField,
  terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const NO_CLOCK: string = 'oracle: no pinned clock'
const ALT_REJECTED: string = 'Primary modifier "alt" is not supported'
const bundleTimeoutMs: number = 180_000

function transcriptOf(requests: JsonLine[]): string {
  return `${requests.map((entry: JsonLine): string => JSON.stringify(entry)).join('\n')}\n`
}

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

function shortcutLine(
  id: number,
  accelerator: string,
  enabled: boolean,
  platform: string,
): JsonLine {
  return {
    t: 'shortcut',
    id,
    accelerator,
    enabled,
    platform,
  }
}

function chordPair(id: number, clockMs: number, meta: boolean, ctrl: boolean): JsonLine[] {
  return [
    {
      t: 'clock',
      ms: clockMs,
    },
    keyLine(id, 'C', meta, ctrl),
    {
      t: 'clock',
      ms: clockMs + 200,
    },
    keyLine(id + 1, 'C', meta, ctrl),
  ]
}

function doubleChordTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: 1000,
    },
    shortcutLine(1, 'Cmd+C+C', true, 'darwin'),
    {
      t: 'clipboard',
      text: 'Hola mundo',
    },
    ...chordPair(2, 1000, true, false),
    {
      t: 'settle',
    },
  ])
}

function trayTranscript(): string {
  return transcriptOf([
    {
      t: 'clipboard',
      text: 'Bonjour le monde',
    },
    {
      t: 'tray_quick_translate',
    },
    {
      t: 'settle',
    },
  ])
}

function singleChordTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: 1000,
    },
    shortcutLine(1, 'Cmd+C', true, 'darwin'),
    {
      t: 'clipboard',
      text: 'Salut',
    },
    keyLine(2, 'C', true, false),
    {
      t: 'settle',
    },
  ])
}

function sameMillisecondTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: 1000,
    },
    shortcutLine(1, 'Cmd+C+C', true, 'darwin'),
    {
      t: 'clipboard',
      text: 'Hola',
    },
    keyLine(2, 'C', true, false),
    keyLine(3, 'C', true, false),
    {
      t: 'settle',
    },
  ])
}

function rejectedShortcutTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: 1000,
    },
    shortcutLine(1, 'Cmd+C+C', true, 'darwin'),
    {
      t: 'clipboard',
      text: 'Hola mundo',
    },
    ...chordPair(2, 1000, true, false),
    {
      t: 'settle',
    },
    shortcutLine(4, 'Alt+Shift+C+C', true, 'darwin'),
    ...chordPair(5, 2000, true, false),
    {
      t: 'settle',
    },
  ])
}

function noPinnedClockTranscript(): string {
  return transcriptOf([
    shortcutLine(1, 'Cmd+C+C', true, 'darwin'),
    keyLine(2, 'C', true, false),
    {
      t: 'settle',
    },
  ])
}

function platformTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: 1000,
    },
    shortcutLine(1, 'CommandOrControl+C+C', true, 'darwin'),
    {
      t: 'clipboard',
      text: 'Hola',
    },
    ...chordPair(2, 1000, true, false),
    {
      t: 'settle',
    },
    shortcutLine(4, 'CommandOrControl+C+C', false, 'darwin'),
    shortcutLine(5, 'CommandOrControl+C+C', true, 'linux'),
    ...chordPair(6, 2000, false, true),
    {
      t: 'settle',
    },
    ...chordPair(8, 3000, true, false),
    {
      t: 'settle',
    },
  ])
}

function stdoutLines(stdout: string): JsonLine[] {
  return stdout.trim().split('\n').map((line: string): JsonLine => parseLine(line))
}

describe('oracle quick-translate bundle transcript', () => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('writes the event line before the settle answer', async () => {
    buildBundle()

    const lines: JsonLine[] = stdoutLines(await runBundle(doubleChordTranscript()))

    expect(lines.length).toBe(2)
    expect(stringField(lines[0] ?? {}, 't')).toBe('event')
    expect(stringField(lines[0] ?? {}, 'name')).toBe('quick_translate_text')
    expect(stringField(lines[0] ?? {}, 'text')).toBe('Hola mundo')
    expect(stringField(lines[1] ?? {}, 't')).toBe('settled')
    expect(numberField(lines[1] ?? {}, 'events')).toBe(1)
  }, bundleTimeoutMs)

  it('the tray entry reads without a clock or shortcut', async () => {
    buildBundle()

    const lines: JsonLine[] = stdoutLines(await runBundle(trayTranscript()))

    expect(lines.length).toBe(2)
    expect(stringField(lines[0] ?? {}, 't')).toBe('event')
    expect(stringField(lines[0] ?? {}, 'text')).toBe('Bonjour le monde')
    expect(numberField(lines[1] ?? {}, 'events')).toBe(1)
  }, bundleTimeoutMs)

  it('a single chord fires on one press', async () => {
    buildBundle()

    const lines: JsonLine[] = stdoutLines(await runBundle(singleChordTranscript()))

    expect(lines.length).toBe(2)
    expect(stringField(lines[0] ?? {}, 'text')).toBe('Salut')
    expect(numberField(lines[1] ?? {}, 'events')).toBe(1)
  }, bundleTimeoutMs)

  it('a second press in the same millisecond does not fire', async () => {
    buildBundle()

    const lines: JsonLine[] = stdoutLines(await runBundle(sameMillisecondTranscript()))

    expect(lines.length).toBe(1)
    expect(numberField(lines[0] ?? {}, 'events')).toBe(0)
  }, bundleTimeoutMs)

  it('a rejected shortcut answers the registrar reason and keeps the previous', async () => {
    buildBundle()

    const lines: JsonLine[] = stdoutLines(await runBundle(rejectedShortcutTranscript()))

    expect(lines.length).toBe(5)
    expect(stringField(lines[0] ?? {}, 'text')).toBe('Hola mundo')
    expect(numberField(lines[1] ?? {}, 'events')).toBe(1)
    expect(stringField(lines[2] ?? {}, 't')).toBe('error')
    expect(stringField(lines[2] ?? {}, 'rendered') ?? '').toContain(ALT_REJECTED)
    expect(stringField(lines[3] ?? {}, 'text')).toBe('Hola mundo')
    expect(numberField(lines[4] ?? {}, 'events')).toBe(2)
  }, bundleTimeoutMs)

  it('a key with no pinned clock answers the clock error', async () => {
    buildBundle()

    const lines: JsonLine[] = stdoutLines(await runBundle(noPinnedClockTranscript()))

    expect(lines.length).toBe(2)
    expect(stringField(lines[0] ?? {}, 't')).toBe('error')
    expect(stringField(lines[0] ?? {}, 'rendered') ?? '').toContain(NO_CLOCK)
    expect(numberField(lines[1] ?? {}, 'events')).toBe(0)
  }, bundleTimeoutMs)

  it('CommandOrControl resolves meta on darwin and ctrl on linux', async () => {
    buildBundle()

    const lines: JsonLine[] = stdoutLines(await runBundle(platformTranscript()))

    expect(lines.length).toBe(5)
    expect(stringField(lines[0] ?? {}, 't')).toBe('event')
    expect(stringField(lines[0] ?? {}, 'text')).toBe('Hola')
    expect(numberField(lines[1] ?? {}, 'events')).toBe(1)
    expect(stringField(lines[2] ?? {}, 't')).toBe('event')
    expect(stringField(lines[2] ?? {}, 'text')).toBe('Hola')
    expect(numberField(lines[3] ?? {}, 'events')).toBe(2)
    expect(stringField(lines[4] ?? {}, 't')).toBe('settled')
    expect(numberField(lines[4] ?? {}, 'events')).toBe(2)
  }, bundleTimeoutMs)
})
