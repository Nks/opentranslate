import {
  describe, expect, it,
} from 'vitest'
import {
  coversPointer,
  entryMatches,
  parseKnownDifferences,
  requestIdOfLine,
} from '@tests/parity/compare/known'
import type { KnownDifference } from '@tests/parity/compare/known'

const entry: KnownDifference = {
  caseName: 'storage/secrets-empty-secret-retest',
  requestId: 3,
  pointer: '/result/present',
  reason: 'empty secret removes the stored key',
  source: 'S21',
}

describe('compare known differences', () => {
  it('parses the known-differences file shape', () => {
    const parsed: KnownDifference[] = parseKnownDifferences([
      {
        case: 'storage/settings-update-unknown-provider-id',
        id: 1,
        pointer: '',
        reason: 'core rejects unknown provider ids at the boundary',
        source: 'ADR-016',
      },
      {
        case: 'storage/secrets-set-and-test-persisted',
        id: null,
        pointer: '/data/google/cipher',
        reason: 'keys live in the OS keystore',
        source: 'ADR-005, S8',
      },
    ])

    expect(parsed).toEqual([
      {
        caseName: 'storage/settings-update-unknown-provider-id',
        requestId: 1,
        pointer: '',
        reason: 'core rejects unknown provider ids at the boundary',
        source: 'ADR-016',
      },
      {
        caseName: 'storage/secrets-set-and-test-persisted',
        requestId: null,
        pointer: '/data/google/cipher',
        reason: 'keys live in the OS keystore',
        source: 'ADR-005, S8',
      },
    ])
  })

  it('rejects a file that is not an array', () => {
    expect((): KnownDifference[] => parseKnownDifferences({})).toThrow(/JSON array/u)
  })

  it('rejects entries missing required fields', () => {
    expect(() => parseKnownDifferences([
      {
        case: 'a/b',
        id: 1,
      },
    ])).toThrow(/pointer/u)
    expect((): KnownDifference[] => parseKnownDifferences([
      {
        case: 'a/b',
        id: '3',
        pointer: '',
        reason: 'r',
        source: 's',
      },
    ])).toThrow(/id/u)
  })

  it('covers a pointer at, below, or nowhere near the entry pointer', () => {
    expect(coversPointer('/result/present', '/result/present')).toBe(true)
    expect(coversPointer('/result/present/deep', '/result/present')).toBe(true)
    expect(coversPointer('/result/presented', '/result/present')).toBe(false)
    expect(coversPointer('/anything', '')).toBe(true)
  })

  it('matches an entry by case, request id and pointer', () => {
    expect(entryMatches(entry, entry.caseName, 3, '/result/present')).toBe(true)
    expect(entryMatches(entry, entry.caseName, 3, '/result/present/sub')).toBe(true)
    expect(entryMatches(entry, entry.caseName, 4, '/result/present')).toBe(false)
    expect(entryMatches(entry, 'storage/other', 3, '/result/present')).toBe(false)
    expect(entryMatches(entry, entry.caseName, 3, '/result/stored')).toBe(false)
  })

  it('reads the request id of a transcript line', () => {
    expect(requestIdOfLine({
      t: 'result',
      id: 7,
    })).toBe(7)
    expect(requestIdOfLine({
      t: 'error',
      id: null,
    })).toBeNull()
    expect(requestIdOfLine('not json')).toBeNull()
  })
})
