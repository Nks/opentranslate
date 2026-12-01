import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'
import {
  createInterface, type Interface,
} from 'node:readline'
import {
  createSign, generateKeyPairSync,
} from 'node:crypto'
import { fileURLToPath } from 'node:url'
import {
  afterAll, beforeAll, describe, expect, it,
} from 'vitest'
import {
  field, readString,
} from '@tests/parity/oracle/protocol'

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

interface TestKeys {
  publicPem: string
  privatePem: string
}

let child: ChildProcessWithoutNullStreams
let base: string = ''
let hostText: string = ''

const keys: TestKeys = generateTestKeys()
const otherKeys: TestKeys = generateTestKeys()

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

async function reset(): Promise<void> {
  const response: Response = await fetch(`${base}/__reset`, {
    method: 'POST',
  })

  expect(response.status).toBe(200)
}

async function postScript(payload: unknown): Promise<Response> {
  return await fetch(`${base}/__routes`, {
    method: 'POST',
    body: JSON.stringify(payload),
  })
}

async function fetchLog(since: number): Promise<LogResponse> {
  const response: Response = await fetch(`${base}/__log?since=${String(since)}`)

  return await response.json()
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

function base64url(text: string): string {
  return Buffer.from(text, 'utf8').toString('base64url')
}

function signedAssertion(keysPair: TestKeys, signature: string | null): string {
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
  let signatureText: string = signature ?? ''

  if (signature === null) {
    const signer = createSign('RSA-SHA256')

    signer.update(`${header}.${payload}`)
    signatureText = signer.sign(keysPair.privatePem).toString('base64url')
  }

  return `${header}.${payload}.${signatureText}`
}

async function postToken(assertion: string | null): Promise<void> {
  const form: URLSearchParams = new URLSearchParams({
    grant_type: 'urn:ietf:params:oauth:grant-type:jwt-bearer',
  })

  if (assertion !== null) {
    form.set('assertion', assertion)
  }

  const response: Response = await fetch(`${base}/token`, {
    method: 'POST',
    body: form,
  })

  expect(response.status).toBe(200)
}

beforeAll(async (): Promise<void> => {
  child = startFake()

  const portLine: string = await readFirstLine(child)
  const parsed: { port: number } = JSON.parse(portLine)

  base = `http://127.0.0.1:${String(parsed.port)}`
  hostText = `127.0.0.1:${String(parsed.port)}`
})

afterAll(async (): Promise<void> => {
  child.kill('SIGTERM')
  await waitForExit(child)
})

describe('fake provider RS256 assertion check', (): void => {
  it('logs sig_ok null when the routes body carries no public key', async (): Promise<void> => {
    await reset()
    expect((await postScript({
      routes: [tokenRoute()],
    })).status).toBe(200)

    const assertion: string = signedAssertion(keys, null)

    await postToken(assertion)

    const log: LogResponse = await fetchLog(0)
    const entry: LogEntry | undefined = log.entries[0]

    expect(log.entries.length).toBe(1)
    expect(entry?.['sig_ok']).toBeNull()
    expect(entry?.['host']).toBe(hostText)
    expect(entry?.['method']).toBe('POST')
    expect(entry?.['path']).toBe('/token')
    expect(entry?.['auth']).toBe(false)
    expect(entry?.['headers']).toEqual({
      'content-type': 'application/x-www-form-urlencoded',
    })
    expect(entry?.['body_form']).toEqual([
      'grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer',
      `assertion=${assertion}`,
    ])
  })

  it('logs sig_ok true for an assertion signed with the posted key', async (): Promise<void> => {
    await reset()
    expect((await postScript({
      routes: [tokenRoute()],
      jwt_public_key: keys.publicPem,
    })).status).toBe(200)

    await postToken(signedAssertion(keys, null))

    const log: LogResponse = await fetchLog(0)

    expect(log.entries[0]?.['sig_ok']).toBe(true)
  })

  it('logs sig_ok false for a tampered, empty or malformed signature', async (): Promise<void> => {
    const valid: string = signedAssertion(keys, null)
    const segments: string[] = valid.split('.')
    const tampered: string = `${segments[0]}.${segments[1]}.${segments[2]?.slice(0, -2) ?? ''}xx`

    await reset()
    expect((await postScript({
      routes: [tokenRoute()],
      jwt_public_key: otherKeys.publicPem,
    })).status).toBe(200)

    await postToken(valid)
    await postToken(tampered)
    await postToken(`${segments[0]}.${segments[1]}.`)
    await postToken('not-a-jwt')

    const log: LogResponse = await fetchLog(0)

    expect(log.entries.map((entry: LogEntry): unknown => entry['sig_ok'])).toEqual([
      false,
      false,
      false,
      false,
    ])
  })

  it('logs sig_ok false when the token request carries no assertion at all', async (): Promise<void> => {
    await reset()
    expect((await postScript({
      routes: [tokenRoute()],
      jwt_public_key: keys.publicPem,
    })).status).toBe(200)

    await postToken(null)

    const log: LogResponse = await fetchLog(0)

    expect(log.entries[0]?.['sig_ok']).toBe(false)
    expect(log.entries[0]?.['body_form']).toEqual([
      'grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer',
    ])
  })

  it('rejects a routes body whose jwt_public_key cannot be parsed', async (): Promise<void> => {
    const response: Response = await postScript({
      routes: [tokenRoute()],
      jwt_public_key: 'not a pem',
    })

    expect(response.status).toBe(400)

    const errorBody: unknown = await response.json()

    expect(readString(field(errorBody, 'error'))).toBe('fake: invalid jwt public key')
  })

  it('leaves sig_ok off entries that are not token requests', async (): Promise<void> => {
    await reset()
    expect((await postScript({
      routes: [{
        match: 'GET /other',
        status: 200,
        headers: {},
        body: {
          ok: true,
        },
      }],
      jwt_public_key: keys.publicPem,
    })).status).toBe(200)

    await fetch(`${base}/other`)

    const log: LogResponse = await fetchLog(0)
    const entry: LogEntry = log.entries[0] ?? {}

    expect(Object.keys(entry)).not.toContain('sig_ok')
    expect(entry['host']).toBe(hostText)
  })
})
