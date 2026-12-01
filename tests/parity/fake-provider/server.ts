import { createServer } from 'node:http'
import type {
  IncomingMessage, Server, ServerResponse,
} from 'node:http'
import type { AddressInfo } from 'node:net'
import {
  buildLogEntry, FakeRequestLog, sleep,
} from './log.ts'
import type {
  LogSnapshot, LogToken,
} from './log.ts'
import {
  FakeRouteStore, isResetRoute, parseJwtKeyScript, parseRoutesScript, respondWithRoute,
} from './routes.ts'
import type {
  FakeRoute, JwtKeyParseResult, RoutesScriptParseResult,
} from './routes.ts'

const controlPaths: string[] = ['/__routes', '/__log', '/__reset', '/__jwt_key']

const routeStore: FakeRouteStore = new FakeRouteStore()
const requestLog: FakeRequestLog = new FakeRequestLog()

let jwtPublicKey: string | null = null
let ownOrigin: string = ''

const stop: () => void = (): void => {
  process.exit(0)
}

process.on('SIGTERM', stop)
process.stdin.on('end', stop)
process.stdin.resume()

function sendJson(res: ServerResponse, status: number, payload: unknown): void {
  res.writeHead(status, { 'content-type': 'application/json' })
  res.end(JSON.stringify(payload))
}

async function readBodyBytes(req: IncomingMessage): Promise<Buffer> {
  const chunks: Buffer[] = []

  for await (const chunk of req) {
    chunks.push(Buffer.from(chunk))
  }

  return Buffer.concat(chunks)
}

function handleRoutesRequest(bodyBytes: Buffer, res: ServerResponse): void {
  const parsed: RoutesScriptParseResult = parseRoutesScript(bodyBytes)

  if (typeof parsed === 'string') {
    sendJson(res, 400, { error: parsed })

    return
  }

  routeStore.replace(parsed.routes)
  jwtPublicKey = parsed.jwtPublicKey
  sendJson(res, 200, { ok: true })
}

function handleJwtKeyRequest(bodyBytes: Buffer, res: ServerResponse): void {
  const parsed: JwtKeyParseResult = parseJwtKeyScript(bodyBytes)

  if (typeof parsed === 'string') {
    sendJson(res, 400, { error: parsed })

    return
  }

  jwtPublicKey = parsed.jwtPublicKey
  sendJson(res, 200, { ok: true })
}

async function handleLogRequest(url: URL, res: ServerResponse): Promise<void> {
  const since: number = Math.max(0, Number(url.searchParams.get('since') ?? '0') || 0)
  const settleParam: string | null = url.searchParams.get('settle_ms')
  const settleMs: number = settleParam === null ? Number.NaN : Number(settleParam)
  let settled: boolean | null = null

  if (Number.isFinite(settleMs)) {
    settled = await requestLog.settle(Math.max(0, settleMs))
  }

  const snapshot: LogSnapshot = requestLog.snapshot(since)

  sendJson(res, 200, {
    ...snapshot,
    ...(settled === null ? {} : { settled }),
  })
}

async function handleRequest(req: IncomingMessage, res: ServerResponse): Promise<void> {
  const url: URL = new URL(req.url ?? '/', 'http://127.0.0.1')
  const method: string = req.method ?? 'GET'
  const isControl: boolean = controlPaths.includes(url.pathname)
  const token: LogToken | null = isControl ? null : requestLog.begin()
  let bodyBytes: Buffer

  try {
    bodyBytes = await readBodyBytes(req)
  } catch (err: unknown) {
    if (token !== null) {
      requestLog.abandon(token)
    }

    throw err
  }

  if (url.pathname === '/__routes') {
    handleRoutesRequest(bodyBytes, res)

    return
  }

  if (url.pathname === '/__log') {
    await handleLogRequest(url, res)

    return
  }

  if (url.pathname === '/__jwt_key') {
    handleJwtKeyRequest(bodyBytes, res)

    return
  }

  if (url.pathname === '/__reset') {
    routeStore.clear()
    requestLog.clear()
    jwtPublicKey = null
    sendJson(res, 200, { ok: true })

    return
  }

  if (token !== null) {
    requestLog.complete(
      token,
      await buildLogEntry(req, method, url, bodyBytes, jwtPublicKey),
    )
  }

  const route: FakeRoute | null = routeStore.take(method, url.pathname)

  if (route === null) {
    sendJson(res, 404, { error: 'fake: no route' })

    return
  }

  if (isResetRoute(route)) {
    res.destroy()

    return
  }

  if (typeof route.delay_ms === 'number') {
    await sleep(route.delay_ms)
  }

  respondWithRoute(res, route, ownOrigin)
}

const server: Server = createServer((req: IncomingMessage, res: ServerResponse): void => {
  void handleRequest(req, res).catch((err: unknown): void => {
    process.stderr.write(`fake provider request failed: ${String(err)}\n`)

    if (!res.headersSent) {
      sendJson(res, 500, { error: 'fake: internal error' })
    }
  })
})

await new Promise<void>((resolve: () => void): void => {
  server.listen(0, '127.0.0.1', resolve)
})

const address: AddressInfo = server.address() as AddressInfo

ownOrigin = `http://${address.address}:${String(address.port)}`

const port: number = address.port

process.stdout.write(`${JSON.stringify({ port })}\n`)
