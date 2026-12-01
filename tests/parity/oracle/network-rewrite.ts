import http from 'node:http'
import https from 'node:https'
import type {
  OutgoingHttpHeaders, RequestOptions,
} from 'node:http'
import {
  fetch as undiciFetch,
} from 'undici'
import type {
  RequestInit as UndiciRequestInit,
} from 'undici'
import type {
  FetchLike,
} from '@electron/services/http/provider-http'
import {
  currentCallId,
} from './call-context'
import {
  blockedOutboundError,
  isRecord,
  PARITY_CALL_HEADER,
  readString,
} from './protocol'
import {
  parseableUrl,
  requestShapeOf,
  routeForShape,
  routeForUrl,
  stripProxyEnvironment,
  urlTextOf,
} from './network-gate'
import type {
  HttpRequestShape,
  OutboundRoute,
} from './network-gate'

const realHttpsRequest = https.request
const realHttpRequest = http.request

let rewriteInstalled: boolean = false

export const directFetch: FetchLike = (
  input: string | URL,
  init?: UndiciRequestInit,
): Promise<Response> => undiciFetch(input, init) as unknown as Promise<Response>

interface ForEachHeaders {
  forEach: (callback: (value: string, key: string) => void) => void
}

function isForEachHeaders(value: unknown): value is ForEachHeaders {
  return isRecord(value) && typeof value.forEach === 'function'
}

function parityCallValue(): string | null {
  const callId: number | null = currentCallId()

  return callId === null ? null : String(callId)
}

function headerPairsOf(source: unknown): Array<[string, string]> | null {
  if (source === undefined || source === null) {
    return []
  }

  if (Array.isArray(source)) {
    const pairs: Array<[string, string]> = []

    for (const pair of source) {
      if (!Array.isArray(pair) || pair.length !== 2) {
        return null
      }

      const name: unknown = pair[0]
      const value: unknown = pair[1]

      if (typeof name !== 'string' || typeof value !== 'string') {
        return null
      }

      pairs.push([name, value])
    }

    return pairs
  }

  if (isForEachHeaders(source)) {
    const collected: Array<[string, string]> = []

    source.forEach((value: string, key: string): void => {
      collected.push([key, value])
    })

    return collected
  }

  if (isRecord(source)) {
    const pairs: Array<[string, string]> = []

    for (const name of Object.keys(source)) {
      const value: unknown = source[name]

      if (typeof value !== 'string' && typeof value !== 'number') {
        return null
      }

      pairs.push([name, String(value)])
    }

    return pairs
  }

  return null
}

function withParityInit(init: UndiciRequestInit | undefined): UndiciRequestInit | undefined {
  const call: string | null = parityCallValue()

  if (call === null) {
    return init
  }

  const pairs: Array<[string, string]> | null = headerPairsOf(init?.headers)

  if (pairs === null) {
    return init
  }

  const headers: Record<string, string> = Object.fromEntries(pairs)

  headers[PARITY_CALL_HEADER] = call

  return {
    ...init,
    headers,
  }
}

function headerValuesOf(source: unknown): OutgoingHttpHeaders {
  const headers: OutgoingHttpHeaders = {}

  if (!isRecord(source)) {
    return headers
  }

  for (const name of Object.keys(source)) {
    const value: unknown = source[name]

    if (typeof value === 'string' || typeof value === 'number') {
      headers[name] = value

      continue
    }

    if (Array.isArray(value)) {
      const texts: string[] = value.filter(
        (item: unknown): item is string => typeof item === 'string',
      )

      if (texts.length === value.length) {
        headers[name] = texts
      }
    }
  }

  return headers
}

function optionsWithParity(options: Record<string, unknown>): Record<string, unknown> {
  const call: string | null = parityCallValue()

  if (call === null) {
    return options
  }

  const headers: OutgoingHttpHeaders = headerValuesOf(options.headers)

  headers[PARITY_CALL_HEADER] = call

  return {
    ...options,
    headers,
  }
}

function directArgs(shape: HttpRequestShape): unknown[] {
  const options: Record<string, unknown> = optionsWithParity(shape.options)

  return shape.urlText === null
    ? [options, ...shape.tail]
    : [shape.urlText, options, ...shape.tail]
}

function plainRequestOptions(shape: HttpRequestShape, target: URL): RequestOptions {
  const headers: OutgoingHttpHeaders = headerValuesOf(shape.options.headers)
  const call: string | null = parityCallValue()

  if (call !== null) {
    headers[PARITY_CALL_HEADER] = call
  }

  const method: string | null = readString(shape.options.method)

  return {
    protocol: 'http:',
    host: target.host,
    hostname: target.hostname,
    port: target.port,
    path: `${target.pathname}${target.search}`,
    headers,
    ...(method === null ? {} : { method }),
  }
}

function dispatchShape(
  shape: HttpRequestShape,
  forwardDirect: (args: unknown[]) => unknown,
): unknown {
  const route: OutboundRoute = routeForShape(shape)

  if (route.kind === 'blocked') {
    throw blockedOutboundError(route.host)
  }

  if (route.kind === 'rewritten') {
    return Reflect.apply(realHttpRequest, http, [
      route.url.href,
      plainRequestOptions(shape, route.url),
      ...shape.tail,
    ])
  }

  return forwardDirect(directArgs(shape))
}

function patchedHttpsRequest(...args: unknown[]): unknown {
  return dispatchShape(
    requestShapeOf(args),
    (forwarded: unknown[]): unknown => Reflect.apply(realHttpsRequest, https, forwarded),
  )
}

function patchedHttpRequest(...args: unknown[]): unknown {
  return dispatchShape(
    requestShapeOf(args),
    (forwarded: unknown[]): unknown => Reflect.apply(realHttpRequest, http, forwarded),
  )
}

export const rewrittenFetch: FetchLike = (
  input: string | URL,
  init?: UndiciRequestInit,
): Promise<Response> => {
  const url: URL | null = parseableUrl(urlTextOf(input))
  const route: OutboundRoute = url === null
    ? {
        kind: 'blocked' as const,
        host: '',
      }
    : routeForUrl(url)

  if (route.kind === 'blocked') {
    return Promise.reject(blockedOutboundError(route.host))
  }

  const target: string | URL = route.kind === 'rewritten' ? route.url.href : input

  return directFetch(target, withParityInit(init))
}

export function installNetworkRewrite(): void {
  stripProxyEnvironment()

  if (rewriteInstalled) {
    return
  }

  rewriteInstalled = true

  Object.defineProperty(globalThis, 'fetch', {
    value: rewrittenFetch,
    writable: true,
    configurable: true,
  })
  Object.defineProperty(https, 'request', {
    value: patchedHttpsRequest,
    writable: true,
    configurable: true,
  })
  Object.defineProperty(http, 'request', {
    value: patchedHttpRequest,
    writable: true,
    configurable: true,
  })
}
