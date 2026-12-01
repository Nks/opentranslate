import { acquireDirectoryLock } from '@tests/unit/parity/oracle-lock'

function main(): void {
  const lockDir: string | undefined = process.argv[2]

  if (typeof lockDir !== 'string') {
    throw new Error('oracle lock holder requires a lock directory argument')
  }

  acquireDirectoryLock(lockDir)
  process.kill(process.pid, 'SIGKILL')
}

main()
