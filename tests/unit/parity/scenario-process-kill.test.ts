import { spawn } from 'node:child_process'
import type { ChildProcess } from 'node:child_process'
import {
  describe, expect, it, vi,
} from 'vitest'
import { terminateChild } from '@tests/parity/scenario-runner/process-kill.ts'
import type {
  KillableChild,
} from '@tests/parity/scenario-runner/process-kill.ts'

class StubbornChild implements KillableChild {
  readonly pid: number | undefined = 4_242_424
  readonly exitCode: number | null = null
  readonly signalCode: string | null = null
  readonly signals: NodeJS.Signals[] = []

  kill(signal?: NodeJS.Signals): boolean {
    if (signal !== undefined) {
      this.signals.push(signal)
    }

    return true
  }

  once(_event: 'exit', _listener: () => void): unknown {
    return this
  }
}

function spawnNode(script: string): ChildProcess {
  return spawn(process.execPath, [
    '-e', script,
  ], {
    stdio: ['ignore', 'pipe', 'ignore'],
  })
}

function waitForReady(child: ChildProcess): Promise<void> {
  return new Promise<void>((done: () => void, reject: (err: Error) => void): void => {
    const output = child.stdout

    if (output === null) {
      reject(new Error('child stdout is not piped'))

      return
    }

    output.setEncoding('utf8')
    output.once('data', (chunk: string): void => {
      if (chunk.includes('ready')) {
        done()
      } else {
        reject(new Error(`unexpected first output: ${chunk}`))
      }
    })
    child.once('error', (err: Error): void => {
      reject(err)
    })
  })
}

function waitForExit(child: ChildProcess): Promise<void> {
  return new Promise<void>((done: () => void): void => {
    child.once('exit', (): void => {
      done()
    })
  })
}

interface StderrCapture {
  text: () => string
  restore: () => void
}

function captureStderr(): StderrCapture {
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation(
    (chunk: unknown): boolean => String(chunk).length > 0,
  )

  return {
    text: (): string => spy.mock.calls.map((call: unknown[]): string => String(call[0])).join(''),
    restore: (): void => {
      spy.mockRestore()
    },
  }
}

describe('child termination', () => {
  it('stops a child on SIGTERM without escalating', async () => {
    const child: ChildProcess = spawnNode(
      'process.on("SIGTERM", () => process.exit(0)); process.stdout.write("ready\\n"); setInterval(() => {}, 1000)',
    )

    await waitForReady(child)
    await terminateChild(child, 5_000, 5_000)

    expect(child.exitCode).toBe(0)
    expect(child.signalCode).toBeNull()
  })

  it('escalates to SIGKILL when the child ignores SIGTERM', async () => {
    const child: ChildProcess = spawnNode(
      'process.on("SIGTERM", () => {}); process.stdout.write("ready\\n"); setInterval(() => {}, 1000)',
    )
    const capture = captureStderr()

    try {
      await waitForReady(child)
      await terminateChild(child, 300, 5_000)

      expect(child.signalCode).toBe('SIGKILL')
      expect(capture.text()).toContain('escalating to SIGKILL')
    } finally {
      capture.restore()
    }
  })

  it('returns immediately for a child that already exited', async () => {
    const child: ChildProcess = spawnNode('process.exit(3)')

    await waitForExit(child)
    await terminateChild(child, 5_000, 5_000)

    expect(child.exitCode).toBe(3)
  })

  it('throws when the child survives SIGTERM and SIGKILL', async () => {
    const stubborn: StubbornChild = new StubbornChild()
    const capture = captureStderr()

    try {
      await expect(terminateChild(stubborn, 30, 30)).rejects.toThrow(
        'survived SIGTERM and SIGKILL',
      )
      expect(capture.text()).toContain('escalating to SIGKILL')
    } finally {
      capture.restore()
    }

    expect(stubborn.signals).toEqual(['SIGTERM', 'SIGKILL'])
  })
})
