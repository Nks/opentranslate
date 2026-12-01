import { acquireDirectoryLock } from '@tests/unit/parity/oracle-lock'
import type { LockRelease } from '@tests/unit/parity/oracle-lock'

function main(): void {
  const lockDir: string | undefined = process.argv[2]

  if (typeof lockDir !== 'string') {
    throw new Error('oracle lock waiter requires a lock directory argument')
  }

  const release: LockRelease = acquireDirectoryLock(lockDir)

  process.stdout.write('acquired\n')
  release()
}

main()
