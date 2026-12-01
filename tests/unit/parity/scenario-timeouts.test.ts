import {
  describe, expect, it, vi,
} from 'vitest'
import { deadline } from '@tests/parity/scenario-runner/timeouts.ts'

function sleep(ms: number): Promise<void> {
  return new Promise<void>((done: () => void): void => {
    setTimeout(done, ms)
  })
}

interface LateWork {
  work: Promise<string>
  reject: (err: Error) => void
}

function lateFailureWork(): LateWork {
  let rejectWork: (err: Error) => void = (): void => {
    throw new Error('promise executor never captured reject')
  }
  const work: Promise<string> = new Promise<string>(
    (
      _resolve: (value: string) => void,
      reject: (err: Error) => void,
    ): void => {
      rejectWork = reject
    },
  )

  return {
    work,
    reject: (err: Error): void => {
      rejectWork(err)
    },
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

describe('scenario deadline', () => {
  it('resolves when the work finishes in time', async () => {
    await expect(deadline(1_000, Promise.resolve('done'), 'early work')).resolves.toBe('done')
  })

  it('reports the work error when the work fails before the deadline', async () => {
    const capture = captureStderr()

    try {
      await expect(deadline(1_000, Promise.reject(new Error('real cause')), 'failing work'))
        .rejects.toThrow('real cause')
      await sleep(30)

      expect(capture.lines.join('')).not.toContain('late failure')
    } finally {
      capture.restore()
    }
  })

  it('rejects with cause and budget when the work never settles', async () => {
    const never: Promise<string> = new Promise<string>((): void => undefined)

    await expect(deadline(20, never, 'hanging wait'))
      .rejects.toThrow('hanging wait: timed out after 20ms')
  })

  it('reports a work failure that lands after the deadline', async () => {
    const capture = captureStderr()

    try {
      const late: LateWork = lateFailureWork()

      await expect(deadline(20, late.work, 'slow work'))
        .rejects.toThrow('slow work: timed out after 20ms')
      late.reject(new Error('arrived too late'))
      await sleep(30)

      expect(capture.lines.join('')).toContain(
        'slow work: late failure after timeout: arrived too late',
      )
    } finally {
      capture.restore()
    }
  })

  it('clears its timer when the work wins', async () => {
    const started: number = Date.now()

    await deadline(10_000, sleep(10), 'quick work')

    expect(Date.now() - started).toBeLessThan(2_000)
  })
})
