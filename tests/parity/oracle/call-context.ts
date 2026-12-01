import { AsyncLocalStorage } from 'node:async_hooks'

export interface CallContext {
  id: number | null
}

const callContext: AsyncLocalStorage<CallContext> = new AsyncLocalStorage<CallContext>()

export function runWithCallContext<T>(
  context: CallContext,
  task: () => Promise<T>,
): Promise<T> {
  return callContext.run(context, task)
}

export function currentCallId(): number | null {
  const context: CallContext | undefined = callContext.getStore()

  return context?.id ?? null
}
