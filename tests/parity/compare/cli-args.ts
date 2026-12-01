import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { defaultTimeoutMs } from '@tests/parity/compare/runner'
import { readString } from '@tests/parity/oracle/protocol'

export interface CliOptions {
  casesDir: string
  knownPath: string
  oracleCommand: string[]
  rustCommand: string[]
  timeoutMs: number
}

export type ParsedArgs = CliOptions | string

export const exitCodes = {
  clean: 0,
  differences: 1,
  usage: 2,
}

const repoRoot: string = fileURLToPath(new URL('../../..', import.meta.url))
const knownFileName: string = 'known-differences.json'

const usageText: string = 'usage: tsx tests/parity/compare.ts --rust <command or JSON array>' +
  ' [--oracle <command or JSON array>] [--cases <dir>] [--known <file>] [--timeout <ms>]'

function readOptionValue(argv: string[], index: number): string | null {
  const value: string | undefined = argv[index + 1]

  if (value === undefined || value.startsWith('--')) {
    return null
  }

  return value
}

function commandArrayOf(raw: string, flag: string): string[] | string {
  let parsed: unknown

  try {
    parsed = JSON.parse(raw)
  } catch (_err: unknown) {
    return `${flag} needs a command`
  }

  if (!Array.isArray(parsed) || parsed.length === 0) {
    return `${flag} needs a command`
  }

  const parts: string[] = []

  for (let index: number = 0; index < parsed.length; index += 1) {
    const part: string | null = readString(parsed[index])

    if (part === null || part === '') {
      return `${flag} needs a command`
    }

    parts.push(part)
  }

  return parts
}

function commandValue(argv: string[], index: number, flag: string): string[] | string {
  const raw: string | null = readOptionValue(argv, index)

  if (raw === null) {
    return `${flag} needs a command`
  }

  const trimmed: string = raw.trim()

  if (trimmed.startsWith('[')) {
    return commandArrayOf(trimmed, flag)
  }

  return trimmed.split(/\s+/u)
}

function positiveNumber(raw: string | null, flag: string): number | string {
  if (raw === null) {
    return `${flag} needs a number`
  }

  const value: number = Number(raw)

  if (!Number.isFinite(value) || value <= 0) {
    return `${flag} needs a positive number`
  }

  return value
}

export function parseCliArgs(argv: string[]): ParsedArgs {
  let casesDir: string = join(repoRoot, 'rust', 'app-cases')
  let knownPath: string = ''
  let oracleCommand: string[] = [
    process.execPath,
    join(repoRoot, 'tests', 'parity', 'oracle', 'dist', 'oracle.cjs'),
  ]
  let rustCommand: string[] = []
  let timeoutMs: number = defaultTimeoutMs

  for (let index = 0; index < argv.length; index += 2) {
    const flag: string = argv[index] ?? ''

    if (flag === '--cases') {
      const value: string | null = readOptionValue(argv, index)

      if (value === null) {
        return '--cases needs a directory'
      }

      casesDir = value
    } else if (flag === '--known') {
      const value: string | null = readOptionValue(argv, index)

      if (value === null) {
        return '--known needs a file'
      }

      knownPath = value
    } else if (flag === '--oracle') {
      const command: string[] | string = commandValue(argv, index, flag)

      if (typeof command === 'string') {
        return command
      }

      oracleCommand = command
    } else if (flag === '--rust') {
      const command: string[] | string = commandValue(argv, index, flag)

      if (typeof command === 'string') {
        return command
      }

      rustCommand = command
    } else if (flag === '--timeout') {
      const value: number | string = positiveNumber(readOptionValue(argv, index), flag)

      if (typeof value === 'string') {
        return value
      }

      timeoutMs = value
    } else {
      return `unknown option: ${flag}\n${usageText}`
    }
  }

  if (rustCommand.length === 0) {
    return usageText
  }

  return {
    casesDir,
    knownPath: knownPath === '' ? join(casesDir, knownFileName) : knownPath,
    oracleCommand,
    rustCommand,
    timeoutMs,
  }
}
