import {
  mkdirSync, readFileSync, rmSync, rmdirSync, writeFileSync,
} from 'node:fs'
import {
  dirname, join, resolve,
} from 'node:path'
import { performance } from 'node:perf_hooks'
import { isRecord } from '@tests/parity/oracle/protocol'
import {
  buildTimeoutMs, runTimeoutMs,
} from '@tests/unit/parity/oracle-timeouts'

const lockPollMs: number = 25
const lockWaitMarginMs: number = 60_000
const ownerFileName: string = 'owner.pid'

export const lockWaitTimeoutMs: number = buildTimeoutMs + runTimeoutMs + lockWaitMarginMs

const heldByThisProcess: Set<string> = new Set()

export type LockRelease = () => void

function isEexist(err: unknown): boolean {
  return isRecord(err) && err.code === 'EEXIST'
}

function isEnoent(err: unknown): boolean {
  return isRecord(err) && err.code === 'ENOENT'
}

function signalErrorCodeOf(err: unknown): string | null {
  return isRecord(err) && typeof err.code === 'string' ? err.code : null
}

function sleepSync(ms: number): void {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms)
}

function ownerPathOf(lockDir: string): string {
  return join(lockDir, ownerFileName)
}

function isPidAlive(pid: number): boolean {
  try {
    process.kill(pid, 0)
  } catch (err: unknown) {
    return signalErrorCodeOf(err) !== 'ESRCH'
  }

  return true
}

function ownerPidOf(lockDir: string): number | null {
  let text: string

  try {
    text = readFileSync(ownerPathOf(lockDir), 'utf8')
  } catch (err: unknown) {
    if (isEnoent(err)) {
      return null
    }

    throw err
  }

  const pid: number = Number.parseInt(text.trim(), 10)

  return Number.isInteger(pid) && pid > 0 ? pid : null
}

function isAbandonedLock(lockDir: string): boolean {
  const pid: number | null = ownerPidOf(lockDir)

  return pid !== null && !isPidAlive(pid)
}

function releaseOf(lockDir: string): LockRelease {
  heldByThisProcess.add(resolve(lockDir))

  let held: boolean = true

  return (): void => {
    if (!held) {
      return
    }

    held = false
    heldByThisProcess.delete(resolve(lockDir))
    rmSync(ownerPathOf(lockDir), {
      force: true,
    })
    rmdirSync(lockDir)
  }
}

function tryTakeLockDirectory(lockDir: string): LockRelease | null {
  try {
    mkdirSync(lockDir)
  } catch (err: unknown) {
    if (isEexist(err)) {
      return null
    }

    throw err
  }

  writeFileSync(ownerPathOf(lockDir), `${String(process.pid)}\n`)

  return releaseOf(lockDir)
}

function isHeldByThisProcess(lockDir: string): boolean {
  return heldByThisProcess.has(resolve(lockDir))
}

export function acquireDirectoryLock(lockDir: string): LockRelease {
  const deadline: number = performance.now() + lockWaitTimeoutMs

  mkdirSync(dirname(lockDir), {
    recursive: true,
  })

  if (isHeldByThisProcess(lockDir)) {
    throw new Error(`directory lock ${lockDir} is already held by this process`)
  }

  for (;;) {
    const release: LockRelease | null = tryTakeLockDirectory(lockDir)

    if (release !== null) {
      return release
    }

    if (isAbandonedLock(lockDir)) {
      rmSync(lockDir, {
        force: true,
        recursive: true,
      })

      continue
    }

    if (performance.now() > deadline) {
      throw new Error(`directory lock ${lockDir} still held after ${lockWaitTimeoutMs}ms`)
    }

    sleepSync(lockPollMs)
  }
}
