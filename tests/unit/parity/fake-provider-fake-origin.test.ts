import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'
import {
  createInterface, type Interface,
} from 'node:readline'
import { fileURLToPath } from 'node:url'
import {
  afterAll, beforeAll, describe, expect, it,
} from 'vitest'
import { FAKE_ORIGIN_TOKEN } from '@tests/parity/fake-provider/routes.ts'

const serverPath: string = fileURLToPath(
  new URL('../../parity/fake-provider/server.ts', import.meta.url),
)

let child: ChildProcessWithoutNullStreams
let base: string = ''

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

function routeFor(
  match: string,
  body: unknown,
  extra: Record<string, unknown> = {},
): Record<string, unknown> {
  return {
    match,
    status: 200,
    headers: {},
    body,
    ...extra,
  }
}

async function applyRoutes(routes: unknown[]): Promise<void> {
  const response: Response = await fetch(`${base}/__routes`, {
    method: 'POST',
    body: JSON.stringify({
      routes,
    }),
  })

  expect(response.status).toBe(200)
}

async function bodyText(path: string): Promise<string> {
  const response: Response = await fetch(`${base}${path}`)

  return await response.text()
}

describe('fake provider origin token', (): void => {
  beforeAll(async (): Promise<void> => {
    child = spawn(process.execPath, [serverPath])

    const portLine: string = await readFirstLine(child)
    const port: unknown = (JSON.parse(portLine) as Record<string, unknown>).port

    base = `http://127.0.0.1:${String(port)}`
  })

  afterAll((): void => {
    child.stdin.end()
    child.kill('SIGTERM')
  })

  it('replaces the token inside a json body with the fake origin', async (): Promise<void> => {
    await applyRoutes([
      routeFor('GET /json-token', {
        translatedFileUrl: `${FAKE_ORIGIN_TOKEN}/download_file/out1`,
      }),
    ])

    const body: Record<string, unknown> = JSON.parse(await bodyText('/json-token'))

    expect(body.translatedFileUrl).toBe(`${base}/download_file/out1`)
  })

  it('replaces the token inside a raw body', async (): Promise<void> => {
    await applyRoutes([
      routeFor(
        'GET /raw-token',
        `fetch ${FAKE_ORIGIN_TOKEN}/download_file/out2`,
        {
          raw: true,
        },
      ),
    ])

    expect(await bodyText('/raw-token')).toBe(`fetch ${base}/download_file/out2`)
  })

  it('replaces the token before gzip encoding', async (): Promise<void> => {
    await applyRoutes([
      routeFor(
        'GET /gzip-token',
        `url=${FAKE_ORIGIN_TOKEN}/download_file/out3`,
        {
          raw: true,
          gzip: true,
        },
      ),
    ])

    expect(await bodyText('/gzip-token')).toBe(`url=${base}/download_file/out3`)
  })

  it('leaves bodies without the token untouched', async (): Promise<void> => {
    await applyRoutes([
      routeFor('GET /plain', {
        translatedText: 'Hola',
      }),
    ])

    expect(JSON.parse(await bodyText('/plain'))).toEqual({
      translatedText: 'Hola',
    })
  })
})
