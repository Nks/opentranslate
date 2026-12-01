import { createHash } from 'node:crypto'
import type { IncomingMessage } from 'node:http'
import {
  verifyRs256Assertion,
} from './jwt-verify.ts'

export interface MultipartPart {
  name: string
  filename: string | null
  content_type: string | null
  size: number
  sha256: string
}

export type RequestBody =
  | { body_form: string[] }
  | { body_json: unknown }
  | { multipart: MultipartPart[] }
  | { body_text: string }

export type LogQuery = Record<string, string | string[]>

export type LogEntry = {
  method: string
  path: string
  host: string
  query: LogQuery
  headers: Record<string, string>
  auth: boolean
  call?: number
  sig_ok?: boolean | null
} & RequestBody

export interface LogSnapshot {
  entries: LogEntry[]
  next: number
}

export interface LogToken {
  generation: number
  slot: number
}

const settleCapMs: number = 5000
const settlePollMs: number = 25
const authNames: string[] = ['key', 'api_key']
const parityCallHeader: string = 'x-parity-call'
const parityHostHeader: string = 'x-parity-host'
const tokenPath: string = '/token'
const assertionPrefix: string = 'assertion='

function firstHeaderValue(raw: string | string[] | undefined): string | undefined {
  return Array.isArray(raw) ? raw[0] : raw
}

function parityCallOf(req: IncomingMessage): number | null {
  const text: string | undefined = firstHeaderValue(req.headers[parityCallHeader])

  if (text === undefined || !/^\d+$/.test(text)) {
    return null
  }

  return Number(text)
}

function requestHostOf(req: IncomingMessage): string {
  return firstHeaderValue(req.headers[parityHostHeader]) ?? req.headers.host ?? ''
}

function signatureOkOf(bodyField: RequestBody, jwtPublicKey: string | null): boolean | null {
  if (jwtPublicKey === null) {
    return null
  }

  if (!('body_form' in bodyField)) {
    return false
  }

  const pairs: string[] = bodyField.body_form
  const assertionPair: string | undefined = pairs.find(
    (pair: string): boolean => pair.startsWith(assertionPrefix),
  )

  if (assertionPair === undefined) {
    return false
  }

  return verifyRs256Assertion(assertionPair.slice(assertionPrefix.length), jwtPublicKey)
}

export function sleep(milliseconds: number): Promise<void> {
  return new Promise<void>((resolve: () => void): void => {
    setTimeout(resolve, milliseconds)
  })
}

export class FakeRequestLog {
  private entries: Array<LogEntry | null> = []
  private pending: number = 0
  private lastArrivalMs: number = Date.now()
  private generation: number = 0

  begin(): LogToken {
    this.lastArrivalMs = Date.now()
    this.pending += 1

    return {
      generation: this.generation,
      slot: this.entries.push(null) - 1,
    }
  }

  complete(token: LogToken, entry: LogEntry): void {
    if (token.generation !== this.generation) {
      return
    }

    this.pending -= 1

    if (token.slot < this.entries.length) {
      this.entries[token.slot] = entry
    }
  }

  abandon(token: LogToken): void {
    if (token.generation !== this.generation) {
      return
    }

    this.pending -= 1
  }

  clear(): void {
    this.entries = []
    this.pending = 0
    this.generation += 1
  }

  snapshot(since: number): LogSnapshot {
    const firstPending: number = this.entries.indexOf(null)
    const until: number = firstPending === -1 ? this.entries.length : firstPending
    const window: Array<LogEntry | null> = this.entries.slice(since, until)
    const ready: LogEntry[] = window.filter(
      (entry: LogEntry | null): entry is LogEntry => entry !== null,
    )

    return {
      entries: ready,
      next: firstPending === -1 ? this.entries.length : firstPending,
    }
  }

