import {
  runWithCallContext,
} from './call-context'
import {
  runWithCallEffects,
} from './vault-effects'
import type {
  CallEffects,
} from './vault-effects'
import {
  takeHttpEffectLines,
} from './fake-client'
import {
  assertBufferAttributable, noteCallDrained,
} from './attribution'
import {
  wiredHandler,
} from './bootstrap'
import {
  errorLine,
  field,
  joinLines,
  NO_PINNED_CLOCK_MESSAGE,
  NO_PINNED_UUID_MESSAGE,
  NOT_WIRED_MESSAGE,
  oracleErrorLine,
  parseRendered,
  plainError,
  resultLine,
  thrownText,
} from './protocol'
import type { RenderedError } from './protocol'

interface StartedCall {
  id: number | null
  effects: CallEffects
  terminal: Promise<string>
}

const startedCalls: Map<number | null, StartedCall> = new Map()

export function hasStartedCall(id: number): boolean {
  return startedCalls.has(id)
}

async function terminalLineForCall(
  id: number | null,
  channel: unknown,
  args: unknown,
): Promise<string> {
  const handler = wiredHandler(channel)

  if (handler === null) {
    return plainError(id, NOT_WIRED_MESSAGE)
  }

  try {
    return resultLine(id, await handler({}, args === null ? undefined : args))
  } catch (err: unknown) {
    const rendered: string = thrownText(err)
    const parts: RenderedError = parseRendered(rendered)

    if (parts.message === NO_PINNED_UUID_MESSAGE || parts.message === NO_PINNED_CLOCK_MESSAGE) {
      return plainError(id, parts.message)
    }

    return errorLine(id, parts, rendered)
  }
}

function registerCall(
  id: number | null,
  channel: unknown,
  args: unknown,
): StartedCall {
  const effects: CallEffects = {
    id,
    lines: [],
  }
  const terminal: Promise<string> = runWithCallContext(
    {
      id,
    },
    (): Promise<string> => runWithCallEffects(
      effects,
      (): Promise<string> => terminalLineForCall(id, channel, args),
    ),
  ).catch((err: unknown): string => oracleErrorLine(id, err))
  const call: StartedCall = {
    id,
    effects,
    terminal,
  }

  startedCalls.set(id, call)

  return call
}

async function drainCall(call: StartedCall): Promise<string> {
  startedCalls.delete(call.id)

  const terminal: string = await call.terminal
  const httpLines: string[] = await takeHttpEffectLines(call.id)

  return joinLines([
    ...call.effects.lines,
    ...httpLines,
    terminal,
  ])
}

export function startCall(id: number, request: unknown): void {
  registerCall(id, field(request, 'channel'), field(request, 'args'))
}

export async function waitCall(id: number): Promise<string | null> {
  const call: StartedCall | undefined = startedCalls.get(id)

  return call === undefined ? null : drainCall(call)
}

export async function runCall(id: number | null, request: unknown): Promise<string> {
  return drainCall(registerCall(id, field(request, 'channel'), field(request, 'args')))
}

export function resetCalls(): void {
  for (const id of startedCalls.keys()) {
    noteCallDrained(id)
  }

  startedCalls.clear()
  assertBufferAttributable()
}
