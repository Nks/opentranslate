import {
  describe, expect, it,
} from 'vitest'
import {
  evaluateCase,
  lineCountPointer,
} from '@tests/parity/compare/evaluate'
import type {
  CaseReport,
  RunContexts,
} from '@tests/parity/compare/evaluate'
import { parseKnownDifferences } from '@tests/parity/compare/known'
import type { KnownDifference } from '@tests/parity/compare/known'
import { transcriptContextFor } from '@tests/parity/compare/runner'
import type { TranscriptContext } from '@tests/parity/normalize'

const emptyContext: TranscriptContext = {
  fakeOrigin: '',
  dataDir: '',
}

const contexts: RunContexts = {
  oracle: emptyContext,
  rust: emptyContext,
}

const entries: KnownDifference[] = []

function run(oracleOutput: string, rustOutput: string): CaseReport {
  return evaluateCase('storage/sample-case', oracleOutput, rustOutput, contexts, entries)
}

function keySwappedResult(id: number): string {
  return JSON.stringify({
    result: {
      stored: true,
      app: {
        debounceMs: 600,
        theme: 'dark',
      },
    },
    id,
    t: 'result',
  })
}

function zodError(id: number, tail: string): string {
  const message: string = `Invalid settings update at app.debounceMs: ${tail}`

  return JSON.stringify({
    t: 'error',
    id,
    category: 'unknown',
    name: 'Error',
    message,
    app_text: 'Invalid settings update at app.debounceMs: ',
    detail: tail,
    rendered: `[unknown] Error: ${message}`,
  })
}

