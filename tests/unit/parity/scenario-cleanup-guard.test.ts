import {
  describe, expect, it, vi,
} from 'vitest'
import { guardCleanup } from '@tests/parity/scenario-runner/cleanup-guard.ts'
import type {
  Closable,
} from '@tests/parity/scenario-runner/cleanup-guard.ts'

class FakeResource implements Closable {
  closes: number = 0
  failClose: boolean = false
  hangClose: boolean = false

  async close(): Promise<void> {
    this.closes += 1

    if (this.hangClose) {
      await new Promise<void>((): void => undefined)
    }

    if (this.failClose) {
      throw new Error('close refused')
    }
  }
}

interface StderrCapture {
  lines: string[]
  restore: () => void
}

function captureStderr(): StderrCapture {
  const lines: string[] = []
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown): boolean => {
    lines.push(String(chunk))

    return true
  })

  return {
    lines,
    restore: (): void => {
      spy.mockRestore()
    },
  }
}

describe('launch cleanup guard', () => {
  it('never closes the resource when bring-up succeeds', async () => {
    const resource: FakeResource = new FakeResource()

    const value: string = await guardCleanup(
      'guarded',
      resource,
      1_000,
      async (): Promise<string> => 'up',
    )

    expect(value).toBe('up')
    expect(resource.closes).toBe(0)
  })

  it('closes the resource and rethrows when bring-up fails', async () => {
    const resource: FakeResource = new FakeResource()

    await expect(guardCleanup(
      'guarded',
      resource,
      1_000,
      async (): Promise<string> => {
        throw new Error('bring-up broke')
      },
    )).rejects.toThrow('bring-up broke')

    expect(resource.closes).toBe(1)
  })

  it('reports a failing close but still throws the original failure', async () => {
    const resource: FakeResource = new FakeResource()

    resource.failClose = true
    const capture = captureStderr()

    try {
      await expect(guardCleanup(
        'guarded',
        resource,
        1_000,
        async (): Promise<string> => {
          throw new Error('bring-up broke')
        },
      )).rejects.toThrow('bring-up broke')

      expect(capture.lines.join('')).toContain('close after failed bring-up also failed: close refused')
    } finally {
      capture.restore()
    }

    expect(resource.closes).toBe(1)
  })

  it('gives up on a close that hangs and still throws the original failure', async () => {
    const resource: FakeResource = new FakeResource()

    resource.hangClose = true
    const capture = captureStderr()

    try {
      await expect(guardCleanup(
        'guarded',
        resource,
        20,
        async (): Promise<string> => {
          throw new Error('bring-up broke')
        },
      )).rejects.toThrow('bring-up broke')

      expect(capture.lines.join('')).toContain(
        'guarded: close after failed bring-up: timed out after 20ms',
      )
    } finally {
      capture.restore()
    }
  })
})
