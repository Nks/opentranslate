import {
  describe, expect, it,
} from 'vitest'
import { evaluateCase } from '@tests/parity/compare/evaluate'
import type {
  CaseReport,
  RunContexts,
} from '@tests/parity/compare/evaluate'
import { parseKnownDifferences } from '@tests/parity/compare/known'
import type { KnownDifference } from '@tests/parity/compare/known'
import type { TranscriptContext } from '@tests/parity/normalize'

const emptyContext: TranscriptContext = {
  fakeOrigin: '',
  dataDir: '',
}

const contexts: RunContexts = {
  oracle: emptyContext,
  rust: emptyContext,
}

interface PresentPair {
  oracle: string
  rust: string
}

function presentPair(): PresentPair {
  return {
    oracle: JSON.stringify({
      t: 'result',
      id: 2,
      result: {
        present: true,
      },
    }),
    rust: JSON.stringify({
      t: 'result',
      id: 2,
      result: {
        present: false,
      },
    }),
  }
}

const kindSwapOracle: string = JSON.stringify({
  t: 'result',
  id: 1,
  result: {
    stored: true,
  },
})

const kindSwapRust: string = JSON.stringify({
  t: 'error',
  id: 1,
  category: 'internal_app_error',
  message: 'Unknown provider: bogus',
})

function expectedEntry(rustExpected: string): KnownDifference[] {
  return parseKnownDifferences([
    {
      case: 'storage/sample-case',
      id: 2,
      pointer: '/result/present',
      rust_expected: rustExpected,
      reason: 'empty secret removes the stored key',
      source: 'S21',
    },
  ])
}

function wholeLineEntry(rustExpected: string): KnownDifference[] {
  return parseKnownDifferences([
    {
      case: 'storage/sample-case',
      id: 1,
      pointer: '',
      rust_expected: rustExpected,
      reason: 'core rejects unknown provider ids at the boundary',
      source: 'ADR-016',
    },
  ])
}

describe('compare expected rust values', () => {
  it('accepts an entry whose expected value equals the Rust value at the pointer', () => {
    const pair: PresentPair = presentPair()
    const report: CaseReport = evaluateCase(
      'storage/sample-case',
      `${pair.oracle}\n`,
      `${pair.rust}\n`,
      contexts,
      expectedEntry('false'),
    )

    expect(report.failures).toEqual([])
    expect(report.knownHits).toHaveLength(1)
  })

  it('fails a covered pointer whose Rust value is not the expected one', () => {
    const pair: PresentPair = presentPair()
    const report: CaseReport = evaluateCase(
      'storage/sample-case',
      `${pair.oracle}\n`,
      `${pair.rust}\n`,
      contexts,
      expectedEntry('true'),
    )

    expect(report.knownHits).toEqual([])
    expect(report.failures).toHaveLength(1)
    expect(report.failures[0]?.pointers).toEqual(['/result/present'])
    expect(report.failures[0]?.oracleLine).toBe(pair.oracle)
    expect(report.failures[0]?.rustLine).toBe(pair.rust)
  })

  it('accepts a whole-line entry whose expected JSON equals the full Rust line', () => {
    const report: CaseReport = evaluateCase(
      'storage/sample-case',
      `${kindSwapOracle}\n`,
      `${kindSwapRust}\n`,
      contexts,
      wholeLineEntry(JSON.stringify({
        message: 'Unknown provider: bogus',
        id: 1,
        category: 'internal_app_error',
        t: 'error',
      })),
    )

    expect(report.failures).toEqual([])
    expect(report.knownHits).toHaveLength(1)
  })

  it('fails a whole-line entry whose expected value is not the full Rust line', () => {
    const report: CaseReport = evaluateCase(
      'storage/sample-case',
      `${kindSwapOracle}\n`,
      `${kindSwapRust}\n`,
      contexts,
      wholeLineEntry('{"t":"error","id":1}'),
    )

    expect(report.knownHits).toEqual([])
    expect(report.failures).toHaveLength(1)
    expect(report.failures[0]?.pointers).toContain('/t')
    expect(report.failures[0]?.oracleLine).toBe(kindSwapOracle)
    expect(report.failures[0]?.rustLine).toBe(kindSwapRust)
  })
})
