import { diffNormalizedLines } from '@tests/parity/compare/diff'
import {
  entryMatches,
  knownEntryKey,
  requestIdOfLine,
  rustExpectedMatches,
} from '@tests/parity/compare/known'
import type { KnownDifference } from '@tests/parity/compare/known'
import { normalizeTranscriptLine } from '@tests/parity/normalize'
import type { TranscriptContext } from '@tests/parity/normalize'

export interface CaseReport {
  name: string
  lineCount: number
  knownHits: KnownDifference[]
  failures: CompareFailure[]
}

export interface CompareFailure {
  caseName: string
  lineIndex: number
  requestId: number | null
  pointers: string[]
  oracleLine: string | null
  rustLine: string | null
}

export const lineCountPointer: string = 'line-count'

export interface RunContexts {
  oracle: TranscriptContext
  rust: TranscriptContext
}

interface PointerClassification {
  uncovered: string[]
  matched: KnownDifference[]
}

function splitTranscriptLines(output: string): string[] {
  const body: string = output.replace(/\n+$/u, '')

  if (body === '') {
    return []
  }

  return body.split('\n')
}

function normalizedLines(output: string, context: TranscriptContext): string[] {
  return splitTranscriptLines(output)
    .map((line: string): string => normalizeTranscriptLine(line, context))
}

function parseLine(line: string): unknown {
  try {
    return JSON.parse(line)
  } catch (_err: unknown) {
    return line
  }
}

function requestIdFromText(oracleLine: string | null, rustLine: string | null): number | null {
  if (oracleLine !== null) {
    return requestIdOfLine(parseLine(oracleLine))
  }

  if (rustLine !== null) {
    return requestIdOfLine(parseLine(rustLine))
  }

  return null
}

function classifyPointers(
  caseName: string,
  requestId: number | null,
  pointers: string[],
  entries: KnownDifference[],
  rustLine: unknown,
): PointerClassification {
  const acceptedKeys: Set<string> = new Set()
  const uncovered: string[] = []

  for (const pointer of pointers) {
    const covering: KnownDifference[] = entries.filter(
      (entry: KnownDifference): boolean => entryMatches(entry, caseName, requestId, pointer) &&
        rustExpectedMatches(entry, rustLine),
    )

    if (covering.length === 0) {
      uncovered.push(pointer)
    }

    for (const entry of covering) {
      acceptedKeys.add(knownEntryKey(entry))
    }
  }

  const matched: KnownDifference[] = entries.filter(
    (entry: KnownDifference): boolean => acceptedKeys.has(knownEntryKey(entry)),
  )

  return {
    uncovered,
    matched,
  }
}

function countFailure(
  caseName: string,
  lineIndex: number,
  oracleLines: string[],
  rustLines: string[],
): CompareFailure {
  return {
    caseName,
    lineIndex,
    requestId: requestIdFromText(oracleLines[lineIndex] ?? null, rustLines[lineIndex] ?? null),
    pointers: [lineCountPointer],
    oracleLine: oracleLines[lineIndex] ?? null,
    rustLine: rustLines[lineIndex] ?? null,
  }
}

interface ClassifiedFailures {
  failures: CompareFailure[]
  knownHits: KnownDifference[]
}

function classifyDifferences(
  caseName: string,
  oracleLines: string[],
  rustLines: string[],
  entries: KnownDifference[],
): ClassifiedFailures {
  const failures: CompareFailure[] = []
  const knownHits: KnownDifference[] = []
  const pointersPerLine: string[][] = diffNormalizedLines(oracleLines, rustLines)

  for (const [lineIndex, pointers] of pointersPerLine.entries()) {
    if (pointers.length === 0) {
      continue
    }

    const oracleLine: string = oracleLines[lineIndex] ?? ''
    const rustLine: string = rustLines[lineIndex] ?? ''
    const requestId: number | null = requestIdOfLine(parseLine(oracleLine))
    const result: PointerClassification = classifyPointers(
      caseName,
      requestId,
      pointers,
      entries,
      parseLine(rustLine),
    )

    knownHits.push(...result.matched)

    if (result.uncovered.length > 0) {
      failures.push({
        caseName,
        lineIndex,
        requestId,
        pointers: result.uncovered,
        oracleLine,
        rustLine,
      })
    }
  }

  return {
    failures,
    knownHits,
  }
}

export function evaluateCase(
  caseName: string,
  oracleOutput: string,
  rustOutput: string,
  contexts: RunContexts,
  entries: KnownDifference[],
): CaseReport {
  const oracleLines: string[] = normalizedLines(oracleOutput, contexts.oracle)
  const rustLines: string[] = normalizedLines(rustOutput, contexts.rust)
  const failures: CompareFailure[] = []
  const pairedCount: number = Math.min(oracleLines.length, rustLines.length)
  const totalCount: number = Math.max(oracleLines.length, rustLines.length)

  for (let index = pairedCount; index < totalCount; index += 1) {
    failures.push(countFailure(caseName, index, oracleLines, rustLines))
  }

  const classified: ClassifiedFailures = classifyDifferences(
    caseName,
    oracleLines,
    rustLines,
    entries,
  )

  return {
    name: caseName,
    lineCount: totalCount,
    knownHits: classified.knownHits,
    failures: [...failures, ...classified.failures],
  }
}
