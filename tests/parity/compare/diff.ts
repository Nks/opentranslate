import { splitAdapterErrorText } from '@tests/parity/oracle/message-split'
import type { MessageParts } from '@tests/parity/oracle/message-split'
import { isRecord } from '@tests/parity/oracle/protocol'

export type DetailState = 'absent' | 'null' | 'text'

const switchErrorPointer: string = '/result/error'
const providerSwitchResultFields: readonly string[] = [
  'languages',
  'capabilities',
  'selection',
  'error',
]

function pointerChild(pointer: string, key: string): string {
  const escaped: string = key.replace(/~/gu, '~0').replace(/\//gu, '~1')

  return `${pointer}/${escaped}`
}

function isComparableEqual(left: unknown, right: unknown): boolean {
  if (left === null || right === null) {
    return left === right
  }

  if (typeof left === 'number' && typeof right === 'number') {
    return Object.is(left, right)
  }

  if (typeof left === 'object' || typeof right === 'object') {
    return false
  }

  return left === right
}

export function diffValues(left: unknown, right: unknown, pointer: string): string[] {
  if (isRecord(left) && isRecord(right)) {
    return diffRecords(left, right, pointer)
  }

  if (Array.isArray(left) && Array.isArray(right)) {
    return diffArrays(left, right, pointer)
  }

  if (isComparableEqual(left, right)) {
    return []
  }

  return [pointer]
}

function keySet(left: Record<string, unknown>, right: Record<string, unknown>): string[] {
  const names: Set<string> = new Set([...Object.keys(left), ...Object.keys(right)])

  return [...names].sort()
}

function diffRecords(
  left: Record<string, unknown>,
  right: Record<string, unknown>,
  pointer: string,
): string[] {
  const pointers: string[] = []

  for (const name of keySet(left, right)) {
    if (!(name in left) || !(name in right)) {
      pointers.push(pointerChild(pointer, name))

      continue
    }

    pointers.push(...diffValues(left[name], right[name], pointerChild(pointer, name)))
  }

  return pointers
}

function diffArrays(left: unknown[], right: unknown[], pointer: string): string[] {
  if (left.length !== right.length) {
    return [pointer]
  }

  const pointers: string[] = []

  for (let index = 0; index < left.length; index += 1) {
    const position: number = index

    pointers.push(...diffValues(left[position], right[position], `${pointer}/${String(index)}`))
  }

  return pointers
}

export function detailStateOf(line: Record<string, unknown>): DetailState {
  const detail: unknown = line['detail']

  if (detail === undefined) {
    return 'absent'
  }

  if (detail === null) {
    return 'null'
  }

  return 'text'
}

function comparableErrorSide(
  line: Record<string, unknown>,
  state: DetailState,
  strictMessage: boolean,
): Record<string, unknown> {
  const comparable: Record<string, unknown> = {
    ...line,
    detail: state,
  }

  if (!strictMessage) {
    delete comparable['message']
    delete comparable['rendered']
  }

  return comparable
}

interface SwitchResultSide {
  line: Record<string, unknown>
  result: Record<string, unknown>
}

function switchResultSideOf(value: unknown): SwitchResultSide | null {
  if (!isRecord(value) || value['t'] !== 'result') {
    return null
  }

  const result: unknown = value['result']

  if (!isRecord(result)) {
    return null
  }

  for (const name of providerSwitchResultFields) {
    if (!Object.hasOwn(result, name)) {
      return null
    }
  }

  return {
    line: value,
    result,
  }
}

function resultWithoutErrorKey(result: Record<string, unknown>): Record<string, unknown> {
  const rest: Record<string, unknown> = {
    ...result,
  }

  delete rest['error']

  return rest
}

function switchErrorStringsDiffer(left: string, right: string): boolean {
  if (left === right) {
    return false
  }

  const leftParts: MessageParts = splitAdapterErrorText(left)
  const rightParts: MessageParts = splitAdapterErrorText(right)

  if (leftParts.appText !== rightParts.appText) {
    return true
  }

  const leftHasDetail: boolean = leftParts.detail !== null
  const rightHasDetail: boolean = rightParts.detail !== null

  return leftHasDetail !== rightHasDetail || (!leftHasDetail && left !== right)
}

function switchErrorDiverges(leftError: unknown, rightError: unknown): boolean {
  if (typeof leftError === 'string' && typeof rightError === 'string') {
    return switchErrorStringsDiffer(leftError, rightError)
  }

  return leftError !== rightError
}

function lineWithoutSwitchError(side: SwitchResultSide): Record<string, unknown> {
  return {
    ...side.line,
    result: resultWithoutErrorKey(side.result),
  }
}

function switchErrorPointers(left: unknown, right: unknown): string[] | null {
  const leftSide: SwitchResultSide | null = switchResultSideOf(left)
  const rightSide: SwitchResultSide | null = switchResultSideOf(right)

  if (leftSide === null || rightSide === null) {
    return null
  }

  const pointers: string[] = diffValues(
    lineWithoutSwitchError(leftSide),
    lineWithoutSwitchError(rightSide),
    '',
  )

  if (switchErrorDiverges(leftSide.result['error'], rightSide.result['error'])) {
    pointers.push(switchErrorPointer)
  }

  return pointers.sort()
}

export function diffTranscriptLine(left: unknown, right: unknown): string[] {
  const switchPointers: string[] | null = switchErrorPointers(left, right)

  if (switchPointers !== null) {
    return switchPointers
  }

  if (isRecord(left) && isRecord(right) && left['t'] === 'error' && right['t'] === 'error') {
    const leftState: DetailState = detailStateOf(left)
    const rightState: DetailState = detailStateOf(right)
    const strictMessage: boolean = leftState === 'null' && rightState === 'null'

    return diffValues(
      comparableErrorSide(left, leftState, strictMessage),
      comparableErrorSide(right, rightState, strictMessage),
      '',
    )
  }

  return diffValues(left, right, '')
}

export function diffNormalizedLines(oracleLines: string[], rustLines: string[]): string[][] {
  const perLine: string[][] = []
  const pairCount: number = Math.min(oracleLines.length, rustLines.length)

  for (let index = 0; index < pairCount; index += 1) {
    const position: number = index

    perLine.push(diffParsedLines(oracleLines[position] ?? '', rustLines[position] ?? ''))
  }

  return perLine
}

function parseOrSelf(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch (_err: unknown) {
    return text
  }
}

function diffParsedLines(oracleLine: string, rustLine: string): string[] {
  if (oracleLine === rustLine) {
    return []
  }

  return diffTranscriptLine(parseOrSelf(oracleLine), parseOrSelf(rustLine))
}
