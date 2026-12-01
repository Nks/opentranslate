import {
  describe, expect, it,
} from 'vitest'
import { parseCliArgs } from '@tests/parity/compare/cli-args'
import type {
  CliOptions,
  ParsedArgs,
} from '@tests/parity/compare/cli-args'

function options(argv: string[]): CliOptions {
  const parsed: ParsedArgs = parseCliArgs(argv)

  if (typeof parsed === 'string') {
    throw new Error(`usage error: ${parsed}`)
  }

  return parsed
}

describe('compare cli argument parsing', () => {
  it('accepts a plain space-separated command string', () => {
    const parsed: CliOptions = options([
      '--rust',
      'rust-core serve',
      '--oracle',
      'node tests/parity/oracle/dist/oracle.cjs',
    ])

    expect(parsed.rustCommand).toEqual([
      'rust-core',
      'serve',
    ])
    expect(parsed.oracleCommand).toEqual([
      'node',
      'tests/parity/oracle/dist/oracle.cjs',
    ])
  })

  it('accepts a JSON array command with paths containing spaces', () => {
    const parsed: CliOptions = options([
      '--rust',
      '["/Program Files/rust-core","--serve","--case-dir","/tmp/cases"]',
    ])

    expect(parsed.rustCommand).toEqual([
      '/Program Files/rust-core',
      '--serve',
      '--case-dir',
      '/tmp/cases',
    ])
  })

  it('accepts a JSON array command for the oracle too', () => {
    const parsed: CliOptions = options([
      '--rust',
      '["/bin/rust-core"]',
      '--oracle',
      '["/Program Files/node","/apps/oracle.cjs"]',
    ])

    expect(parsed.oracleCommand).toEqual([
      '/Program Files/node',
      '/apps/oracle.cjs',
    ])
  })

  it('rejects malformed JSON array commands', () => {
    expect(parseCliArgs([
      '--rust',
      '[unclosed',
    ])).toContain('needs a command')
    expect(parseCliArgs([
      '--rust',
      '[]',
    ])).toContain('needs a command')
    expect(parseCliArgs([
      '--rust',
      '["ok",5]',
    ])).toContain('needs a command')
    expect(parseCliArgs([
      '--rust',
      '[""]',
    ])).toContain('needs a command')
    expect(parseCliArgs([
      '--rust',
      '[{"nested":1}]',
    ])).toContain('needs a command')
  })

  it('still rejects missing command values', () => {
    expect(parseCliArgs([
      '--rust',
    ])).toContain('needs a command')
    expect(parseCliArgs([
      '--rust',
      '--cases',
      '/tmp',
    ])).toContain('needs a command')
  })
})
