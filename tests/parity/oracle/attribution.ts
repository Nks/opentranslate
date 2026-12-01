import {
  PARITY_CALL_FIELD, UNATTRIBUTED_HTTP_MESSAGE, field, readNumber, readString,
} from './protocol'

const bufferedEntriesByCall: Map<number, unknown[]> = new Map()
const finishedCallIds: Set<number> = new Set()

function callOfEntry(entry: unknown): number | null {
  return readNumber(field(entry, PARITY_CALL_FIELD))
}

export function unattributedError(entry: unknown): Error {
  const method: string = readString(field(entry, 'method')) ?? ''
  const path: string = readString(field(entry, 'path')) ?? ''

  return new Error(`${UNATTRIBUTED_HTTP_MESSAGE}: ${method} ${path}`)
}

export function assertBufferAttributable(): void {
  for (const [call, entries] of bufferedEntriesByCall) {
    const first: unknown = entries[0]

    if (first !== undefined && finishedCallIds.has(call)) {
      throw unattributedError(first)
    }
  }
}

export function takeBufferedEntries(id: number | null): unknown[] {
  if (id === null) {
    return []
  }

  const buffered: unknown[] | undefined = bufferedEntriesByCall.get(id)

  if (buffered === undefined) {
    return []
  }

  bufferedEntriesByCall.delete(id)

  return buffered
}

export function attributeEntry(id: number | null, entry: unknown, own: unknown[]): void {
  const call: number | null = callOfEntry(entry)

  if (call === null) {
    throw unattributedError(entry)
  }

  if (id !== null && call === id) {
    own.push(entry)

    return
  }

  if (finishedCallIds.has(call)) {
    throw unattributedError(entry)
  }

  const buffered: unknown[] | undefined = bufferedEntriesByCall.get(call)

  if (buffered === undefined) {
    bufferedEntriesByCall.set(call, [entry])
  } else {
    buffered.push(entry)
  }
}

export function noteCallDrained(id: number | null): void {
  if (id !== null) {
    finishedCallIds.add(id)
  }
}

export function clearAttribution(): void {
  bufferedEntriesByCall.clear()
  finishedCallIds.clear()
}
