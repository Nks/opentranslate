import net from 'node:net'
import tls from 'node:tls'
import http2 from 'node:http2'
import {
  blockedOutboundError, isRecord, readString,
} from './protocol'
import {
  hostOfOptions, parseableUrl, portOfOptions, routeForHostPort, routeForUrl, urlTextOf,
} from './network-gate'
import type {
  OutboundRoute,
} from './network-gate'

interface SocketTarget {
  host: string | null
  port: string | null
  label: string
}

interface ConnectTargets {
  netConnect(...connectArgs: unknown[]): unknown
  netCreateConnection(...connectArgs: unknown[]): unknown
  tlsConnect(...connectArgs: unknown[]): unknown
  http2Connect(...connectArgs: unknown[]): unknown
}

function numericPortText(value: unknown): string | null {
  if (typeof value === 'number' && Number.isInteger(value)) {
    return String(value)
  }

  const text: string | null = readString(value)

  return text !== null && /^\d+$/.test(text) ? text : null
}

function targetOfPortHost(portValue: unknown, hostValue: unknown): SocketTarget {
  const port: string | null = numericPortText(portValue)

  if (port === null) {
    return {
      host: null,
      port: null,
      label: readString(portValue) ?? String(portValue),
    }
  }

  if (isRecord(hostValue)) {
    return {
      host: hostOfOptions(hostValue),
      port: portOfOptions(hostValue) ?? port,
      label: hostOfOptions(hostValue) ?? '',
    }
  }

  const host: string = readString(hostValue) ?? 'localhost'

  return {
    host,
    port,
    label: host,
  }
}

function targetOfArgs(args: readonly unknown[]): SocketTarget {
  const [first, second] = args

  if (typeof first === 'number' || typeof first === 'string') {
    return targetOfPortHost(first, second)
  }

  if (isRecord(first)) {
    const path: string | null = readString(first.path)

    if (path !== null) {
      return {
        host: null,
        port: null,
        label: path,
      }
    }

    const host: string | null = hostOfOptions(first)

    return {
      host,
      port: portOfOptions(first),
      label: host ?? '',
    }
  }

  return {
    host: null,
    port: null,
    label: '',
  }
}

function assertDirectTarget(target: SocketTarget): void {
  if (target.host === null) {
    throw blockedOutboundError(target.label)
  }

  const route: OutboundRoute = routeForHostPort(target.host, target.port, '/')

  if (route.kind === 'direct') {
    return
  }

  throw blockedOutboundError(route.kind === 'rewritten' ? target.host : target.label)
}

export function installEgressSocketsGate(): void {
  const targets: ConnectTargets = {
    netConnect: net.connect,
    netCreateConnection: net.createConnection,
    tlsConnect: tls.connect,
    http2Connect: http2.connect,
  }

  function patchedNetConnect(...args: unknown[]): unknown {
    assertDirectTarget(targetOfArgs(args))

    return targets.netConnect(...args)
  }

  function patchedNetCreateConnection(...args: unknown[]): unknown {
    assertDirectTarget(targetOfArgs(args))

    return targets.netCreateConnection(...args)
  }

  function patchedTlsConnect(...args: unknown[]): unknown {
    assertDirectTarget(targetOfArgs(args))

    return targets.tlsConnect(...args)
  }

  function patchedHttp2Connect(...args: unknown[]): unknown {
    const authority: string | null = urlTextOf(args[0])
    const url: URL | null = authority === null
      ? null
      : parseableUrl(authority)

    if (url === null) {
      throw blockedOutboundError(authority ?? '')
    }

    const route: OutboundRoute = routeForUrl(url)

    if (route.kind !== 'direct') {
      throw blockedOutboundError(route.kind === 'blocked' ? route.host : url.host)
    }

    return targets.http2Connect(...args)
  }

  Object.defineProperty(net, 'connect', {
    value: patchedNetConnect,
    writable: true,
    configurable: true,
  })
  Object.defineProperty(net, 'createConnection', {
    value: patchedNetCreateConnection,
    writable: true,
    configurable: true,
  })
  Object.defineProperty(tls, 'connect', {
    value: patchedTlsConnect,
    writable: true,
    configurable: true,
  })
  Object.defineProperty(http2, 'connect', {
    value: patchedHttp2Connect,
    writable: true,
    configurable: true,
  })
}
