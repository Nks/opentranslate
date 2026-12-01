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
  field,
  httpEffectLine,
  readNumber,
  readString,
} from './protocol'
import {
  assertBufferAttributable,
  attributeEntry,
  clearAttribution,
  noteCallDrained,
  takeBufferedEntries,
} from './attribution'
import { announceFakeOrigin } from './side-channel'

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
let registeredJwtPublicKey: string = ''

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
  clearAttribution()
  setFakeOrigin(fakeBaseUrl)
  announceFakeOrigin(fakeBaseUrl)
}

function routesBodyOf(routes: unknown, jwtPublicKey: unknown): string {
  if (!Array.isArray(routes)) {
    throw new Error(FAKE_ROUTES_MESSAGE)
  }

  const explicit: string | null = readString(jwtPublicKey)
  const effective: string = explicit === null || explicit === ''
    ? registeredJwtPublicKey
    : explicit

  return JSON.stringify({
    routes,
    ...(effective === ''
      ? {}
      : {
          jwt_public_key: effective,
        }),
  })
}

export async function registerFakeJwtPublicKey(publicKeyPem: string): Promise<void> {
  registeredJwtPublicKey = publicKeyPem

  if (fakeChild === null) {
    return
  }

  const response: Response = await directFetch(`${fakeBaseUrl}/__jwt_key`, {
    method: 'POST',
    body: JSON.stringify({ jwt_public_key: publicKeyPem }),
  })

  if (!response.ok) {
    throw new Error(`${FAKE_ROUTES_MESSAGE}: jwt key ${await response.text()}`)
  }
}

export async function applyFakeRoutes(routes: unknown, jwtPublicKey?: unknown): Promise<string> {
  const body: string = routesBodyOf(routes, jwtPublicKey)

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

export async function takeHttpEffectLines(id: number | null): Promise<string[]> {
  if (fakeChild === null) {
    return []
  }

  assertBufferAttributable()
  noteCallDrained(id)

  const response: Response = await directFetch(
    `${fakeBaseUrl}/__log?since=${String(logCursor)}&settle_ms=${String(logSettleMs)}`,
  )
  const page: unknown = await response.json()
  const entries: unknown = field(page, 'entries')
  const next: number | null = readNumber(field(page, 'next'))

  if (!Array.isArray(entries) || next === null) {
    throw new Error(FAKE_LOG_MESSAGE)
  }

  const own: unknown[] = takeBufferedEntries(id)

  for (const entry of entries) {
    attributeEntry(id, entry, own)
  }

  logCursor = next

  return own
    .map((entry: unknown): string | null => httpEffectLine(id, entry))
    .filter((line: string | null): line is string => line !== null)
}

export function stopFake(): void {
  const child: ChildProcessWithoutNullStreams | null = fakeChild

  fakeChild = null
  fakeBaseUrl = ''
  logCursor = 0
  registeredJwtPublicKey = ''
  clearAttribution()
  clearFakeOrigin()

  if (child === null) {
    return
  }

  terminateFakeChild(child)
}
