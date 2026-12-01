import {
  afterEach, describe, expect, it, vi,
} from 'vitest'
import {
  mkdirSync, mkdtempSync, rmSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import {
  handleLine, resetOracle,
} from '@tests/parity/oracle/entry'
import { userDataDirectory } from '@tests/parity/oracle/electron-stub'
import { field } from '@tests/parity/oracle/protocol'
import {
  call,
  parseLine,
  stringField,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

describe('request line data token expansion', (): void => {
  afterEach((): void => {
    resetOracle()
  })

  it('expands the token for a directory name holding a quote and a backslash', async (): Promise<void> => {
    const previousRoot: string | undefined = process.env.ORACLE_TMP_ROOT
    const parent: string = mkdtempSync(join(tmpdir(), 'translator-rn-tcases3-data-token-'))
    const root: string = join(parent, 'd"q\\bs')

    mkdirSync(root)
    process.env.ORACLE_TMP_ROOT = root

    try {
      resetOracle()

      const expected: string = join(userDataDirectory(), 'missing-sa-key.json')
      const updated: JsonLine = await call(1, 'settings:update', {
        providers: {
          google: {
            authMode: 'service-account',
            projectId: 'fake-project',
            credentialsJsonPath: '<data>/missing-sa-key.json',
          },
        },
      })

      expect(expected).toContain('"')
      expect(expected).toContain('\\')
      expect(stringField(updated, 't')).toBe('result')

      const google: unknown = field(field(updated.result, 'providers'), 'google')

      expect(stringField(google, 'credentialsJsonPath')).toBe(expected)
    } finally {
      if (previousRoot === undefined) {
        delete process.env.ORACLE_TMP_ROOT
      } else {
        process.env.ORACLE_TMP_ROOT = previousRoot
      }

      rmSync(parent, {
        force: true,
        recursive: true,
      })
    }
  }, 60_000)

  it('rejects a line whose payload cannot be parsed after expansion', async (): Promise<void> => {
    const answer: string | null = await handleLine('{"t":"uuid","id":9,"value":"<data>')

    if (answer === null) {
      throw new Error('oracle answered nothing to a malformed request line')
    }

    const rejected: JsonLine = parseLine(answer)

    expect(stringField(rejected, 't')).toBe('error')
    expect(stringField(rejected, 'message')).toContain('oracle: invalid request line')
  }, 60_000)
})
