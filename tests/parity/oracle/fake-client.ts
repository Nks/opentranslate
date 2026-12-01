import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'
import { existsSync } from 'node:fs'
import {
  createInterface,
} from 'node:readline'
import type { Interface } from 'node:readline'
import {
  resolve,
} from 'node:path'
import {
  clearFakeOrigin, setFakeOrigin,
} from './network-gate'
import {
  directFetch,
} from './network-rewrite'
import {
  FAKE_LOG_MESSAGE,
  FAKE_PORT_MESSAGE,
  FAKE_ROUTES_MESSAGE,
  FAKE_SERVER_MISSING_MESSAGE,
  PARITY_CALL_FIELD,
  field,
  httpEffectLine,
  readNumber,
} from './protocol'

const fakeServerFromBundle: string = '../../fake-provider/server.ts'
const fakeServerFromSource: string = '../fake-provider/server.ts'
const fakeServerLocations: readonly string[] = [
  fakeServerFromBundle,
  fakeServerFromSource,
]
const fakeServerEnvVar: string = 'ORACLE_FAKE_SERVER'
const fakePortTimeoutEnvVar: string = 'ORACLE_FAKE_PORT_TIMEOUT_MS'
const defaultFakePortTimeoutMs: number = 10_000
const logSettleMs: number = 50
const fakeHost: string = '127.0.0.1'

let fakeChild: ChildProcessWithoutNullStreams | null = null
let fakeBaseUrl: string = ''
let logCursor: number = 0

const bufferedEntriesByCall: Map<number, unknown[]> = new Map()

function envPositiveNumber(name: string, fallback: number): number {
  const raw: string | undefined = process.env[name]

  if (raw === undefined) {
    return fallback
  }

  const value: number | null = readNumber(Number(raw))

  return value !== null && value > 0 ? value : fallback
}

function fakeServerScript(): string {
  const fromEnv: string | undefined = process.env[fakeServerEnvVar]

  if (fromEnv !== undefined && fromEnv !== '') {
    const configured: string = resolve(fromEnv)

    if (!existsSync(configured)) {
      throw new Error(`${FAKE_SERVER_MISSING_MESSAGE}: ${configured}`)
    }

    return configured
  }

  const candidates: string[] = fakeServerLocations.map(
    (location: string): string => resolve(__dirname, location),
  )
  const found: string | undefined = candidates.find(
    (candidate: string): boolean => existsSync(candidate),
  )

  if (found === undefined) {
    throw new Error(`${FAKE_SERVER_MISSING_MESSAGE}: ${candidates.join(', ')}`)
  }

  return found
}

function portOfPortLine(line: string): number {
  let parsed: unknown

  try {
    parsed = JSON.parse(line)
  } catch (err: unknown) {
    throw new Error(`${FAKE_PORT_MESSAGE}: ${line}`, {
      cause: err,
    })
  }

  const port: number | null = readNumber(field(parsed, 'port'))

  if (port === null) {
    throw new Error(`${FAKE_PORT_MESSAGE}: ${line}`)
  }

  return port
}

function waitForPortLine(reader: Interface, timeoutMs: number): Promise<string> {
  return new Promise<string>(
    (resolvePort: (line: string) => void, rejectPort: (err: Error) => void): void => {
      const timer: NodeJS.Timeout = setTimeout((): void => {
        rejectPort(new Error(FAKE_PORT_MESSAGE))
      }, timeoutMs)

      function succeed(line: string): void {
        clearTimeout(timer)
        resolvePort(line)
      }

      function failAtClose(): void {
        clearTimeout(timer)
        rejectPort(new Error(FAKE_PORT_MESSAGE))
      }

      function failWith(err: Error): void {
        clearTimeout(timer)
        rejectPort(err)
      }

      reader.once('line', succeed)
      reader.once('close', failAtClose)
      reader.once('error', failWith)
    },
  )
}

async function readPortLine(child: ChildProcessWithoutNullStreams): Promise<number> {
  const reader: Interface = createInterface({
    input: child.stdout,
  })
  const timeoutMs: number = envPositiveNumber(fakePortTimeoutEnvVar, defaultFakePortTimeoutMs)

  try {
    return portOfPortLine(await waitForPortLine(reader, timeoutMs))
  } finally {
    reader.close()
  }
}

