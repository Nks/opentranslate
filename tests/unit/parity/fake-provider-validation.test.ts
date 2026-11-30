import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'
import {
  createInterface, type Interface,
} from 'node:readline'
import { readFileSync } from 'node:fs'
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

async function sleep(milliseconds: number): Promise<void> {
  await new Promise<void>((resolve: () => void): void => {
    setTimeout(resolve, milliseconds)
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

async function postRoutes(routes: unknown[]): Promise<RoutesResult> {
  const response: Response = await fetch(`${base}/__routes`, {
    method: 'POST',
    body: JSON.stringify({ routes }),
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
  const response: Response = await fetch(`${base}/__log?since=${since}`)

  return await response.json()
}

beforeAll(async (): Promise<void> => {
  child = startFake()
  const firstLine: string = await readFirstLine(child)
  const parsed: { port: number } = JSON.parse(firstLine)

  base = `http://127.0.0.1:${parsed.port}`
})

afterAll(async (): Promise<void> => {
  child.kill('SIGTERM')
  await waitForExit(child)
})

describe('fake provider validation', (): void => {
  it('rejects a null route element with 400', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes([null])

    expect(result.status).toBe(400)
    expect(result.error).toBe('fake: invalid route')
  })

  it('rejects a route element that is not an object with 400', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes([7])

    expect(result.status).toBe(400)
    expect(result.error).toBe('fake: invalid route')
  })

  it('rejects a route that is missing status with 400', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes([
      {
        match: 'GET /x',
        body: {},
      },
    ])

    expect(result.status).toBe(400)
    expect(result.error).toBe('fake: invalid route')
  })

  it('rejects a route that is missing body with 400', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes([
      {
        match: 'GET /x',
        status: 200,
        headers: {},
      },
    ])

    expect(result.status).toBe(400)
    expect(result.error).toBe('fake: invalid route')
  })

  it('rejects a route without a method separator with 400', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes([
      {
        match: '/nospace',
        status: 200,
        headers: {},
        body: {},
      },
    ])

    expect(result.status).toBe(400)
    expect(result.error).toBe('fake: invalid route')
  })

  it('accepts a raw route that is missing body', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes([
      {
        match: 'GET /x',
        status: 200,
        headers: {},
        raw: true,
      },
    ])

    expect(result.status).toBe(200)
  })

  it('keeps the active routes when a replacement is rejected', async (): Promise<void> => {
    await postRoutes([routeFixture('GET /keep', { kept: true })])

    const rejected: RoutesResult = await postRoutes([null])
    const kept: Response = await fetch(`${base}/keep`)

    expect(rejected.status).toBe(400)
    expect(kept.status).toBe(200)
  })

  it('logs overlapping requests in arrival order and pages only completed entries', async (): Promise<void> => {
    await reset()

    const ok: RoutesResult = await postRoutes([
      routeFixture('POST /slow', { slow: true }),
      routeFixture('POST /fast', { fast: true }),
    ])

    expect(ok.status).toBe(200)

    const slowBody: ReadableStream<Uint8Array> = new ReadableStream<Uint8Array>({
      start(controller: ReadableStreamDefaultController<Uint8Array>): void {
        controller.enqueue(new TextEncoder().encode('{"q":"'))

        setTimeout((): void => {
          controller.enqueue(new TextEncoder().encode('slow"}'))
          controller.close()
        }, 250)
      },
    })

    const slowRequest: RequestInit & { duplex: 'half' } = {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: slowBody,
      duplex: 'half',
    }

    const slowStarted: Promise<Response> = fetch(`${base}/slow`, slowRequest)

    await sleep(60)

    const fast: Response = await fetch(`${base}/fast`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: '{"q":"fast"}',
    })

    expect(fast.status).toBe(200)

    const during: LogResponse = await fetchLog(0)

    expect(during.entries).toEqual([])
    expect(during.next).toBe(0)

    const slow: Response = await slowStarted

    expect(slow.status).toBe(200)

    const after: LogResponse = await fetchLog(0)

    expect(after.entries.length).toBe(2)
    expect(after.entries[0]?.path).toBe('/slow')
    expect(after.entries[1]?.path).toBe('/fast')
    expect(after.next).toBe(2)
  })

  it('keeps a mixed-case content-type from route headers without adding a default', async (): Promise<void> => {
    const result: RoutesResult = await postRoutes([
      {
        ...routeFixture('GET /markdown', { ok: true }),
        headers: { 'Content-Type': 'text/markdown' },
      },
    ])

    expect(result.status).toBe(200)

    const response: Response = await fetch(`${base}/markdown`)

    expect(response.headers.get('content-type')).toBe('text/markdown')
  })

  it('annotates the server variable with the Server type', (): void => {
    const source: string = readFileSync(serverPath, 'utf8')

    expect(source).toMatch(/const server: Server = createServer\(/)
  })
})
