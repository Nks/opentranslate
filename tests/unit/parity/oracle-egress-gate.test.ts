import {
  afterAll, beforeAll, describe, expect, it,
} from 'vitest'
import http from 'node:http'
import https from 'node:https'
import net from 'node:net'
import tls from 'node:tls'
import http2 from 'node:http2'
import type { AddressInfo } from 'node:net'
import undiciModule from 'undici'
import type { Dispatcher } from 'undici'
import {
  OUTBOUND_BLOCKED_MESSAGE_PREFIX, PARITY_CALL_HEADER, PARITY_HOST_HEADER,
} from '@tests/parity/oracle/protocol'
import {
  clearFakeOrigin, setFakeOrigin,
} from '@tests/parity/oracle/network-gate'
import { installNetworkRewrite } from '@tests/parity/oracle/network-rewrite'

interface LooseUndici {
  request(...requestArgs: unknown[]): unknown
  stream(...streamArgs: unknown[]): unknown
  pipeline(...pipelineArgs: unknown[]): unknown
  connect(...connectArgs: unknown[]): unknown
  fetch(...fetchArgs: unknown[]): unknown
}

interface SeenRequest {
  url: string
  headers: http.IncomingHttpHeaders
}

const testTimeoutMs: number = 30_000
const evilHost: string = 'example.invalid'
const evilUrl: string = `http://${evilHost}/x`
const evilUrlHttps: string = `https://${evilHost}/x`
const googleTokenHost: string = 'oauth2.googleapis.com'
const googleTranslateHost: string = 'translation.googleapis.com'
const socketPath: string = '/tmp/translator-rn-oracle4-blocked.sock'

const realConnect: typeof net.connect = net.connect

const connectAttempts: unknown[][] = []
const seenRequests: SeenRequest[] = []
const gatedUndici: LooseUndici = undiciModule

let server: http.Server
let fakePort: number = 0
let fakeOrigin: string = ''
let connectionCount: number = 0

function spyConnect(...args: unknown[]): unknown {
  connectAttempts.push(args)

  return Reflect.apply(realConnect, net, args)
}

function blockedMessage(host: string): string {
  return `${OUTBOUND_BLOCKED_MESSAGE_PREFIX}: ${host}`
}

function responseOf(request: http.ClientRequest): Promise<http.IncomingMessage> {
  return new Promise<http.IncomingMessage>(
    (resolveResponse: (message: http.IncomingMessage) => void): void => {
      request.on('response', resolveResponse)
    },
  )
}

function bodyTextOf(message: http.IncomingMessage): Promise<string> {
  return new Promise<string>((resolveBody: (text: string) => void): void => {
    const chunks: Buffer[] = []

    message.on('data', (chunk: Buffer): void => {
      chunks.push(chunk)
    })
    message.on('end', (): void => {
      resolveBody(Buffer.concat(chunks).toString('utf8'))
    })
  })
}

function seenRequestFor(url: string): SeenRequest | undefined {
  for (const seen of seenRequests.slice().reverse()) {
    if (seen.url === url) {
      return seen
    }
  }

  return undefined
}

function replaceProperty(target: object, name: string, value: unknown): void {
  Object.defineProperty(target, name, {
    value,
    writable: true,
    configurable: true,
  })
}

beforeAll(async (): Promise<void> => {
  replaceProperty(net, 'connect', spyConnect)
  replaceProperty(net, 'createConnection', spyConnect)

  server = http.createServer(
    (request: http.IncomingMessage, response: http.ServerResponse): void => {
      seenRequests.push({
        url: request.url ?? '',
        headers: request.headers,
      })
      response.writeHead(200, { 'content-type': 'text/plain' })
      response.end('pong')
    },
  )
  server.on('clientError', (): void => undefined)
  server.on('connection', (): void => {
    connectionCount += 1
  })

  await new Promise<void>((resolveListen: () => void): void => {
    server.listen(0, '127.0.0.1', resolveListen)
  })

  fakePort = (server.address() as AddressInfo).port
  fakeOrigin = `http://127.0.0.1:${String(fakePort)}`
  setFakeOrigin(fakeOrigin)
  installNetworkRewrite()
})

afterAll(async (): Promise<void> => {
  clearFakeOrigin()
  replaceProperty(net, 'connect', realConnect)
  replaceProperty(net, 'createConnection', realConnect)
  server.closeAllConnections()

  await new Promise<void>((resolveClose: () => void): void => {
    server.close(resolveClose)
  })
})

