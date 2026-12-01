import type { ServerResponse } from 'node:http'
import { gzipSync } from 'node:zlib'
import {
  isParseableJwtPublicKey,
} from './jwt-verify.ts'

export interface FakeResponseRoute {
  match: string
  status: number
  headers: Record<string, string>
  body: unknown
  delay_ms?: number
  gzip?: boolean
  raw?: boolean
  remaining: number | null
}

export interface FakeResetRoute {
  match: string
  reset: true
  remaining: number | null
}

export type FakeRoute = FakeResponseRoute | FakeResetRoute

export interface FakeRoutesScript {
  routes: FakeRoute[]
  jwtPublicKey: string | null
}

export type RoutesParseResult = FakeRoute[] | string
export type RoutesScriptParseResult = FakeRoutesScript | string
export type JwtKeyParseResult = { jwtPublicKey: string } | string

export const FAKE_ORIGIN_TOKEN: string = '<fake>'

const invalidRoute: string = 'fake: invalid route'
const invalidRoutesBody: string = 'fake: invalid routes body'
const invalidJwtPublicKey: string = 'fake: invalid jwt public key'

function parseJsonBody(text: string): Record<string, unknown> | null {
  try {
    return JSON.parse(text)
  } catch {
    return null
  }
}

function fieldOf(source: unknown, name: string): unknown {
  if (typeof source === 'object' && source !== null && name in source) {
    return Reflect.get(source, name)
  }

  return undefined
}

function parseRemaining(candidate: unknown): number | null | string {
  const times: unknown = fieldOf(candidate, 'times')

  if (times === undefined) {
    return null
  }

  if (typeof times !== 'number' || !Number.isInteger(times) || times < 1) {
    return invalidRoute
  }

  return times
}

function parseRoute(candidate: unknown): FakeRoute | string {
  const match: unknown = fieldOf(candidate, 'match')
  const status: unknown = fieldOf(candidate, 'status')
  const headers: unknown = fieldOf(candidate, 'headers')
  const body: unknown = fieldOf(candidate, 'body')
  const delayMs: unknown = fieldOf(candidate, 'delay_ms')
  const gzip: unknown = fieldOf(candidate, 'gzip')
  const raw: unknown = fieldOf(candidate, 'raw')

  if (typeof match !== 'string' || match.indexOf(' ') === -1) {
    return invalidRoute
  }

  const remaining: number | null | string = parseRemaining(candidate)

  if (typeof remaining === 'string') {
    return remaining
  }

  if (fieldOf(candidate, 'reset') === true) {
    return {
      match,
      reset: true,
      remaining,
    }
  }

  if (typeof status !== 'number' || !Number.isInteger(status) || status < 100 || status > 599) {
    return invalidRoute
  }

  if (raw !== true && body === undefined) {
    return invalidRoute
  }

  const headerValues: Record<string, string> = {}

  if (typeof headers === 'object' && headers !== null) {
    for (const [name, value] of Object.entries(headers)) {
      if (typeof value === 'string') {
        headerValues[name] = value
      }
    }
  }

  return {
    match,
    status,
    headers: headerValues,
    body,
    ...(typeof delayMs === 'number' ? { delay_ms: delayMs } : {}),
    ...(typeof gzip === 'boolean' ? { gzip } : {}),
    ...(typeof raw === 'boolean' ? { raw } : {}),
    remaining,
  }
}

export function isResetRoute(route: FakeRoute): route is FakeResetRoute {
  return 'reset' in route
}

export function parseRoutes(bodyBytes: Buffer): RoutesParseResult {
  const parsed: Record<string, unknown> | null = parseJsonBody(bodyBytes.toString('utf8'))

  if (parsed === null || typeof parsed !== 'object' || !Array.isArray(parsed.routes)) {
    return invalidRoutesBody
  }

  const nextRoutes: FakeRoute[] = []

  for (const candidate of parsed.routes) {
    const route: FakeRoute | string = parseRoute(candidate)

    if (typeof route === 'string') {
      return route
    }

    nextRoutes.push(route)
  }

  return nextRoutes
}

export function parseRoutesScript(bodyBytes: Buffer): RoutesScriptParseResult {
  const routes: RoutesParseResult = parseRoutes(bodyBytes)

  if (typeof routes === 'string') {
    return routes
  }

  const parsed: Record<string, unknown> | null = parseJsonBody(bodyBytes.toString('utf8'))
  const key: unknown = parsed?.jwt_public_key

  if (key === undefined || key === null) {
    return {
      routes,
      jwtPublicKey: null,
    }
  }

  if (typeof key !== 'string' || key === '' || !isParseableJwtPublicKey(key)) {
    return invalidJwtPublicKey
  }

  return {
    routes,
    jwtPublicKey: key,
  }
}

export function parseJwtKeyScript(bodyBytes: Buffer): JwtKeyParseResult {
  const parsed: Record<string, unknown> | null = parseJsonBody(bodyBytes.toString('utf8'))
  const key: unknown = parsed?.jwt_public_key

  if (typeof key !== 'string' || key === '' || !isParseableJwtPublicKey(key)) {
    return invalidJwtPublicKey
  }

  return {
    jwtPublicKey: key,
  }
}

export class FakeRouteStore {
  private routes: FakeRoute[] = []

  replace(nextRoutes: FakeRoute[]): void {
    this.routes = [...nextRoutes]
  }

  clear(): void {
    this.routes = []
  }

  take(method: string, pathname: string): FakeRoute | null {
    for (const route of this.routes) {
      const spaceIndex: number = route.match.indexOf(' ')

      if (route.match.slice(0, spaceIndex).toUpperCase() !== method ||
        route.match.slice(spaceIndex + 1) !== pathname) {
        continue
      }

      if (route.remaining !== null) {
        if (route.remaining <= 0) {
          continue
        }

        route.remaining -= 1
      }

      return route
    }

    return null
  }
}

function withFakeOrigin(bytes: Buffer, fakeOrigin: string): Buffer {
  if (fakeOrigin === '' || !bytes.includes(FAKE_ORIGIN_TOKEN)) {
    return bytes
  }

  return Buffer.from(bytes.toString('utf8').split(FAKE_ORIGIN_TOKEN).join(fakeOrigin), 'utf8')
}

export function respondWithRoute(
  res: ServerResponse,
  route: FakeResponseRoute,
  fakeOrigin: string,
): void {
  const headers: Record<string, string> = { ...route.headers }
  const isTextBody: boolean = route.raw === true || typeof route.body === 'string'
  let bytes: Buffer = withFakeOrigin(isTextBody
    ? Buffer.from(String(route.body), 'utf8')
    : Buffer.from(JSON.stringify(route.body), 'utf8'), fakeOrigin)

  if (!isTextBody && !Object.keys(headers).some(
    (name: string): boolean => name.toLowerCase() === 'content-type',
  )) {
    headers['content-type'] = 'application/json'
  }

  if (route.gzip === true) {
    bytes = gzipSync(bytes)
    headers['content-encoding'] = 'gzip'
  }

  res.writeHead(route.status, headers)
  res.end(bytes)
}
