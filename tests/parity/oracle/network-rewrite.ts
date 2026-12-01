import http from 'node:http'
import https from 'node:https'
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
  blockedOutboundError, isRecord,
} from './protocol'
import {
  parseableUrl, requestShapeOf, routeForShape, routeForUrl, stripProxyEnvironment, urlTextOf,
} from './network-gate'
import type {
  HttpRequestShape,
  OutboundRoute,
} from './network-gate'
import {
  directArgs, originalHostOfShape, plainRequestOptions, withParityInit,
} from './parity-headers'
import {
  installEgressSocketsGate,
} from './egress-sockets'
import {
  installUndiciGate,
} from './undici-gate'

const realHttpsRequest = https.request
const realHttpRequest = http.request
const originalUndiciFetch: typeof undiciFetch = undiciFetch

let rewriteInstalled: boolean = false

export const directFetch: FetchLike = (
  input: string | URL,
  init?: UndiciRequestInit,
): Promise<Response> => originalUndiciFetch(input, init) as unknown as Promise<Response>

interface EndableRequest {
  end(): unknown
}

function isEndableRequest(value: unknown): value is EndableRequest {
  return isRecord(value) && typeof value.end === 'function'
}

function endRequest(request: unknown): void {
  if (isEndableRequest(request)) {
    request.end()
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

  const originalHost: string = originalHostOfShape(shape)

  if (route.kind === 'rewritten') {
    return Reflect.apply(realHttpRequest, http, [
      route.url.href,
      plainRequestOptions(shape, route.url, originalHost),
      ...shape.tail,
    ])
  }

  return forwardDirect(directArgs(shape, originalHost))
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

function patchedHttpsGet(...args: unknown[]): unknown {
  const request: unknown = patchedHttpsRequest(...args)

  endRequest(request)

  return request
}

function patchedHttpGet(...args: unknown[]): unknown {
  const request: unknown = patchedHttpRequest(...args)

  endRequest(request)

  return request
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

  return directFetch(target, withParityInit(init, url === null ? '' : url.host))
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
  Object.defineProperty(https, 'get', {
    value: patchedHttpsGet,
    writable: true,
    configurable: true,
  })
  Object.defineProperty(http, 'get', {
    value: patchedHttpGet,
    writable: true,
    configurable: true,
  })

  installEgressSocketsGate()
  installUndiciGate(rewrittenFetch)
}
