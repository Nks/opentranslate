import {
  field,
  isRecord,
  readNumber,
  readString,
} from '@tests/parity/oracle/protocol'

export interface KnownDifference {
  caseName: string
  requestId: number | null
  pointer: string
  reason: string
  source: string
}

function requiredString(entry: unknown, key: string): string {
  const value: string | null = readString(field(entry, key))

  if (value === null) {
    throw new Error(`known-differences: entry "${key}" must be a string`)
  }

  return value
}

function knownDifferenceOf(entry: unknown): KnownDifference {
  if (!isRecord(entry)) {
    throw new Error('known-differences: every entry must be an object')
  }

  const idField: unknown = field(entry, 'id')
  const requestId: number | null = idField === null ? null : readNumber(idField)

  if (requestId === null && idField !== null) {
    throw new Error('known-differences: entry "id" must be a number or null')
  }

  return {
    caseName: requiredString(entry, 'case'),
    requestId,
    pointer: requiredString(entry, 'pointer'),
    reason: requiredString(entry, 'reason'),
    source: requiredString(entry, 'source'),
  }
}

export function parseKnownDifferences(source: unknown): KnownDifference[] {
  if (!Array.isArray(source)) {
    throw new Error('known-differences: the file must hold a JSON array')
  }

  const entries: KnownDifference[] = source.map(knownDifferenceOf)
  const seen: Set<string> = new Set()

  for (const entry of entries) {
    const key: string = knownEntryKey(entry)

    if (seen.has(key)) {
      throw new Error(`known-differences: duplicate entry ${key}`)
    }

    seen.add(key)
  }

  return entries
}

export function knownEntryKey(entry: KnownDifference): string {
  return `${entry.caseName} ${String(entry.requestId)} ${entry.pointer}`
}

export function coversPointer(pointer: string, entryPointer: string): boolean {
  return entryPointer === '' || pointer === entryPointer || pointer.startsWith(`${entryPointer}/`)
}

export function entryMatches(
  entry: KnownDifference,
  caseName: string,
  requestId: number | null,
  pointer: string,
): boolean {
  return entry.caseName === caseName && entry.requestId === requestId &&
    coversPointer(pointer, entry.pointer)
}

export function requestIdOfLine(line: unknown): number | null {
  return readNumber(field(line, 'id'))
}
