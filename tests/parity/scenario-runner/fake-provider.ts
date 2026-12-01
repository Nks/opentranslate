import {
  spawn,
} from 'node:child_process'
import type {
  ChildProcessWithoutNullStreams,
} from 'node:child_process'
import {
  createInterface,
} from 'node:readline'
import type {
  Interface,
} from 'node:readline'
import { guardCleanup } from './cleanup-guard'
import {
  deadline, providerHelloTimeout, providerKillGraceTimeout,
  providerRoutesTimeout, providerTermGraceTimeout,
} from './timeouts'
import { terminateChild } from './process-kill'
import type {
  FakeRoute,
} from './loader'

function serializeRoute(route: FakeRoute): Record<string, unknown> {
  const wire: Record<string, unknown> = {
    match: route.match,
    status: route.status,
    headers: route.headers,
  }

  if (!route.raw) {
    wire.body = route.body
  }

  if (route.times !== null) {
    wire.times = route.times
  }

  if (route.delay_ms !== null) {
    wire.delay_ms = route.delay_ms
  }

  if (route.gzip) {
    wire.gzip = true
  }

  if (route.raw) {
    wire.raw = true
  }

  return wire
}

function cleanNodeEnv(): NodeJS.ProcessEnv {
  const env: NodeJS.ProcessEnv = {
    ...process.env,
  }

  delete env.NODE_OPTIONS
  delete env.ELECTRON_RUN_AS_NODE

  return env
}

function collectStderr(child: ChildProcessWithoutNullStreams): string[] {
  const chunks: string[] = []

  child.stderr.setEncoding('utf8')
  child.stderr.on('data', (chunk: string): void => {
    chunks.push(chunk)
  })

  return chunks
}

function readHelloLine(
  child: ChildProcessWithoutNullStreams,
  stderrChunks: string[],
): Promise<string> {
  const reader: Interface = createInterface({
    input: child.stdout,
  })
  const line: Promise<string> = new Promise<string>((done: (value: string) => void): void => {
    reader.once('line', done)
  })
  const early: Promise<string> = new Promise<string>((
    _done: (value: string) => void,
    reject: (err: Error) => void,
  ): void => {
    child.once('exit', (code: number | null): void => {
      const detail: string = stderrChunks.join('').slice(0, 400)

      reject(new Error(`fake provider exited early (code ${String(code)}): ${detail}`))
    })
  })

  return Promise.race([line, early]).finally((): void => {
    reader.close()
  })
}

export class FakeProvider {
  readonly origin: string

  private readonly child: ChildProcessWithoutNullStreams

  private constructor(child: ChildProcessWithoutNullStreams, origin: string) {
    this.child = child
    this.origin = origin
  }

  static async start(routes: readonly FakeRoute[], serverFile: string): Promise<FakeProvider> {
    const child: ChildProcessWithoutNullStreams = spawn(process.execPath, [serverFile], {
      env: cleanNodeEnv(),
    })
    const stderrChunks: string[] = collectStderr(child)

    return guardCleanup(
      'fake provider start',
      {
        close: async (): Promise<void> => {
          await terminateChild(child, providerTermGraceTimeout, providerKillGraceTimeout)
        },
      },
      providerTermGraceTimeout + providerKillGraceTimeout,
      async (): Promise<FakeProvider> => {
        const firstLine: string = await deadline(
          providerHelloTimeout,
          readHelloLine(child, stderrChunks),
          'fake provider hello',
        )
        const announced: { port?: unknown } = JSON.parse(firstLine) as { port?: unknown }

        if (typeof announced.port !== 'number') {
          throw new Error(`fake provider: bad hello line "${firstLine}"`)
        }
        const provider: FakeProvider = new FakeProvider(
          child,
          `http://127.0.0.1:${String(announced.port)}`,
        )

        await provider.applyRoutes(routes)

        return provider
      },
    )
  }

  async applyRoutes(routes: readonly FakeRoute[]): Promise<void> {
    const response: Response = await fetch(`${this.origin}/__routes`, {
      method: 'POST',
      body: JSON.stringify({
        routes: routes.map(serializeRoute),
      }),
      signal: AbortSignal.timeout(providerRoutesTimeout),
    })

    if (!response.ok) {
      const detail: string = await response.text()

      throw new Error(`fake provider: routes rejected (${String(response.status)}): ${detail}`)
    }
  }

  async stop(): Promise<void> {
    this.child.stdin.end()
    await terminateChild(
      this.child,
      providerTermGraceTimeout,
      providerKillGraceTimeout,
    )
  }
}
