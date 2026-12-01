import { AsyncLocalStorage } from 'node:async_hooks'

export interface CallEffects {
  id: number | null
  lines: string[]
}

const callEffects: AsyncLocalStorage<CallEffects> = new AsyncLocalStorage<CallEffects>()

export function runWithCallEffects<T>(
  effects: CallEffects,
  task: () => Promise<T>,
): Promise<T> {
  return callEffects.run(effects, task)
}

export function emitEffectLine(buildLine: (id: number | null) => string): void {
  const effects: CallEffects | undefined = callEffects.getStore()

  if (effects === undefined) {
    process.stdout.write(`${buildLine(null)}\n`)

    return
  }

  effects.lines.push(buildLine(effects.id))
}
