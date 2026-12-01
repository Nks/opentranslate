import undiciModule from 'undici'
import type {
  FetchLike,
} from '@electron/services/http/provider-http'
import {
  blockedOutboundError, isRecord, readString,
} from './protocol'
import {
  hostOfOptions, parseableUrl, portOfOptions, routeForHostPort, routeForUrl, urlTextOf,
} from './network-gate'
import type {
  OutboundRoute,
} from './network-gate'
import {
  optionsWithParity,
} from './parity-headers'

interface UndiciTargets {
  request(...requestArgs: unknown[]): unknown
  stream(...streamArgs: unknown[]): unknown
  pipeline(...pipelineArgs: unknown[]): unknown
  connect(...connectArgs: unknown[]): unknown
}

interface UndiciRoute {
  route: OutboundRoute
  originalHost: string
}

function originOfOptions(options: Record<string, unknown>): string | null {
  const origin: string | null = readString(options.origin)

  if (origin !== null) {
    return origin
  }

  const hostname: string | null = hostOfOptions(options)

  if (hostname === null) {
    return null
  }

  const port: string | null = portOfOptions(options)

  return port === null ? hostname : `${hostname}:${port}`
}

function undiciRouteOf(args: readonly unknown[]): UndiciRoute {
  const [first] = args
  const urlText: string | null = urlTextOf(first)

  if (urlText !== null) {
    const url: URL | null = parseableUrl(urlText)

    if (url === null) {
      return {
        route: {
          kind: 'blocked',
          host: '',
        },
        originalHost: '',
      }
    }

    return {
      route: routeForUrl(url),
      originalHost: url.host,
    }
  }

  if (isRecord(first)) {
    const origin: string | null = originOfOptions(first)
    const url: URL | null = origin === null ? null : parseableUrl(origin)

    if (url !== null) {
      return {
        route: routeForUrl(url),
        originalHost: url.host,
      }
    }

    return {
      route: routeForHostPort(hostOfOptions(first), portOfOptions(first), '/'),
      originalHost: origin ?? '',
    }
  }

  return {
    route: {
      kind: 'blocked',
      host: '',
    },
    originalHost: '',
  }
}

export function installUndiciGate(fetchReplacement: FetchLike): void {
  const targets: UndiciTargets = {
    request: undiciModule.request,
    stream: undiciModule.stream,
    pipeline: undiciModule.pipeline,
    connect: undiciModule.connect,
  }

  function forward(entry: keyof UndiciTargets, args: readonly unknown[]): unknown {
    const {
      route, originalHost,
    } = undiciRouteOf(args)

    if (route.kind === 'blocked') {
      throw blockedOutboundError(route.host)
    }

    const first: unknown = args[0]

    if (typeof first === 'string' || first instanceof URL) {
      const target: unknown = route.kind === 'rewritten' ? route.url.href : first
      const options: unknown = optionsWithParity(isRecord(args[1]) ? args[1] : {}, originalHost)

      return targets[entry](target, options, ...args.slice(2))
    }

    const record: Record<string, unknown> = isRecord(first) ? first : {}
    const origin: string | null = route.kind === 'rewritten'
      ? `${route.url.protocol}//${route.url.host}`
      : originOfOptions(record)

    return targets[entry](
      optionsWithParity(
        {
          ...record,
          ...(origin === null
            ? {}
            : {
                origin,
              }),
        },
        originalHost,
      ),
      ...args.slice(1),
    )
  }

  Object.defineProperty(undiciModule, 'request', {
    value: (...args: unknown[]): unknown => forward('request', args),
    writable: true,
    configurable: true,
  })
  Object.defineProperty(undiciModule, 'stream', {
    value: (...args: unknown[]): unknown => forward('stream', args),
    writable: true,
    configurable: true,
  })
  Object.defineProperty(undiciModule, 'pipeline', {
    value: (...args: unknown[]): unknown => forward('pipeline', args),
    writable: true,
    configurable: true,
  })
  Object.defineProperty(undiciModule, 'connect', {
    value: (...args: unknown[]): unknown => forward('connect', args),
    writable: true,
    configurable: true,
  })
  Object.defineProperty(undiciModule, 'fetch', {
    value: fetchReplacement,
    writable: true,
    configurable: true,
  })
}
