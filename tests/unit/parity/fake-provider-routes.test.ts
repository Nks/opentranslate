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

interface RoutesResult {
  status: number
  error: string
}

interface LogResponse {
  entries: Array<Record<string, unknown>>
  next: number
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

function routeFixture(match: string, body: unknown): Record<string, unknown> {
  return {
    match,
    status: 200,
    headers: {},
    body,
  }
}

function routeWithStatus(match: string, status: number): Record<string, unknown> {
  return {
    match,
    status,
    headers: {},
    body: {},
  }
}

function postRaw(text: string): Promise<RoutesResult> {
  return fetch(`${base}/__routes`, {
    method: 'POST',
    body: text,
  }).then(readRoutesResult)
}

async function readRoutesResult(response: Response): Promise<RoutesResult> {
  const parsed: { error?: string } = await response.json()

  return {
    status: response.status,
    error: parsed.error ?? '',
  }
}

function postRoutes(routes: unknown[]): Promise<RoutesResult> {
  return fetch(`${base}/__routes`, {
    method: 'POST',
    body: JSON.stringify({ routes }),
  }).then(readRoutesResult)
}

async function reset(): Promise<void> {
  const response: Response = await fetch(`${base}/__reset`, { method: 'POST' })

  expect(response.status).toBe(200)
}

async function fetchLog(since: number): Promise<LogResponse> {
  const response: Response = await fetch(`${base}/__log?since=${since}`)

  return await response.json()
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

describe('fake provider routes', (): void => {
  it('logs only the media type for a multipart content-type', async (): Promise<void> => {
    await reset()
    await postRoutes([routeFixture('POST /upload', { ok: true })])

    const form: FormData = new FormData()

    form.set('file', new File([new Uint8Array([1, 2, 3])], 'doc.bin', { type: 'text/plain' }))

    await fetch(`${base}/upload`, {
      method: 'POST',
      body: form,
    })

    const after: LogResponse = await fetchLog(0)

    expect(after.entries[0]?.headers).toEqual({ 'content-type': 'multipart/form-data' })
  })

  it('logs a lowercased media type without parameters', async (): Promise<void> => {
    await reset()
    await postRoutes([routeFixture('POST /thing', { ok: true })])

    await fetch(`${base}/thing`, {
      method: 'POST',
      headers: { 'Content-Type': 'Application/Json; charset=UTF-8' },
      body: '{"q":"x"}',
    })

    const after: LogResponse = await fetchLog(0)

    expect(after.entries[0]?.headers).toEqual({ 'content-type': 'application/json' })
  })

  it('logs repeated query keys as arrays in arrival order', async (): Promise<void> => {
    await reset()
    await fetch(`${base}/q?tag=a&tag=b&keep=1&tag=c`)

    const after: LogResponse = await fetchLog(0)

    expect(after.entries[0]?.query).toEqual({
      tag: ['a', 'b', 'c'],
      keep: '1',
    })
  })

  it('rejects a status outside 100 to 599 or not an integer with 400', async (): Promise<void> => {
    const low: RoutesResult = await postRoutes([routeWithStatus('GET /x', 99)])
    const high: RoutesResult = await postRoutes([routeWithStatus('GET /x', 600)])
    const fractional: RoutesResult = await postRoutes([routeWithStatus('GET /x', 204.5)])

    expect(low.status).toBe(400)
    expect(low.error).toBe('fake: invalid route')
    expect(high.status).toBe(400)
    expect(high.error).toBe('fake: invalid route')
    expect(fractional.status).toBe(400)
    expect(fractional.error).toBe('fake: invalid route')
  })

  it('accepts boundary statuses 100 and 599', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes([
      routeWithStatus('GET /min', 100),
      routeWithStatus('GET /max', 599),
    ])

    expect(result.status).toBe(200)
    expect(result.error).toBe('')
  })

  it('rejects an unparseable routes body with 400', async (): Promise<void> => {
    const result: RoutesResult = await postRaw('not json at all')

    expect(result.status).toBe(400)
    expect(result.error).toBe('fake: invalid routes body')
  })

  it('rejects a routes body without a routes array with 400', async (): Promise<void> => {
    const empty: RoutesResult = await postRaw('{}')
    const object: RoutesResult = await postRaw('{"routes": {"a": 1}}')

    expect(empty.status).toBe(400)
    expect(empty.error).toBe('fake: invalid routes body')
    expect(object.status).toBe(400)
    expect(object.error).toBe('fake: invalid routes body')
  })

  it('answers an exhausted times route with the next matching route', async (): Promise<void> => {
    await reset()
    await postRoutes([
      {
        ...routeWithStatus('POST /retry', 503),
        times: 2,
      },
      routeFixture('POST /retry', { ok: true }),
    ])

    const first: Response = await fetch(`${base}/retry`, { method: 'POST' })
    const second: Response = await fetch(`${base}/retry`, { method: 'POST' })
    const third: Response = await fetch(`${base}/retry`, { method: 'POST' })

    expect(first.status).toBe(503)
    expect(second.status).toBe(503)
    expect(third.status).toBe(200)
    expect((await fetchLog(0)).entries.length).toBe(3)
  })

  it('answers no route once the only matching route is exhausted', async (): Promise<void> => {
    await reset()
    await postRoutes([
      {
        ...routeFixture('POST /once', { ok: true }),
        times: 1,
      },
    ])

    const first: Response = await fetch(`${base}/once`, { method: 'POST' })
    const second: Response = await fetch(`${base}/once`, { method: 'POST' })

    expect(first.status).toBe(200)
    expect(second.status).toBe(404)
    expect(await second.json()).toEqual({ error: 'fake: no route' })
  })

  it('resets times counters when the same routes are posted again', async (): Promise<void> => {
    const script: unknown[] = [
      {
        ...routeFixture('POST /token', { ok: true }),
        times: 1,
      },
    ]

    await reset()
    await postRoutes(script)

    expect((await fetch(`${base}/token`, { method: 'POST' })).status).toBe(200)

    await postRoutes(script)

    const again: Response = await fetch(`${base}/token`, { method: 'POST' })
    const gone: Response = await fetch(`${base}/token`, { method: 'POST' })

    expect(again.status).toBe(200)
    expect(gone.status).toBe(404)
  })

  it('rejects times that is not a positive integer with 400', async (): Promise<void> => {
    const zero: RoutesResult = await postRoutes([
      {
        ...routeFixture('GET /x', {}),
        times: 0,
      },
    ])
    const fractional: RoutesResult = await postRoutes([
      {
        ...routeFixture('GET /x', {}),
        times: 1.5,
      },
    ])
    const text: RoutesResult = await postRoutes([
      {
        ...routeFixture('GET /x', {}),
        times: '2',
      },
    ])

    expect(zero.status).toBe(400)
    expect(zero.error).toBe('fake: invalid route')
    expect(fractional.status).toBe(400)
    expect(text.status).toBe(400)
  })
})