describe('oracle egress gate for every client entry point', (): void => {
  it('blocks http.get and https.get without touching the net layer', (): void => {
    const before: number = connectAttempts.length

    expect((): unknown => http.get(evilUrl)).toThrow(blockedMessage(evilHost))
    expect((): unknown => https.get(evilUrlHttps)).toThrow(blockedMessage(evilHost))
    expect((): unknown => http.get({
      hostname: evilHost,
      port: 9999,
      path: '/',
    })).toThrow(blockedMessage(evilHost))
    expect((): unknown => https.get({
      hostname: evilHost,
      port: 9999,
      path: '/',
    })).toThrow(blockedMessage(evilHost))
    expect(connectAttempts.length).toBe(before)
  }, testTimeoutMs)

  it('blocks net.connect and net.createConnection on hosts that are not the fake', (): void => {
    const before: number = connectAttempts.length

    expect((): unknown => net.connect({
      host: evilHost,
      port: 9999,
    })).toThrow(blockedMessage(evilHost))
    expect((): unknown => net.connect(9999, evilHost)).toThrow(blockedMessage(evilHost))
    expect((): unknown => net.connect({
      host: googleTokenHost,
      port: 443,
    })).toThrow(blockedMessage(googleTokenHost))
    expect((): unknown => net.createConnection({
      host: evilHost,
      port: 9999,
    })).toThrow(blockedMessage(evilHost))
    expect((): unknown => net.connect(socketPath)).toThrow(blockedMessage(socketPath))
    expect(connectAttempts.length).toBe(before)
  }, testTimeoutMs)

  it('blocks tls.connect and http2.connect on hosts that are not the fake', (): void => {
    const before: number = connectAttempts.length

    expect((): unknown => tls.connect({
      host: evilHost,
      port: 9999,
    })).toThrow(blockedMessage(evilHost))
    expect((): unknown => tls.connect({
      host: googleTranslateHost,
      port: 443,
    })).toThrow(blockedMessage(googleTranslateHost))
    expect((): unknown => tls.connect(9999, evilHost)).toThrow(blockedMessage(evilHost))
    expect((): unknown => http2.connect(`http://${evilHost}`)).toThrow(blockedMessage(evilHost))
    expect((): unknown => http2.connect(`https://${googleTokenHost}`))
      .toThrow(blockedMessage(googleTokenHost))
    expect(connectAttempts.length).toBe(before)
  }, testTimeoutMs)

  it('blocks the direct undici request entries and undici fetch', async (): Promise<void> => {
    const before: number = connectAttempts.length

    expect((): unknown => gatedUndici.request(evilUrl)).toThrow(blockedMessage(evilHost))
    expect((): unknown => gatedUndici.request(`https://${evilHost}/x`))
      .toThrow(blockedMessage(evilHost))
    expect((): unknown => gatedUndici.stream(`https://${evilHost}/x`, {}, undefined))
      .toThrow(blockedMessage(evilHost))
    expect((): unknown => gatedUndici.pipeline(`https://${evilHost}/x`, {}, undefined))
      .toThrow(blockedMessage(evilHost))
    expect((): unknown => gatedUndici.connect({
      origin: `https://${evilHost}`,
      path: '/ws',
    })).toThrow(blockedMessage(evilHost))
    expect((): unknown => gatedUndici.request({
      origin: `https://${evilHost}`,
      path: '/x',
    })).toThrow(blockedMessage(evilHost))
    await expect(gatedUndici.fetch(`https://${evilHost}/x`))
      .rejects.toThrow(blockedMessage(evilHost))
    expect(connectAttempts.length).toBe(before)
  }, testTimeoutMs)

  it('lets net.connect reach only the fake host and port', async (): Promise<void> => {
    expect((): unknown => net.connect(fakePort, 'localhost')).toThrow(blockedMessage('localhost'))

    const connectionsBefore: number = connectionCount
    const socket: net.Socket = net.connect(fakePort, '127.0.0.1')

    await new Promise<void>(
      (resolveConnect: () => void, rejectError: (err: Error) => void): void => {
        socket.once('connect', resolveConnect)
        socket.once('error', rejectError)
      },
    )
    socket.destroy()

    expect(connectionCount).toBe(connectionsBefore + 1)
    expect(connectAttempts.length).toBeGreaterThan(0)
  }, testTimeoutMs)

  it('lets tls.connect and http2.connect target the fake origin', async (): Promise<void> => {
    const tlsSocket: tls.TLSSocket = tls.connect({
      host: '127.0.0.1',
      port: fakePort,
      rejectUnauthorized: false,
    })
    tlsSocket.on('error', (): void => undefined)
    tlsSocket.destroy()

    const connectionsBefore: number = connectionCount
    const session: http2.ClientHttp2Session = http2.connect(fakeOrigin)

    session.on('error', (): void => undefined)
    await new Promise<void>((resolveDelay: () => void): void => {
      setTimeout(resolveDelay, 100)
    })
    session.destroy()

    expect(connectionCount).toBeGreaterThan(connectionsBefore)
  }, testTimeoutMs)

  it('rewrites https.get for a Google host and stamps x-parity-host with it', async (): Promise<void> => {
    const request: http.ClientRequest = https.get(`https://${googleTokenHost}/token`)
    const response: http.IncomingMessage = await responseOf(request)

    expect(await bodyTextOf(response)).toBe('pong')

    const seen: SeenRequest | undefined = seenRequestFor('/token')

    expect(seen?.url).toBe('/token')
    expect(seen?.headers[PARITY_HOST_HEADER]).toBe(googleTokenHost)
    expect(seen?.headers.host).toBe(`127.0.0.1:${String(fakePort)}`)
    expect(seen?.headers[PARITY_CALL_HEADER]).toBeUndefined()
  }, testTimeoutMs)

  it('lets undici.request reach the fake origin and stamps its host header', async (): Promise<void> => {
    const response: Dispatcher.ResponseData = await undiciModule.request(`${fakeOrigin}/ping`)

    expect(response.statusCode).toBe(200)
    expect(await response.body.text()).toBe('pong')

    const seen: SeenRequest | undefined = seenRequestFor('/ping')

    expect(seen?.headers[PARITY_HOST_HEADER]).toBe(`127.0.0.1:${String(fakePort)}`)

    response.body.destroy()
  }, testTimeoutMs)
})
