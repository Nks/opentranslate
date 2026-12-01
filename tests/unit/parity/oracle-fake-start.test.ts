import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import {
  mkdtemp, readFile, rm, writeFile,
} from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import {
  applyFakeRoutes, stopFake,
} from '@tests/parity/oracle/fake-client'
import {
  FAKE_PORT_MESSAGE,
  FAKE_SERVER_MISSING_MESSAGE,
} from '@tests/parity/oracle/protocol'
import {
  buildBundle, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  outputLines,
  transcriptOf,
} from '@tests/unit/parity/oracle-fake-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const scratchPrefix: string = 'translator-rn-oracle3b-fakestart-'
const stubPidEnv: string = 'ORACLE_FAKE_STUB_PID_FILE'
const fakeServerEnv: string = 'ORACLE_FAKE_SERVER'
const fakePortTimeoutEnv: string = 'ORACLE_FAKE_PORT_TIMEOUT_MS'
const stubTimeoutMs: string = '2000'
const waitGoneTimeoutMs: number = 5000
const bundleTimeoutMs: number = 300_000

function pidWriteLine(pidFileEnv: string): string {
  return `require('node:fs').writeFileSync(process.env.${pidFileEnv}, String(process.pid))`
}

function keepAliveLines(): string[] {
  return [
    'setInterval(() => undefined, 1000)',
    'process.stdin.resume()',
  ]
}

function silentStubSource(): string {
  return [
    pidWriteLine(stubPidEnv),
    ...keepAliveLines(),
  ].join('\n')
}

function badPortStubSource(): string {
  return [
    pidWriteLine(stubPidEnv),
    'console.log(JSON.stringify({ notPort: true }))',
    ...keepAliveLines(),
  ].join('\n')
}

function sleep(milliseconds: number): Promise<void> {
  return new Promise<void>((resolveDelay: () => void): void => {
    setTimeout(resolveDelay, milliseconds)
  })
}

async function readStubPid(pidFile: string): Promise<number> {
  const deadline: number = Date.now() + waitGoneTimeoutMs

  for (;;) {
    try {
      return Number(await readFile(pidFile, 'utf8'))
    } catch (err: unknown) {
      if (Date.now() > deadline) {
        throw new Error(`fake stub never wrote its pid: ${pidFile}`, {
          cause: err,
        })
      }

      await sleep(25)
    }
  }
}

function processAlive(pid: number): boolean {
  try {
    process.kill(pid, 0)

    return true
  } catch (_err: unknown) {
    return false
  }
}

async function waitProcessGone(pid: number): Promise<boolean> {
  const deadline: number = Date.now() + waitGoneTimeoutMs

  for (;;) {
    if (!processAlive(pid)) {
      return true
    }

    if (Date.now() > deadline) {
      return false
    }

    await sleep(25)
  }
}

async function withStubDir<T>(run: (dir: string) => Promise<T>): Promise<T> {
  const dir: string = await mkdtemp(join(tmpdir(), scratchPrefix))

  try {
    return await run(dir)
  } finally {
    delete process.env[fakeServerEnv]
    delete process.env[fakePortTimeoutEnv]
    delete process.env[stubPidEnv]
    await rm(dir, {
      force: true,
      recursive: true,
    })
  }
}

describe('oracle fake provider start bounds', (): void => {
  afterAll((): void => {
    stopFake()
    terminateOracleChildren()
  })

  it('bounds the port read and kills a fake child that never prints a port', async (): Promise<void> => {
    await withStubDir(async (dir: string): Promise<void> => {
      const stubPath: string = join(dir, 'silent.cjs')
      const pidFile: string = join(dir, 'silent.pid')

      await writeFile(stubPath, silentStubSource(), 'utf8')
      process.env[fakeServerEnv] = stubPath
      process.env[fakePortTimeoutEnv] = stubTimeoutMs
      process.env[stubPidEnv] = pidFile

      await expect(applyFakeRoutes([])).rejects.toThrow(FAKE_PORT_MESSAGE)

      const pid: number = await readStubPid(pidFile)

      expect(await waitProcessGone(pid)).toBe(true)
    })
  }, 30_000)

  it('kills a fake child whose port line cannot be parsed', async (): Promise<void> => {
    await withStubDir(async (dir: string): Promise<void> => {
      const stubPath: string = join(dir, 'bad-port.cjs')
      const pidFile: string = join(dir, 'bad-port.pid')

      await writeFile(stubPath, badPortStubSource(), 'utf8')
      process.env[fakeServerEnv] = stubPath
      process.env[fakePortTimeoutEnv] = stubTimeoutMs
      process.env[stubPidEnv] = pidFile

      await expect(applyFakeRoutes([])).rejects.toThrow(FAKE_PORT_MESSAGE)

      const pid: number = await readStubPid(pidFile)

      expect(await waitProcessGone(pid)).toBe(true)
    })
  }, 30_000)

  it('answers a missing fake script with the not-found error', async (): Promise<void> => {
    await withStubDir(async (dir: string): Promise<void> => {
      process.env[fakeServerEnv] = join(dir, 'missing.cjs')

      await expect(applyFakeRoutes([])).rejects.toThrow(FAKE_SERVER_MISSING_MESSAGE)
    })
  }, 30_000)

  it('starts the real fake cleanly after the failed attempts', async (): Promise<void> => {
    const written: string[] = []
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation(
      (...args: unknown[]): boolean => {
        written.push(String(args[0]))

        return true
      },
    )

    try {
      const origin: string = await applyFakeRoutes([])

      expect(origin.startsWith('http://127.0.0.1:')).toBe(true)
      expect(written).toContain(
        `${JSON.stringify({
          t: 'fake_origin',
          origin,
        })}\n`,
      )
    } finally {
      spy.mockRestore()
      stopFake()
    }
  }, 30_000)

  it('answers the fake line with the port error instead of hanging or crashing', async (): Promise<void> => {
    buildBundle()

    await withStubDir(async (dir: string): Promise<void> => {
      const stubPath: string = join(dir, 'silent.cjs')

      await writeFile(stubPath, silentStubSource(), 'utf8')

      const transcript: string = transcriptOf([
        {
          t: 'fake',
          routes: [],
        },
      ])

      const lines: JsonLine[] = outputLines(await runBundle(transcript, {
        env: {
          [fakeServerEnv]: stubPath,
          [fakePortTimeoutEnv]: stubTimeoutMs,
          [stubPidEnv]: join(dir, 'bundle-silent.pid'),
        },
      }))

      expect(lines.length).toBe(1)
      expect(stringField(lines[0], 't')).toBe('error')
      expect(stringField(lines[0], 'message')).toBe(FAKE_PORT_MESSAGE)
    })
  }, bundleTimeoutMs)
})
