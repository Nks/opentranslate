import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'
import {
  createInterface, type Interface,
} from 'node:readline'
import {
  createSign, generateKeyPairSync,
} from 'node:crypto'
import type { Sign } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import {
  afterAll, beforeAll, describe, expect, it,
} from 'vitest'

const serverPath: string = fileURLToPath(
  new URL('../../parity/fake-provider/server.ts', import.meta.url),
)

interface TestKeys {
  publicPem: string
  privatePem: string
}

interface LogResponse {
  entries: Array<Record<string, unknown>>
  next: number
}

let child: ChildProcessWithoutNullStreams
let base: string = ''

const keys: TestKeys = generateTestKeys()

function generateTestKeys(): TestKeys {
  const generated: ReturnType<typeof generateKeyPairSync> = generateKeyPairSync('rsa', {
    modulusLength: 2048,
  })

  return {
    publicPem: generated.publicKey.export({
      type: 'spki',
      format: 'pem',
    }).toString(),
    privatePem: generated.privateKey.export({
      type: 'pkcs8',
      format: 'pem',
    }).toString(),
  }
}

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

function base64url(text: string): string {
  return Buffer.from(text, 'utf8').toString('base64url')
}

function signedAssertion(): string {
  const header: string = base64url(JSON.stringify({
    alg: 'RS256',
    typ: 'JWT',
  }))
  const payload: string = base64url(JSON.stringify({
    iss: 'fake-service-account@fake-project.iam.googleapis.com',
    scope: 'https://www.googleapis.com/auth/cloud-translation',
    aud: 'https://oauth2.googleapis.com/token',
    iat: 1700000000,
    exp: 1700003600,
  }))
  const signer: Sign = createSign('RSA-SHA256')

  signer.update(`${header}.${payload}`)

  return `${header}.${payload}.${signer.sign(keys.privatePem).toString('base64url')}`
}

async function postRoutes(routes: unknown[]): Promise<number> {
  const response: Response = await fetch(`${base}/__routes`, {
    method: 'POST',
    body: JSON.stringify({
      routes,
    }),
  })

  return response.status
}

async function postJwtKey(payload: unknown): Promise<number> {
  const response: Response = await fetch(`${base}/__jwt_key`, {
    method: 'POST',
    body: JSON.stringify(payload),
  })

  return response.status
}

async function reset(): Promise<void> {
  const response: Response = await fetch(`${base}/__reset`, { method: 'POST' })

  expect(response.status).toBe(200)
}

async function fetchLog(since: number): Promise<LogResponse> {
  const response: Response = await fetch(`${base}/__log?since=${String(since)}`)

  return await response.json()
}

async function postToken(): Promise<void> {
  const response: Response = await fetch(`${base}/token`, {
    method: 'POST',
    body: new URLSearchParams({
      grant_type: 'urn:ietf:params:oauth:grant-type:jwt-bearer',
      assertion: signedAssertion(),
    }),
  })

  expect(response.status).toBe(200)
}

function tokenRoute(): Record<string, unknown> {
  return {
    match: 'POST /token',
    status: 200,
    headers: {},
    body: {
      access_token: 'fake-access-token',
      expires_in: 3600,
    },
  }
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

describe('fake provider late jwt key registration', (): void => {
  it('registers a public key through /__jwt_key so token entries verify', async (): Promise<void> => {
    await reset()
    expect(await postRoutes([tokenRoute()])).toBe(200)

    await postToken()
    expect((await fetchLog(0)).entries[0]?.['sig_ok']).toBeNull()

    expect(await postJwtKey({
      jwt_public_key: keys.publicPem,
    })).toBe(200)

    await postToken()

    const log: LogResponse = await fetchLog(0)

    expect(log.entries.length).toBe(2)
    expect(log.entries[1]?.['sig_ok']).toBe(true)
  })

  it('rejects an unparseable key on /__jwt_key with 400', async (): Promise<void> => {
    expect(await postJwtKey({
      jwt_public_key: 'not a pem',
    })).toBe(400)
  })

  it('clears the jwt key when routes are replaced without one', async (): Promise<void> => {
    await reset()
    expect(await postJwtKey({
      jwt_public_key: keys.publicPem,
    })).toBe(200)
    expect(await postRoutes([tokenRoute()])).toBe(200)

    await postToken()

    expect((await fetchLog(0)).entries[0]?.['sig_ok']).toBeNull()
  })
})
