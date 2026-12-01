import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import { isAbsolute } from 'node:path'
import {
  announceDataDir,
  announceFakeOrigin,
} from '@tests/parity/oracle/side-channel'
import {
  buildBundle,
  parseLine,
  startBundleRun,
  stringField,
  terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { BundleRun } from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const bundleTimeoutMs: number = 300_000

const versionTranscript: string = `${JSON.stringify({
  t: 'call',
  id: 1,
  channel: 'app:get-version',
  args: null,
})}\n`

describe('oracle side channel lines', () => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('writes the data_dir line to stderr as the first line at start', async () => {
    buildBundle()

    const run: BundleRun = startBundleRun(versionTranscript)

    run.endInput()

    const stdout: string = await run.output
    const stderrLines: string[] = run.stderrText().split('\n').filter(
      (line: string): boolean => line !== '',
    )

    expect(stderrLines.length).toBeGreaterThan(0)

    const first: Record<string, unknown> = parseLine(stderrLines[0] ?? '')

    expect(first['t']).toBe('data_dir')
    expect(isAbsolute(String(first['path']))).toBe(true)
    expect(stdout).not.toContain('data_dir')
    expect(stringField(parseLine(stdout.trim()), 'result')).toBe('0.1.1')
  }, bundleTimeoutMs)

  it('formats the announce lines exactly as the protocol names them', () => {
    const writes: string[] = []
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation(
      (...args: unknown[]): boolean => {
        writes.push(String(args[0]))

        return true
      },
    )

    try {
      announceDataDir('/tmp/oracle-data')
      announceFakeOrigin('http://127.0.0.1:4321')
    } finally {
      spy.mockRestore()
    }

    expect(writes).toEqual([
      '{"t":"data_dir","path":"/tmp/oracle-data"}\n',
      '{"t":"fake_origin","origin":"http://127.0.0.1:4321"}\n',
    ])
  })
})
