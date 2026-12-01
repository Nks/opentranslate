import {
  execFileSync, spawn,
} from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'
import {
  dirname, join,
} from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  field,
  readBoolean,
  readNumber,
  readString,
} from '@tests/parity/oracle/protocol'
import { handleLine } from '@tests/parity/oracle/entry'
import { acquireDirectoryLock } from '@tests/unit/parity/oracle-lock'
import type { LockRelease } from '@tests/unit/parity/oracle-lock'
import {
  buildTimeoutMs, runTimeoutMs,
} from '@tests/unit/parity/oracle-timeouts'
import { createStdoutLines } from '@tests/unit/parity/oracle-stdout-lines'
import type { StdoutLines } from '@tests/unit/parity/oracle-stdout-lines'

export const buildScript: string = join(
  dirname(fileURLToPath(import.meta.url)),
  '../../parity/oracle/build.mjs',
)
export const oracleBundle: string = join(
  dirname(fileURLToPath(import.meta.url)),
  '../../parity/oracle/dist/oracle.cjs',
)

export {
  buildTimeoutMs, runTimeoutMs,
}

const buildLockDir: string = join(dirname(oracleBundle), '.build-lock')

export interface JsonLine {
  [key: string]: unknown
}

export interface BundleRunOptions {
  env?: Record<string, string>
  timeoutMs?: number
}

export interface BundleRun {
  output: Promise<string>
  firstStdoutLine: () => Promise<string>
  endInput: () => void
  stderrText: () => string
}

export function parseLine(text: string): JsonLine {
  return JSON.parse(text)
}

export function rows(source: unknown): unknown[] | null {
  return Array.isArray(source) ? source : null
}

export function stringField(source: unknown, key: string): string | null {
  return readString(field(source, key))
}

export function numberField(source: unknown, key: string): number | null {
  return readNumber(field(source, key))
}

export function booleanField(source: unknown, key: string): boolean | null {
  return readBoolean(field(source, key))
}

export async function send(request: JsonLine): Promise<JsonLine> {
  const response = await handleLine(JSON.stringify(request))

  if (response === null) {
    throw new Error(`oracle answered nothing to ${JSON.stringify(request)}`)
  }

  return parseLine(response)
}

export async function control(request: JsonLine): Promise<void> {
  const response = await handleLine(JSON.stringify(request))

  if (response !== null) {
    throw new Error(`oracle answered a control line with ${response}`)
  }
}

export async function setVaultEncryption(value: boolean): Promise<void> {
  return control({
    t: 'vault_encrypt_available',
    value,
  })
}

export async function pinClockAt(ms: number): Promise<void> {
  return control({
    t: 'clock',
    ms,
  })
}

export async function pinId(value: string): Promise<void> {
  return control({
    t: 'uuid',
    value,
  })
}

export async function queueDialogPath(path: string): Promise<void> {
  return control({
    t: 'dialog',
    path,
  })
}

export async function queueDialogCancel(): Promise<void> {
  return control({
    t: 'dialog',
    cancel: true,
  })
}

export async function call(id: number, channel: string, args: unknown): Promise<JsonLine> {
  return send({
    t: 'call',
    id,
    channel,
    args,
  })
}

export async function dump(id: number, what: string): Promise<JsonLine> {
  return send({
    t: 'dump',
    id,
    what,
  })
}

export async function addRow(
  id: number,
  sourceText: string,
  translatedText: string,
): Promise<JsonLine> {
  return call(id, 'history:add', {
    sourceText,
    translatedText,
    sourceLanguageCode: 'en',
    targetLanguageCode: 'es',
    provider: 'libretranslate',
  })
}

function bundleEnv(overrides: Record<string, string> | undefined): NodeJS.ProcessEnv {
  if (overrides === undefined) {
    return process.env
  }

  return {
    ...process.env,
    ...overrides,
  }
}

const liveChildren: Set<ChildProcessWithoutNullStreams> = new Set()

export function terminateOracleChildren(): void {
  for (const child of liveChildren) {
    child.kill('SIGTERM')
  }
}

export function buildBundle(): void {
  const releaseLock: LockRelease = acquireDirectoryLock(buildLockDir)

  try {
    execFileSync(process.execPath, [buildScript], {
      stdio: 'pipe',
      timeout: buildTimeoutMs,
    })
  } finally {
    releaseLock()
  }
}

export function startBundleRun(transcript: string, options: BundleRunOptions = {}): BundleRun {
  const timeoutMs: number = options.timeoutMs ?? runTimeoutMs
  let endInput: () => void = (): void => undefined
  let readStderr: () => string = (): string => ''
  const releaseLock: LockRelease = acquireDirectoryLock(buildLockDir)
  let lockHeld: boolean = true
  const stdoutLines: StdoutLines = createStdoutLines()

  function release(): void {
    if (!lockHeld) {
      return
    }

    lockHeld = false
    releaseLock()
  }

  const output: Promise<string> = new Promise<string>(
    (resolveOutput, rejectOutput): void => {
      const child: ChildProcessWithoutNullStreams = spawn(
        process.execPath,
        [oracleBundle],
        {
          env: bundleEnv(options.env),
        },
      )
      const problem: Buffer[] = []
      let timedOut: boolean = false

      readStderr = (): string => Buffer.concat(problem).toString('utf8')

      child.stdout.on('data', (chunk: Buffer): void => {
        stdoutLines.noteChunk(chunk)
      })
      child.stderr.on('data', (chunk: Buffer): void => {
        problem.push(chunk)
      })

      liveChildren.add(child)

      const watchdog: NodeJS.Timeout = setTimeout((): void => {
        timedOut = true
        child.kill('SIGTERM')
      }, timeoutMs)

      function retire(): void {
        clearTimeout(watchdog)
        liveChildren.delete(child)
        release()
      }

      child.stdin.on('error', (err: Error): void => {
        rejectOutput(err)
      })
      child.on('error', (err: Error): void => {
        retire()
        stdoutLines.failPending(err)
        rejectOutput(err)
      })
      child.on('close', (code: number | null): void => {
        retire()

        const stdout: string = stdoutLines.text()
        stdoutLines.failPending(new Error(`oracle bundle closed before a stdout line: ${stdout}`))

        if (timedOut) {
          rejectOutput(new Error(`oracle bundle timed out after ${timeoutMs}ms`))

          return
        }

        if (code !== 0) {
          const stderr: string = Buffer.concat(problem).toString('utf8')

          rejectOutput(new Error(`oracle bundle exited ${code}: ${stderr}`))

          return
        }

        resolveOutput(stdout)
      })

      child.stdin.write(transcript)

      endInput = (): void => {
        child.stdin.end()
      }
    },
  )

  return {
    output,
    firstStdoutLine: stdoutLines.firstLine,
    endInput: (): void => {
      endInput()
    },
    stderrText: (): string => readStderr(),
  }
}

export function runBundle(transcript: string, options: BundleRunOptions = {}): Promise<string> {
  const run: BundleRun = startBundleRun(transcript, options)

  run.endInput()

  return run.output
}
