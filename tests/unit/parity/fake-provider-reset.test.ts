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

interface LogEntry {
  [field: string]: unknown
}

interface LogResponse {
  entries: LogEntry[]
  next: number
}

interface RoutesResult {
  status: number
  error: string
}

let child: ChildProcessWithoutNullStreams
let base: string = ''

function startFake(): ChildProcessWithoutNullStreams {
  return spawn(process.execPath, [serverPath])
}

async function readFirstLine(target: ChildProcessWithoutNullStreams): Promise<string> {
  const reader: Interface = createInterface({
    input: target.stdout,
  })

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

async function postRoutes(script: unknown): Promise<RoutesResult> {
  const response: Response = await fetch(`${base}/__routes`, {
    method: 'POST',
    body: JSON.stringify(script),
  })
  const parsed: { error?: string } = await response.json()

  return {
    status: response.status,
    error: parsed.error ?? '',
  }
}

async function reset(): Promise<void> {
  const response: Response = await fetch(`${base}/__reset`, { method: 'POST' })

  expect(response.status).toBe(200)
}

async function fetchLog(since: number): Promise<LogResponse> {
  const response: Response = await fetch(`${base}/__log?since=${String(since)}`)

  return await response.json()
}

function routeFixture(match: string, body: unknown): Record<string, unknown> {
  return {
    match,
    status: 200,
    headers: {},
    body,
  }
}

function resetRoute(match: string, times?: number): Record<string, unknown> {
  return {
    match,
    reset: true,
    ...(times === undefined ? {} : { times }),
  }
}

async function postExpectingNetworkFailure(path: string, body: string): Promise<void> {
  let failure: unknown = null

  try {
    await fetch(`${base}${path}`, {
      method: 'POST',
      headers: { 'content-type': 'application/x-www-form-urlencoded' },
      body,
    })
  } catch (err: unknown) {
    failure = err
  }

  expect(failure).toBeInstanceOf(TypeError)
}

beforeAll(async (): Promise<void> => {
  child = startFake()

  const portLine: string = await readFirstLine(child)
  const parsed: { port: number } = JSON.parse(portLine)

  base = `http://127.0.0.1:${String(parsed.port)}`
}, 30000)

afterAll(async (): Promise<void> => {
  child.kill('SIGTERM')
  await waitForExit(child)
}, 15000)

describe('fake provider reset routes', (): void => {
  it('destroys the connection on a reset route and still logs the request', async (): Promise<void> => {
    await reset()
    expect((await postRoutes({
      routes: [resetRoute('POST /gone')],
    })).status).toBe(200)

    await postExpectingNetworkFailure('/gone', 'q=Hi')

    const log: LogResponse = await fetchLog(0)

    expect(log.entries.length).toBe(1)
    expect(log.entries[0]?.['method']).toBe('POST')
    expect(log.entries[0]?.['path']).toBe('/gone')
    expect(log.entries[0]?.['body_form']).toEqual(['q=Hi'])
  })

  it('keeps rejecting while the reset route is not exhausted', async (): Promise<void> => {
    await reset()
    expect((await postRoutes({
      routes: [resetRoute('POST /down', 2)],
    })).status).toBe(200)

    await postExpectingNetworkFailure('/down', 'first=1')
    await postExpectingNetworkFailure('/down', 'second=1')

    const recovered: Response = await fetch(`${base}/down`, {
      method: 'POST',
      body: 'third=1',
    })

    expect(recovered.status).toBe(404)

    const log: LogResponse = await fetchLog(0)

    expect(log.entries.length).toBe(3)
    expect(log.entries.map((entry: LogEntry): unknown => entry['path'])).toEqual([
      '/down',
      '/down',
      '/down',
    ])
  })

  it('falls through to the next route once the reset route is exhausted', async (): Promise<void> => {
    await reset()
    expect((await postRoutes({
      routes: [
        resetRoute('POST /retry', 1),
        routeFixture('POST /retry', {
          ok: true,
        }),
      ],
    })).status).toBe(200)

    await postExpectingNetworkFailure('/retry', 'q=Hi')

    const second: Response = await fetch(`${base}/retry`, {
      method: 'POST',
      body: 'q=Hi',
    })

    expect(second.status).toBe(200)
    expect((await fetchLog(0)).entries.length).toBe(2)
  })

  it('rejects a reset route without a usable match with 400', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes({
      routes: [resetRoute('/nospace')],
    })

    expect(result.status).toBe(400)
    expect(result.error).toBe('fake: invalid route')
  })

  it('rejects reset false without a status with 400', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes({
      routes: [
        {
          match: 'GET /x',
          reset: false,
        },
      ],
    })

    expect(result.status).toBe(400)
    expect(result.error).toBe('fake: invalid route')
  })
})