  async settle(settleMs: number): Promise<boolean> {
    const started: number = Date.now()

    for (;;) {
      if (this.pending === 0 && Date.now() - this.lastArrivalMs >= settleMs) {
        return true
      }

      if (Date.now() - started >= settleCapMs) {
        return false
      }

      await sleep(settlePollMs)
    }
  }
}

function normalizeQuery(searchParams: URLSearchParams): LogQuery {
  const query: LogQuery = {}

  for (const [name, value] of searchParams.entries()) {
    const existing: string | string[] | undefined = query[name]

    if (existing === undefined) {
      query[name] = value
    } else if (Array.isArray(existing)) {
      query[name] = [...existing, value]
    } else {
      query[name] = [existing, value]
    }
  }

  return query
}

function mediaTypeOnly(rawType: string): string {
  const separator: number = rawType.indexOf(';')
  const head: string = separator === -1 ? rawType : rawType.slice(0, separator)

  return head.trim().toLowerCase()
}

async function summarizeMultipart(form: FormData): Promise<MultipartPart[]> {
  const parts: MultipartPart[] = []

  for (const [name, value] of form.entries()) {
    const partBytes: Uint8Array = value instanceof File
      ? new Uint8Array(await value.arrayBuffer())
      : new TextEncoder().encode(value)

    parts.push({
      name,
      filename: value instanceof File ? value.name : null,
      content_type: value instanceof File ? value.type : null,
      size: partBytes.byteLength,
      sha256: createHash('sha256').update(partBytes).digest('hex'),
    })
  }

  return parts
}

function decodeFormPairs(text: string): string[] {
  const params: URLSearchParams = new URLSearchParams(text)

  return Array.from(
    params.entries(),
    ([name, value]: [string, string]): string => `${name}=${value}`,
  )
}

async function classifyBody(contentType: string, bytes: Buffer): Promise<RequestBody> {
  const text: string = bytes.toString('utf8')

  if (contentType.startsWith('application/x-www-form-urlencoded')) {
    return { body_form: decodeFormPairs(text) }
  }

  if (contentType.startsWith('application/json')) {
    try {
      return { body_json: JSON.parse(text) }
    } catch {
      return { body_text: text }
    }
  }

  if (contentType.startsWith('multipart/form-data')) {
    try {
      const form: FormData = await new Response(new Uint8Array(bytes), {
        headers: { 'content-type': contentType },
      }).formData()

      return { multipart: await summarizeMultipart(form) }
    } catch {
      return { body_text: text }
    }
  }

  return { body_text: text }
}

export async function buildLogEntry(
  req: IncomingMessage,
  method: string,
  url: URL,
  bodyBytes: Buffer,
  jwtPublicKey: string | null,
): Promise<LogEntry> {
  const contentType: string | undefined = req.headers['content-type']
  const authorization: string | undefined = req.headers.authorization
  const query: LogQuery = normalizeQuery(url.searchParams)
  const bodyField: RequestBody = await classifyBody(contentType ?? '', bodyBytes)
  const formNames: string[] = 'body_form' in bodyField
    ? bodyField.body_form.map((pair: string): string => pair.slice(0, pair.indexOf('=')))
    : 'multipart' in bodyField
      ? bodyField.multipart.map((part: MultipartPart): string => part.name)
      : []
  const auth: boolean = authorization !== undefined ||
    query.key !== undefined ||
    query.api_key !== undefined ||
    authNames.some((name: string): boolean => formNames.includes(name))
  const headers: Record<string, string> = {
    ...(contentType === undefined ? {} : { 'content-type': mediaTypeOnly(contentType) }),
    ...(authorization === undefined ? {} : { authorization }),
  }
  const call: number | null = parityCallOf(req)
  const isTokenRequest: boolean = method === 'POST' && url.pathname === tokenPath

  return {
    method,
    path: url.pathname,
    host: requestHostOf(req),
    query,
    headers,
    auth,
    ...(call === null ? {} : { call }),
    ...(isTokenRequest ? { sig_ok: signatureOkOf(bodyField, jwtPublicKey) } : {}),
    ...bodyField,
  }
}
