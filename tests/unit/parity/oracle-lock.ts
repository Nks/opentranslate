import {
  mkdirSync, rmdirSync,
} from 'node:fs'
import { dirname } from 'node:path'
import { performance } from 'node:perf_hooks'
import { isRecord } from '@tests/parity/oracle/protocol'
import {
  buildTimeoutMs, runTimeoutMs,
} from '@tests/unit/parity/oracle-timeouts'

const lockPollMs: number = 25
const lockWaitMarginMs: number = 60_000

export const lockWaitTimeoutMs: number = buildTimeoutMs + runTimeoutMs + lockWaitMarginMs

function isEexist(err: unknown): boolean {
  return isRecord(err) && err.code === 'EEXIST'
}

function sleepSync(ms: number): void {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms)
}

export type LockRelease = () => void

export function acquireDirectoryLock(lockDir: string): LockRelease {
  const deadline: number = performance.now() + lockWaitTimeoutMs

  mkdirSync(dirname(lockDir), {
    recursive: true,
  })

  for (;;) {
    try {
      mkdirSync(lockDir)

      let held: boolean = true

      return (): void => {
        if (!held) {
          return
        }

        held = false
        rmdirSync(lockDir)
      }
    } catch (err: unknown) {
      if (!isEexist(err)) {
        throw err
      }

      if (performance.now() > deadline) {
        throw new Error(`directory lock ${lockDir} still held after ${lockWaitTimeoutMs}ms`, { cause: err })
      }

      sleepSync(lockPollMs)
    }
  }
}
