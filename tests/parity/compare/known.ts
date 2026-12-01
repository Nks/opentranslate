import {
  field,
  isRecord,
  readNumber,
  readString,
  thrownText,
} from '@tests/parity/oracle/protocol'

export interface KnownDifference {
  caseName: string
  requestId: number | null
  pointer: string
  rustExpected: string
  reason: string
  source: string
}

interface PointerValue {
  found: boolean
  value: unknown
}

function requiredString(entry: unknown, key: string): string {
  const value: string | null = readString(field(entry, key))

  if (value === null) {
    throw new Error(`known-differences: entry "${key}" must be a string`)
  }

  return value
}

function requiredJsonText(entry: unknown, key: string): string {
  const text: string = requiredString(entry, key)

  try {
    JSON.parse(text)
  } catch (err: unknown) {
    throw new Error(
      `known-differences: entry "${key}" must be valid JSON: ${thrownText(err)}`,
      {
        cause: err,
      },
    )
  }

  return text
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
    rustExpected: requiredJsonText(entry, 'rust_expected'),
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

function unescapeToken(token: string): string {
  return token.replace(/~1/gu, '/').replace(/~0/gu, '~')
}

function pointerTokens(pointer: string): string[] {
  if (pointer === '') {
    return []
  }

  return pointer.split('/').slice(1).map(unescapeToken)
}

function tokenChild(source: unknown, token: string): PointerValue {
  if (isRecord(source) && Object.hasOwn(source, token)) {
    return {
      found: true,
      value: source[token],
    }
  }

  if (Array.isArray(source)) {
    const index: number = Number(token)

    if (Number.isInteger(index) && index >= 0 && index < source.length) {
      return {
        found: true,
        value: source[index],
      }
    }
  }

  return {
    found: false,
    value: undefined,
  }
}

function valueAtPointer(source: unknown, pointer: string): PointerValue {
  let current: unknown = source

  for (const token of pointerTokens(pointer)) {
    const child: PointerValue = tokenChild(current, token)

    if (!child.found) {
      return child
    }

    current = child.value
  }

  return {
    found: true,
    value: current,
  }
}

function canonicalJson(value: unknown): string {
  if (Array.isArray(value)) {
    return `[${value.map(canonicalJson).join(',')}]`
  }

  if (isRecord(value)) {
    const parts: string[] = Object.keys(value).sort()
      .map((key: string): string => `${JSON.stringify(key)}:${canonicalJson(value[key])}`)

    return `{${parts.join(',')}}`
  }

  if (value === undefined) {
    return 'null'
  }

  return JSON.stringify(value)
}

export function rustExpectedMatches(entry: KnownDifference, rustLine: unknown): boolean {
  const expected: unknown = JSON.parse(entry.rustExpected)
  const actual: PointerValue = valueAtPointer(rustLine, entry.pointer)

  return actual.found && canonicalJson(actual.value) === canonicalJson(expected)
}
