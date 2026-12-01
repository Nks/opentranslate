import { NO_PINNED_UUID_MESSAGE } from './protocol'

const queuedIds: string[] = []

export function queueId(value: string): void {
  queuedIds.push(value)
}

export function resetIds(): void {
  queuedIds.length = 0
}

export function randomUUID(): string {
  const next: string | undefined = queuedIds.shift()

  if (next === undefined) {
    throw new Error(NO_PINNED_UUID_MESSAGE)
  }

  return next
}