describe('compare evaluation', () => {
  it('passes identical transcripts and counts their lines', () => {
    const output: string = `${JSON.stringify({
      t: 'result',
      id: 1,
      result: null,
    })}\n`
    const report: CaseReport = run(output, output)

    expect(report.lineCount).toBe(1)
    expect(report.failures).toEqual([])
    expect(report.knownHits).toEqual([])
  })

  it('passes when both sides disagree only on object key order', () => {
    const base: string = JSON.stringify({
      t: 'result',
      id: 1,
      result: {
        app: {
          theme: 'dark',
          debounceMs: 600,
        },
        stored: true,
      },
    })

    expect(run(`${base}\n`, `${keySwappedResult(1)}\n`).failures).toEqual([])
  })

  it('fails when array order differs', () => {
    const first: string = JSON.stringify({
      t: 'result',
      id: 1,
      result: ['a', 'b'],
    })
    const second: string = JSON.stringify({
      t: 'result',
      id: 1,
      result: ['b', 'a'],
    })
    const report: CaseReport = run(`${first}\n`, `${second}\n`)

    expect(report.failures).toHaveLength(1)
    expect(report.failures[0]?.pointers).toEqual(['/result/0', '/result/1'])
    expect(report.failures[0]?.requestId).toBe(1)
    expect(report.failures[0]?.oracleLine).toBe(first)
    expect(report.failures[0]?.rustLine).toBe(second)
  })

  it('applies transcript normalization before comparing', () => {
    const shape: string = JSON.stringify({
      t: 'http',
      id: 5,
      method: 'POST',
      host: '127.0.0.1:PORT',
      body_form: ['assertion=header.payload.signature'],
    })
    const first: string = shape.replace('PORT', '8111')
    const second: string = shape.replace('PORT', '9222')
    const contextsByOrigin: typeof contexts = {
      oracle: {
        fakeOrigin: 'http://127.0.0.1:8111',
        dataDir: '',
      },
      rust: {
        fakeOrigin: 'http://127.0.0.1:9222',
        dataDir: '',
      },
    }
    const report: CaseReport = evaluateCase(
      'storage/sample-case',
      `${first}\n`,
      `${second}\n`,
      contextsByOrigin,
      entries,
    )

    expect(report.failures).toEqual([])
  })

  it('detects the fake origin for a run context and falls back to empty', () => {
    expect(transcriptContextFor('{"endpoint":"http://127.0.0.1:4321"}').fakeOrigin)
      .toBe('http://127.0.0.1:4321')
    expect(transcriptContextFor('{"endpoint":"https://libretranslate.com"}').fakeOrigin).toBe('')
    expect(transcriptContextFor('{"endpoint":"http://127.0.0.1:4321"}').dataDir).toBe('')
  })

  it('consumes a matching known difference and reports no failure', () => {
    const known: KnownDifference[] = parseKnownDifferences([
      {
        case: 'storage/sample-case',
        id: 2,
        pointer: '/result/present',
        reason: 'empty secret removes the stored key',
        source: 'S21',
      },
    ])
    const oracle: string = JSON.stringify({
      t: 'result',
      id: 2,
      result: {
        present: true,
        lastUpdated: 'x',
      },
    })
    const rust: string = JSON.stringify({
      t: 'result',
      id: 2,
      result: {
        present: false,
        lastUpdated: 'x',
      },
    })
    const report: CaseReport = evaluateCase(
      'storage/sample-case',
      `${oracle}\n`,
      `${rust}\n`,
      contexts,
      known,
    )

    expect(report.failures).toEqual([])
    expect(report.knownHits).toEqual(known)
  })

  it('leaves a difference uncovered by the known entry failing', () => {
    const known: KnownDifference[] = parseKnownDifferences([
      {
        case: 'storage/sample-case',
        id: 2,
        pointer: '/result/lastUpdated',
        reason: 'wrong spot',
        source: 'S21',
      },
    ])
    const oracle: string = JSON.stringify({
      t: 'result',
      id: 2,
      result: {
        present: true,
      },
    })
    const rust: string = JSON.stringify({
      t: 'result',
      id: 2,
      result: {
        present: false,
      },
    })
    const report: CaseReport = evaluateCase(
      'storage/sample-case',
      `${oracle}\n`,
      `${rust}\n`,
      contexts,
      known,
    )

    expect(report.knownHits).toEqual([])
    expect(report.failures).toHaveLength(1)
    expect(report.failures[0]?.pointers).toEqual(['/result/present'])
  })

  it('fails a missing oracle line and an extra oracle line', () => {
    const single: string = JSON.stringify({
      t: 'result',
      id: 1,
      result: null,
    })
    const missingReport: CaseReport = run(`${single}\n`, `${single}\n${single}\n`)

    expect(missingReport.failures).toHaveLength(1)
    expect(missingReport.failures[0]?.pointers).toEqual([lineCountPointer])
    expect(missingReport.failures[0]?.lineIndex).toBe(1)
    expect(missingReport.failures[0]?.oracleLine).toBeNull()
    expect(missingReport.failures[0]?.rustLine).toBe(single)

    const extraReport: CaseReport = run(`${single}\n${single}\n`, `${single}\n`)

    expect(extraReport.failures).toHaveLength(1)
    expect(extraReport.failures[0]?.oracleLine).toBe(single)
    expect(extraReport.failures[0]?.rustLine).toBeNull()
    expect(extraReport.lineCount).toBe(2)
  })

  it('passes zod-tailed error lines by ADR-011 without a known entry', () => {
    const report: CaseReport = run(
      `${zodError(1, 'Number must be at most 5000')}\n`,
      `${zodError(1, 'Too big: expected number to be <=5000')}\n`,
    )

    expect(report.failures).toEqual([])
  })

  it('fails a whole-line difference that no entry covers', () => {
    const oracle: string = JSON.stringify({
      t: 'result',
      id: 1,
      result: {
        stored: true,
      },
    })
    const rust: string = JSON.stringify({
      t: 'error',
      id: 1,
      category: 'internal_app_error',
      name: 'Error',
      message: 'Unknown provider: bogus',
      app_text: 'Unknown provider: bogus',
      detail: null,
      rendered: '[internal_app_error] Error: Unknown provider: bogus',
    })
    const report: CaseReport = run(`${oracle}\n`, `${rust}\n`)

    expect(report.failures).toHaveLength(1)
    expect(report.failures[0]?.pointers).toContain('/t')

    const covered: KnownDifference[] = parseKnownDifferences([
      {
        case: 'storage/sample-case',
        id: 1,
        pointer: '',
        reason: 'core rejects unknown provider ids at the boundary',
        source: 'ADR-016',
      },
    ])
    const coveredReport: CaseReport = evaluateCase(
      'storage/sample-case',
      `${oracle}\n`,
      `${rust}\n`,
      contexts,
      covered,
    )

    expect(coveredReport.failures).toEqual([])
    expect(coveredReport.knownHits).toEqual(covered)
  })
})
