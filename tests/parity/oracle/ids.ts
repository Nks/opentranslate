const queuedIds: string[] = []

export function queueId(value: string): void {
  queuedIds.push(value)
}

export function resetIds(): void {
  queuedIds.length = 0
}

export function randomUUID(): string {
  const next: string | undefined = queuedIds.shift()

  return next ?? globalThis.crypto.randomUUID()
}
