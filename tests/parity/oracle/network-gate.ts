import {
  isRecord, readNumber, readString,
} from './protocol'

const googleHosts: readonly string[] = [
  'translation.googleapis.com',
  'oauth2.googleapis.com',
]

const proxyEnvironmentNames: readonly string[] = [
  'HTTP_PROXY',
  'HTTPS_PROXY',
  'ALL_PROXY',
  'NO_PROXY',
  'http_proxy',
  'https_proxy',
  'all_proxy',
  'no_proxy',
]

export interface HttpRequestShape {
  urlText: string | null
  options: Record<string, unknown>
  tail: unknown[]
}

export type OutboundRoute =
  | {
    kind: 'rewritten'
    url: URL
  }
  | {
    kind: 'direct'
  }
  | {
    kind: 'blocked'
    host: string
  }

let fakeOrigin: URL | null = null

export function setFakeOrigin(origin: string): void {
  fakeOrigin = new URL(origin)
}

export function clearFakeOrigin(): void {
  fakeOrigin = null
}

export function stripProxyEnvironment(): void {
  for (const name of proxyEnvironmentNames) {
    delete process.env[name]
  }
}

export function urlTextOf(value: unknown): string | null {
  if (typeof value === 'string') {
    return value
  }

  return value instanceof URL ? value.href : null
}

export function parseableUrl(text: string | null): URL | null {
  return text !== null && URL.canParse(text) ? new URL(text) : null
}

export function requestShapeOf(args: readonly unknown[]): HttpRequestShape {
  const [first, second] = args
  const urlText: string | null = urlTextOf(first)

  if (urlText !== null) {
    return {
      urlText,
      options: isRecord(second) ? second : {},
      tail: args.slice(2),
    }
  }

  return {
    urlText: null,
    options: isRecord(first) ? first : {},
    tail: args.slice(1),
  }
}

export function hostOfOptions(options: Record<string, unknown>): string | null {
  const hostname: string | null = readString(options.hostname)

  if (hostname !== null) {
    return hostname
  }

  const host: string | null = readString(options.host)

  return host === null ? null : host.split(':', 1)[0] ?? null
}

export function portOfOptions(options: Record<string, unknown>): string | null {
  const textPort: string | null = readString(options.port)

  if (textPort !== null) {
    return textPort
  }

  const numericPort: number | null = readNumber(options.port)

  if (numericPort !== null) {
    return String(numericPort)
  }

  const host: string | null = readString(options.host)
  const separator: number = host === null ? -1 : host.indexOf(':')

  if (host === null || separator === -1) {
    return null
  }

  return host.slice(separator + 1)
}

function pathOfOptions(options: Record<string, unknown>): string {
  return readString(options.path) ?? '/'
}

export function routeForHostPort(
  host: string | null,
  port: string | null,
  path: string,
): OutboundRoute {
  const origin: URL | null = fakeOrigin

  if (origin !== null && host === origin.hostname && (port ?? '') === origin.port) {
    return {
      kind: 'direct',
    }
  }

  if (origin !== null && host !== null && googleHosts.includes(host)) {
    return {
      kind: 'rewritten',
      url: new URL(path, origin),
    }
  }

  return {
    kind: 'blocked',
    host: host ?? '',
  }
}

export function routeForUrl(url: URL): OutboundRoute {
  return routeForHostPort(
    url.hostname,
    url.port === '' ? null : url.port,
    `${url.pathname}${url.search}`,
  )
}

export function routeForShape(shape: HttpRequestShape): OutboundRoute {
  const fromUrl: URL | null = parseableUrl(shape.urlText)

  if (fromUrl !== null) {
    return routeForUrl(fromUrl)
  }

  return routeForHostPort(
    hostOfOptions(shape.options),
    portOfOptions(shape.options),
    pathOfOptions(shape.options),
  )
}
