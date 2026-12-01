import {
  afterAll, describe, expect, it,
} from 'vitest'
import { spawnSync } from 'node:child_process'
import type { SpawnSyncReturns } from 'node:child_process'
import {
  existsSync, mkdirSync, rmdirSync, rmSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import {
  dirname, join, resolve,
} from 'node:path'
import { fileURLToPath } from 'node:url'
import { isRecord } from '@tests/parity/oracle/protocol'
import {
  acquireDirectoryLock, lockWaitTimeoutMs,
} from '@tests/unit/parity/oracle-lock'
import type { LockRelease } from '@tests/unit/parity/oracle-lock'
import {
  buildTimeoutMs, runTimeoutMs,
} from '@tests/unit/parity/oracle-timeouts'

const testsDir: string = dirname(fileURLToPath(import.meta.url))
const repoRoot: string = resolve(testsDir, '../../..')
const waiterScript: string = join(testsDir, 'oracle-lock-waiter.ts')
const scratchRoot: string = join(tmpdir(), 'translator-rn-oracle3a-oracle-lock-tests')
const waiterBlockTimeoutMs: number = 15_000
const waiterRunTimeoutMs: number = 60_000
const lockTestTimeoutMs: number = 120_000

function freshLockDir(name: string): string {
  const lockDir: string = join(scratchRoot, name)

  rmSync(lockDir, {
    recursive: true,
    force: true,
  })
  mkdirSync(scratchRoot, {
    recursive: true,
  })

  return lockDir
}

function eexistCodeOf(operation: () => void): string | null {
  try {
    operation()
  } catch (err: unknown) {
    return isRecord(err) && typeof err.code === 'string' ? err.code : 'unknown-throw'
  }

  return null
}

function spawnWaiter(lockDir: string, timeoutMs: number): SpawnSyncReturns<string> {
  return spawnSync(process.execPath, ['--import', 'tsx', waiterScript, lockDir], {
    cwd: repoRoot,
    encoding: 'utf8',
    timeout: timeoutMs,
  })
}

describe('oracle directory lock', () => {
  afterAll((): void => {
    rmSync(scratchRoot, {
      recursive: true,
      force: true,
    })
  })

  it('waits while another process holds the lock', () => {
    const lockDir: string = freshLockDir('waited')
    const release: LockRelease = acquireDirectoryLock(lockDir)

    try {
      expect(eexistCodeOf((): void => {
        mkdirSync(lockDir)
      })).toBe('EEXIST')

      const held: SpawnSyncReturns<string> = spawnWaiter(lockDir, waiterBlockTimeoutMs)

      expect(held.error?.message).toContain('ETIMEDOUT')
      expect(held.status).toBeNull()
      expect(held.signal).toBe('SIGTERM')
      expect(held.stdout).not.toContain('acquired')
    } finally {
      release()
    }
  }, lockTestTimeoutMs)

  it('frees the lock on release for the next acquirer', () => {
    const lockDir: string = freshLockDir('freed')
    const release: LockRelease = acquireDirectoryLock(lockDir)

    release()

    expect(existsSync(lockDir)).toBe(false)

    const next: SpawnSyncReturns<string> = spawnWaiter(lockDir, waiterRunTimeoutMs)

    expect(next.error).toBeUndefined()
    expect(next.status).toBe(0)
    expect(next.stdout).toContain('acquired')
    expect(existsSync(lockDir)).toBe(false)
  }, lockTestTimeoutMs)

  it('refuses a release from a stale holder', () => {
    const lockDir: string = freshLockDir('stale')
    const release: LockRelease = acquireDirectoryLock(lockDir)

    release()

    mkdirSync(lockDir)
    release()

    expect(existsSync(lockDir)).toBe(true)

    rmdirSync(lockDir)
  })

  it('waits longer than the worst legitimate holder session', () => {
    expect(lockWaitTimeoutMs).toBeGreaterThan(buildTimeoutMs + runTimeoutMs)
  })
})
