import type {
  OutgoingHttpHeaders, RequestOptions,
} from 'node:http'
import type {
  RequestInit as UndiciRequestInit,
} from 'undici'
import {
  currentCallId,
} from './call-context'
import {
  PARITY_CALL_HEADER, PARITY_HOST_HEADER, isRecord, readString,
} from './protocol'
import {
  hostOfOptions, parseableUrl, portOfOptions,
} from './network-gate'
import type {
  HttpRequestShape,
} from './network-gate'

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

export function originalHostOfShape(shape: HttpRequestShape): string {
  const fromUrl: URL | null = parseableUrl(shape.urlText)

  if (fromUrl !== null) {
    return fromUrl.host
  }

  const hostname: string | null = hostOfOptions(shape.options)

  if (hostname === null) {
    return ''
  }

  const port: string | null = portOfOptions(shape.options)

  return port === null ? hostname : `${hostname}:${port}`
}

export function optionsWithParity(
  options: Record<string, unknown>,
  originalHost: string,
): Record<string, unknown> {
  const call: string | null = parityCallValue()

  if (call === null && originalHost === '') {
    return options
  }

  const headers: OutgoingHttpHeaders = headerValuesOf(options.headers)

  if (call !== null) {
    headers[PARITY_CALL_HEADER] = call
  }

  if (originalHost !== '') {
    headers[PARITY_HOST_HEADER] = originalHost
  }

  return {
    ...options,
    headers,
  }
}

export function withParityInit(
  init: UndiciRequestInit | undefined,
  originalHost: string,
): UndiciRequestInit | undefined {
  const call: string | null = parityCallValue()

  if (call === null && originalHost === '') {
    return init
  }

  const pairs: Array<[string, string]> | null = headerPairsOf(init?.headers)

  if (pairs === null) {
    return init
  }

  const headers: Record<string, string> = Object.fromEntries(pairs)

  if (call !== null) {
    headers[PARITY_CALL_HEADER] = call
  }

  if (originalHost !== '') {
    headers[PARITY_HOST_HEADER] = originalHost
  }

  return {
    ...init,
    headers,
  }
}

export function directArgs(shape: HttpRequestShape, originalHost: string): unknown[] {
  const options: Record<string, unknown> = optionsWithParity(shape.options, originalHost)

  return shape.urlText === null
    ? [
        options,
        ...shape.tail,
      ]
    : [
        shape.urlText,
        options,
        ...shape.tail,
      ]
}

export function plainRequestOptions(
  shape: HttpRequestShape,
  target: URL,
  originalHost: string,
): RequestOptions {
  const headers: OutgoingHttpHeaders = headerValuesOf(shape.options.headers)
  const call: string | null = parityCallValue()

  if (call !== null) {
    headers[PARITY_CALL_HEADER] = call
  }

  if (originalHost !== '') {
    headers[PARITY_HOST_HEADER] = originalHost
  }

  const method: string | null = readString(shape.options.method)

  return {
    protocol: 'http:',
    host: target.host,
    hostname: target.hostname,
    port: target.port,
    path: `${target.pathname}${target.search}`,
    headers,
    ...(method === null
      ? {}
      : {
          method,
        }),
  }
}