function reportFakeStreamProblem(err: Error): void {
  process.stderr.write(`oracle: fake provider stream error: ${err.message}\n`)
}

function terminateFakeChild(child: ChildProcessWithoutNullStreams): void {
  child.stdin.end()
  child.kill('SIGTERM')
}

async function startFake(): Promise<void> {
  const child: ChildProcessWithoutNullStreams = spawn(process.execPath, [fakeServerScript()], {
    stdio: [
      'pipe',
      'pipe',
      'pipe',
    ],
  })

  child.stderr.resume()
  child.stdin.on('error', reportFakeStreamProblem)
  child.stderr.on('error', reportFakeStreamProblem)
  child.stdout.on('error', reportFakeStreamProblem)
  child.on('error', reportFakeStreamProblem)

  let port: number

  try {
    port = await readPortLine(child)
  } catch (err: unknown) {
    terminateFakeChild(child)

    throw err
  }

  fakeChild = child
  fakeBaseUrl = `http://${fakeHost}:${String(port)}`
  logCursor = 0
  bufferedEntriesByCall.clear()
  setFakeOrigin(fakeBaseUrl)
}

function routesBodyOf(routes: unknown): string {
  if (!Array.isArray(routes)) {
    throw new Error(FAKE_ROUTES_MESSAGE)
  }

  return JSON.stringify({ routes })
}

export async function applyFakeRoutes(routes: unknown): Promise<string> {
  const body: string = routesBodyOf(routes)

  if (fakeChild === null) {
    await startFake()
  }

  const response: Response = await directFetch(`${fakeBaseUrl}/__routes`, {
    method: 'POST',
    body,
  })

  if (!response.ok) {
    throw new Error(`${FAKE_ROUTES_MESSAGE}: ${await response.text()}`)
  }

  return fakeBaseUrl
}

function callOfEntry(entry: unknown): number | null {
  return readNumber(field(entry, PARITY_CALL_FIELD))
}

function takeBufferedEntries(id: number | null): unknown[] {
  if (id === null) {
    return []
  }

  const buffered: unknown[] | undefined = bufferedEntriesByCall.get(id)

  if (buffered === undefined) {
    return []
  }

  bufferedEntriesByCall.delete(id)

  return buffered
}

function bufferForeignEntry(id: number | null, entry: unknown): boolean {
  const call: number | null = callOfEntry(entry)

  if (call === null || (id !== null && call === id)) {
    return false
  }

  const buffered: unknown[] | undefined = bufferedEntriesByCall.get(call)

  if (buffered === undefined) {
    bufferedEntriesByCall.set(call, [entry])
  } else {
    buffered.push(entry)
  }

  return true
}

export async function takeHttpEffectLines(id: number | null): Promise<string[]> {
  if (fakeChild === null) {
    return []
  }

  const response: Response = await directFetch(
    `${fakeBaseUrl}/__log?since=${String(logCursor)}&settle_ms=${String(logSettleMs)}`,
  )
  const page: unknown = await response.json()
  const entries: unknown = field(page, 'entries')
  const next: number | null = readNumber(field(page, 'next'))

  if (!Array.isArray(entries) || next === null) {
    throw new Error(FAKE_LOG_MESSAGE)
  }

  logCursor = next

  const own: unknown[] = takeBufferedEntries(id)

  for (const entry of entries) {
    if (!bufferForeignEntry(id, entry)) {
      own.push(entry)
    }
  }

  return own
    .map((entry: unknown): string | null => httpEffectLine(id, entry))
    .filter((line: string | null): line is string => line !== null)
}

export function stopFake(): void {
  const child: ChildProcessWithoutNullStreams | null = fakeChild

  fakeChild = null
  fakeBaseUrl = ''
  logCursor = 0
  bufferedEntriesByCall.clear()
  clearFakeOrigin()

  if (child === null) {
    return
  }

  terminateFakeChild(child)
}
