import { messageOf } from './errors'
import { deadline } from './timeouts'

export interface KillableChild {
  readonly pid?: number | undefined
  readonly exitCode: number | null
  readonly signalCode: string | null
  kill: (signal?: NodeJS.Signals) => boolean
  once: (event: 'exit', listener: () => void) => unknown
}

function exitedAlready(child: KillableChild): boolean {
  return child.exitCode !== null || child.signalCode !== null
}

function goneEvent(child: KillableChild): Promise<void> {
  if (exitedAlready(child)) {
    return Promise.resolve()
  }

  return new Promise<void>((done: () => void): void => {
    child.once('exit', (): void => {
      done()
    })
  })
}

export async function terminateChild(
  child: KillableChild,
  termGraceMs: number,
  killGraceMs: number,
): Promise<void> {
  const label: string = `child ${String(child.pid ?? 'unknown')}`

  if (exitedAlready(child)) {
    return
  }
  const gone: Promise<void> = goneEvent(child)

  child.kill('SIGTERM')

  try {
    await deadline(termGraceMs, gone, `${label} stop`)

    return
  } catch (err: unknown) {
    process.stderr.write(`${label}: ${messageOf(err)}; escalating to SIGKILL\n`)
  }

  child.kill('SIGKILL')

  try {
    await deadline(killGraceMs, gone, `${label} force stop`)
  } catch (killErr: unknown) {
    throw new Error(`${label} survived SIGTERM and SIGKILL: ${messageOf(killErr)}`, { cause: killErr })
  }
}
