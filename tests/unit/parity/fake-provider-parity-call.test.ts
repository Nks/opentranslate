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

async function reset(): Promise<void> {
  const response: Response = await fetch(`${base}/__reset`, {
    method: 'POST',
  })

  expect(response.status).toBe(200)
}

async function fetchLog(since: number): Promise<LogResponse> {
  const response: Response = await fetch(`${base}/__log?since=${String(since)}`)

  return await response.json()
}

function logEntry(extra: Record<string, unknown>): object {
  return {
    method: 'GET',
    path: '/called',
    host: base.slice('http://'.length),
    query: {},
    headers: {},
    auth: false,
    body_text: '',
    ...extra,
  }
}

beforeAll(async (): Promise<void> => {
  child = startFake()

  const portLine: string = await readFirstLine(child)
  const parsed: { port: number } = JSON.parse(portLine)

  base = `http://127.0.0.1:${String(parsed.port)}`
})

afterAll(async (): Promise<void> => {
  child.kill('SIGTERM')
  await waitForExit(child)
})

describe('fake provider parity call attribution', (): void => {
  it('records the x-parity-call header as call and keeps it out of the logged headers', async (): Promise<void> => {
    await reset()

    const missing: Response = await fetch(`${base}/called`, {
      headers: {
        'x-parity-call': '7',
      },
    })

    expect(missing.status).toBe(404)

    await fetch(`${base}/called`)
    await fetch(`${base}/called`, {
      headers: {
        'x-parity-call': 'not-a-number',
      },
    })

    const after: LogResponse = await fetchLog(0)

    expect(after.entries).toEqual([
      logEntry({
        call: 7,
      }),
      logEntry({}),
      logEntry({}),
    ])
    expect(after.entries[0]?.headers).toEqual({})
  })

  it('records the x-parity-host header as host and keeps it out of the logged headers', async (): Promise<void> => {
    await reset()

    await fetch(`${base}/called`, {
      headers: {
        'x-parity-host': 'translation.googleapis.com',
      },
    })
    await fetch(`${base}/called`)

    const after: LogResponse = await fetchLog(0)

    expect(after.entries).toEqual([
      logEntry({
        host: 'translation.googleapis.com',
      }),
      logEntry({}),
    ])
    expect(after.entries[0]?.headers).toEqual({})
  })
})
