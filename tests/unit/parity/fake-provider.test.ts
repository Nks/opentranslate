import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'
import {
  createInterface, type Interface,
} from 'node:readline'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import {
  afterAll, beforeAll, describe, expect, it,
} from 'vitest'

const serverPath: string = fileURLToPath(
  new URL('../../parity/fake-provider/server.ts', import.meta.url),
)

interface MultipartPart {
  name: string
  filename: string | null
  content_type: string | null
  size: number
  sha256: string
}

interface LogEntry {
  auth: boolean
  multipart?: MultipartPart[]
  [field: string]: unknown
}

interface LogResponse {
  entries: LogEntry[]
  next: number
}
let child: ChildProcessWithoutNullStreams
let base: string = ''
let firstPortLine: string = ''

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

function routeFor(match: string, body: unknown): Record<string, unknown> {
  return {
    match,
    status: 200,
    headers: {},
    body,
  }
}

function logEntry(method: string, path: string, extra: Record<string, unknown>): object {
  return {
    method,
    path,
    host: base.slice('http://'.length),
    query: {},
    headers: {},
    auth: false,
    ...extra,
  }
}

function part(
  name: string,
  filename: string | null,
  contentType: string | null,
  content: Uint8Array,
): MultipartPart {
  return {
    name,
    filename,
    content_type: contentType,
    size: content.byteLength,
    sha256: createHash('sha256').update(content).digest('hex'),
  }
}

async function postRoutes(routes: unknown[]): Promise<void> {
  const response: Response = await fetch(`${base}/__routes`, {
    method: 'POST',
    body: JSON.stringify({ routes }),
  })

  expect(response.status).toBe(200)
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
  firstPortLine = await readFirstLine(child)
  const parsed: { port: number } = JSON.parse(firstPortLine)

  base = `http://127.0.0.1:${parsed.port}`
})

afterAll(async (): Promise<void> => {
  child.kill('SIGTERM')
  await waitForExit(child)
})

describe('fake provider server', (): void => {
  it('prints exactly the port line first', async (): Promise<void> => {
    expect(firstPortLine).toMatch(/^\{"port":\d+\}$/)
  })

  it('honors routed status, gzip, raw bodies and delay_ms', async (): Promise<void> => {
    await reset()
    await postRoutes([
      {
        match: 'GET /hello',
        status: 201,
        headers: { 'X-Fake': 'on' },
        body: { ok: true },
      },
      {
        ...routeFor('GET /gz', { compressed: true }),
        gzip: true,
      },
      {
        ...routeFor('GET /file', 'Bonjour le monde'),
        raw: true,
        headers: { 'content-type': 'application/octet-stream' },
      },
      {
        ...routeFor('GET /slow', { slow: true }),
        delay_ms: 150,
      },
    ])

    const hello: Response = await fetch(`${base}/hello?target=es`)
    const gzipped: Response = await fetch(`${base}/gz`)
    const rawFile: Response = await fetch(`${base}/file`)

    expect(hello.status).toBe(201)
    expect(hello.headers.get('x-fake')).toBe('on')
    expect(await hello.json()).toEqual({ ok: true })
    expect(gzipped.headers.get('content-encoding')).toBe('gzip')
    expect(await gzipped.json()).toEqual({ compressed: true })
    expect(await rawFile.text()).toBe('Bonjour le monde')

    const started: number = Date.now()

    expect((await fetch(`${base}/slow`)).status).toBe(200)
    expect(Date.now() - started).toBeGreaterThanOrEqual(120)
  })

  it('logs unmatched requests and auth from headers and query', async (): Promise<void> => {
    await reset()
    await postRoutes([routeFor('GET /a', { a: true })])

    const missing: Response = await fetch(`${base}/missing`)
    const missingBody: { error: string } = await missing.json()

    await fetch(`${base}/a`, { headers: { Authorization: 'Bearer tok' } })
    await fetch(`${base}/a?key=a%20b`)

    const after: LogResponse = await fetchLog(0)

    expect(missing.status).toBe(404)
    expect(missingBody.error).toBe('fake: no route')
    expect(after.entries).toEqual([
      logEntry('GET', '/missing', { body_text: '' }),
      logEntry('GET', '/a', {
        headers: { authorization: 'Bearer tok' },
        auth: true,
        body_text: '',
      }),
      logEntry('GET', '/a', {
        query: { key: 'a b' },
        auth: true,
        body_text: '',
      }),
    ])
  })

  it('logs urlencoded pairs in order and json bodies parsed', async (): Promise<void> => {
    await reset()
    await postRoutes([
      routeFor('POST /translate', { translatedText: 'Hola' }),
      routeFor('POST /thing', { ok: true }),
    ])

    await fetch(`${base}/translate`, {
      method: 'POST',
      headers: { 'content-type': 'application/x-www-form-urlencoded' },
      body: 'q=Hello+world&target=es&api_key=k1',
    })
    await fetch(`${base}/thing`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: '{"q":"x"}',
    })

    const after: LogResponse = await fetchLog(0)

    expect(after.entries).toEqual([
      logEntry('POST', '/translate', {
        headers: { 'content-type': 'application/x-www-form-urlencoded' },
        auth: true,
        body_form: ['q=Hello world', 'target=es', 'api_key=k1'],
      }),
      logEntry('POST', '/thing', {
        headers: { 'content-type': 'application/json' },
        body_json: { q: 'x' },
      }),
    ])
  })

  it('summarizes multipart bodies structurally', async (): Promise<void> => {
    await reset()
    await postRoutes([routeFor('POST /upload', { ok: true })])

    const fileBytes: Uint8Array<ArrayBuffer> = new TextEncoder().encode('Bonjour le monde')
    const form: FormData = new FormData()
    form.set('file', new File([fileBytes], 'notes.txt', { type: 'text/plain' }))
    form.set('api_key', 'k9')
    await fetch(`${base}/upload`, {
      method: 'POST',
      body: form,
    })

    const after: LogResponse = await fetchLog(0)
    expect(after.entries[0]?.auth).toBe(true)
    expect(after.entries[0]?.multipart).toEqual([
      part('file', 'notes.txt', 'text/plain', fileBytes),
      part('api_key', null, null, new TextEncoder().encode('k9')),
    ])
  })

  it('replaces routes and pages the log with since', async (): Promise<void> => {
    await reset()
    await postRoutes([routeFor('GET /one', { one: true })])

    await fetch(`${base}/one`)
    await postRoutes([routeFor('GET /two', { two: true })])

    const gone: Response = await fetch(`${base}/one`)
    const fresh: Response = await fetch(`${base}/two`)
    const after: LogResponse = await fetchLog(0)

    expect(gone.status).toBe(404)
    expect(fresh.status).toBe(200)
    expect(after.entries.length).toBe(3)

    await fetch(`${base}/two`)

    const paged: LogResponse = await fetchLog(3)
    expect(paged.entries.length).toBe(1)
    expect(paged.next).toBe(4)
    expect((await fetchLog(4)).entries).toEqual([])
  })

  it('exits on SIGTERM and when stdin closes', async (): Promise<void> => {
    const termChild: ChildProcessWithoutNullStreams = startFake()
    const pipeChild: ChildProcessWithoutNullStreams = startFake()

    const termExit: Promise<number | null> = waitForExit(termChild)
    const pipeExit: Promise<number | null> = waitForExit(pipeChild)

    await Promise.all([readFirstLine(termChild), readFirstLine(pipeChild)])

    termChild.kill('SIGTERM')
    pipeChild.stdin.end()

    expect(await termExit).toBe(0)
    expect(await pipeExit).toBe(0)
  }, 60000)
})
