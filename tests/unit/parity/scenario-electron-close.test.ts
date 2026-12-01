import {
  describe, expect, it, vi,
} from 'vitest'
import { closeAppBounded } from '@tests/parity/scenario-runner/electron-close.ts'
import type {
  ClosableElectronApp,
} from '@tests/parity/scenario-runner/electron-close.ts'
import type {
  KillableChild,
} from '@tests/parity/scenario-runner/process-kill.ts'

class FakeChild implements KillableChild {
  readonly pid: number | undefined = 42_424
  exitCode: number | null = null
  signalCode: string | null = null
  readonly signals: NodeJS.Signals[] = []
  exitsOnTerm: boolean = true
  private exitListener: (() => void) | null = null

  kill(signal?: NodeJS.Signals): boolean {
    if (signal !== undefined) {
      this.signals.push(signal)
    }

    if (signal === 'SIGTERM' && this.exitsOnTerm) {
      this.exitCode = 0

      if (this.exitListener !== null) {
        this.exitListener()
      }
    }

    return true
  }

  once(_event: 'exit', listener: () => void): unknown {
    this.exitListener = listener

    return this
  }
}

class FakeApp implements ClosableElectronApp {
  closes: number = 0
  hang: boolean = false
  fail: boolean = false
  child: FakeChild = new FakeChild()

  async close(): Promise<void> {
    this.closes += 1

    if (this.hang) {
      await new Promise<void>((): void => undefined)
    }

    if (this.fail) {
      throw new Error('close refused')
    }
  }

  process(): FakeChild {
    return this.child
  }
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

describe('electron app close', () => {
  it('leaves the process alone when close resolves', async () => {
    const app: FakeApp = new FakeApp()

    await closeAppBounded(app, 1_000, 50, 50)

    expect(app.closes).toBe(1)
    expect(app.child.signals).toEqual([])
  })

  it('kills the process with SIGTERM when close never returns', async () => {
    const app: FakeApp = new FakeApp()

    app.hang = true
    const capture = captureStderr()

    try {
      await closeAppBounded(app, 20, 1_000, 1_000)

      expect(app.child.signals).toEqual(['SIGTERM'])
      expect(capture.text()).toContain('killing process 42424')
    } finally {
      capture.restore()
    }
  })

  it('does not signal a process that already exited when close rejects', async () => {
    const app: FakeApp = new FakeApp()

    app.fail = true
    app.child.exitCode = 0

    await closeAppBounded(app, 1_000, 50, 50)

    expect(app.child.signals).toEqual([])
  })

  it('throws when the killed process survives SIGTERM and SIGKILL', async () => {
    const app: FakeApp = new FakeApp()

    app.hang = true
    app.child.exitsOnTerm = false
    const capture = captureStderr()

    try {
      await expect(closeAppBounded(app, 20, 30, 30)).rejects.toThrow(
        'survived SIGTERM and SIGKILL',
      )
      expect(app.child.signals).toEqual(['SIGTERM', 'SIGKILL'])
    } finally {
      capture.restore()
    }
  })
})
