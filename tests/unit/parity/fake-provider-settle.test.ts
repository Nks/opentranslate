import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'
import {
  createInterface, type Interface,
} from 'node:readline'
import { fileURLToPath } from 'node:url'
import {
  afterAll, beforeAll, describe, expect, it,
} from 'vitest'

const serverPath: string = fileURLToPath(
  new URL('../../parity/fake-provider/server.ts', import.meta.url),
)

interface LogResponse {
  entries: Array<Record<string, unknown>>
  next: number
  settled?: boolean
}

interface SettledLogResponse {
  status: number
  elapsedMs: number
  entries: Array<Record<string, unknown>>
  next: number
  settled?: boolean
}

interface StalledRequest {
  response: Promise<Response>
  release: () => void
}

let child: ChildProcessWithoutNullStreams
let base: string = ''

function startFake(): ChildProcessWithoutNullStreams {
  return spawn(process.execPath, [serverPath])
}

async function readFirstLine(target: ChildProcessWithoutNullStreams): Promise<string> {
  const reader: Interface = createInterface({ input: target.stdout })

  for await (const line of reader) {
    reader.close()

    return line
  }

  return ''
}

function waitForExit(target: ChildProcessWithoutNullStreams): Promise<number | null> {
  return new Promise<number | null>((resolve: (value: number | null) => void): void => {
    target.once('exit', (exitCode: number | null): void => {
      resolve(exitCode)
    })
  })
}

async function sleep(milliseconds: number): Promise<void> {
  await new Promise<void>((resolve: () => void): void => {
    setTimeout(resolve, milliseconds)
  })
}

async function reset(): Promise<void> {
  const response: Response = await fetch(`${base}/__reset`, { method: 'POST' })

  expect(response.status).toBe(200)
}

async function fetchPlainLog(): Promise<LogResponse> {
  const response: Response = await fetch(`${base}/__log`)

  return await response.json()
}

async function fetchSettledLog(settleMs: number): Promise<SettledLogResponse> {
  const started: number = Date.now()
  const response: Response = await fetch(`${base}/__log?settle_ms=${settleMs}`)
  const body: LogResponse = await response.json()

  return {
    status: response.status,
    elapsedMs: Date.now() - started,
    ...body,
  }
}

function startStalledRequest(path: string): StalledRequest {
  let release: () => void = (): void => {}

  const body: ReadableStream<Uint8Array> = new ReadableStream<Uint8Array>({
    start(controller: ReadableStreamDefaultController<Uint8Array>): void {
      controller.enqueue(new TextEncoder().encode('{"q":"stale'))

      release = (): void => {
        controller.enqueue(new TextEncoder().encode('"}'))
        controller.close()
      }
    },
  })

  const init: RequestInit & { duplex: 'half' } = {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body,
    duplex: 'half',
  }

  return {
    response: fetch(`${base}${path}`, init),
    release,
  }
}

function loggedPaths(entries: Array<Record<string, unknown>>): unknown[] {
  return entries.map(
    (entry: Record<string, unknown>): unknown => entry.path,
  )
}

beforeAll(async (): Promise<void> => {
  child = startFake()
  const firstLine: string = await readFirstLine(child)
  const parsed: { port: number } = JSON.parse(firstLine)

  base = `http://127.0.0.1:${parsed.port}`
}, 30000)

afterAll(async (): Promise<void> => {
  child.kill('SIGTERM')
  await waitForExit(child)
}, 15000)

describe('fake provider settle', (): void => {
  it('answers a plain log request immediately without a settled field', async (): Promise<void> => {
    await reset()
    await fetch(`${base}/ping`)

    const started: number = Date.now()
    const plain: LogResponse = await fetchPlainLog()

    expect(plain.entries.length).toBe(1)
    expect('settled' in plain).toBe(false)
    expect(Date.now() - started).toBeLessThan(1000)
  })

  it('reports settled true once the quiet window passes', async (): Promise<void> => {
    await reset()
    await fetch(`${base}/ping`)
    await sleep(80)

    const settled: SettledLogResponse = await fetchSettledLog(50)

    expect(settled.settled).toBe(true)
    expect(settled.entries.length).toBe(1)
  })

  it('waits for an in flight request to land before answering', async (): Promise<void> => {
    await reset()

    const stalled: StalledRequest = startStalledRequest('/slow')

    await sleep(60)

    const settledPromise: Promise<SettledLogResponse> = fetchSettledLog(50)

    await sleep(200)
    stalled.release()

    const slow: Response = await stalled.response
    const settled: SettledLogResponse = await settledPromise

    expect(slow.status).toBe(404)
    expect(settled.settled).toBe(true)
    expect(loggedPaths(settled.entries)).toEqual(['/slow'])
  }, 20000)

  it('caps the total wait and reports settled false', async (): Promise<void> => {
    await reset()
    await fetch(`${base}/ping`)

    const settled: SettledLogResponse = await fetchSettledLog(6000)

    expect(settled.status).toBe(200)
    expect(settled.settled).toBe(false)
    expect(settled.entries.length).toBe(1)
    expect(settled.elapsedMs).toBeGreaterThanOrEqual(4800)
    expect(settled.elapsedMs).toBeLessThan(6500)
  }, 20000)

  it('reports settled false while a request never finishes reading', async (): Promise<void> => {
    await reset()

    const stalled: StalledRequest = startStalledRequest('/hang')

    await sleep(60)

    const settled: SettledLogResponse = await fetchSettledLog(50)

    expect(settled.settled).toBe(false)
    expect(settled.elapsedMs).toBeGreaterThanOrEqual(4800)

    stalled.release()

    const hang: Response = await stalled.response

    expect(hang.status).toBe(404)
  }, 20000)

  it('keeps a request that was in flight at reset out of the new log', async (): Promise<void> => {
    await reset()

    const stale: StalledRequest = startStalledRequest('/stale')

    await sleep(60)
    await reset()

    await fetch(`${base}/fresh1`)
    await fetch(`${base}/fresh2`)

    stale.release()

    const staleResponse: Response = await stale.response
    const after: LogResponse = await fetchPlainLog()

    expect(staleResponse.status).toBe(404)
    expect(loggedPaths(after.entries)).toEqual(['/fresh1', '/fresh2'])
  }, 20000)
})
