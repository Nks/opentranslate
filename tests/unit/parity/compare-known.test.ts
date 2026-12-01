import {
  describe, expect, it,
} from 'vitest'
import {
  coversPointer,
  entryMatches,
  knownEntryKey,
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

  it('rejects duplicate entries with the same case, id and pointer', () => {
    const entry: Record<string, unknown> = {
      case: 'storage/a',
      id: 1,
      pointer: '/result/x',
      reason: 'r',
      source: 'S1',
    }

    expect((): KnownDifference[] => parseKnownDifferences([entry, { ...entry }]))
      .toThrow(/duplicate entry storage\/a 1 \/result\/x/u)
    expect(parseKnownDifferences([
      entry,
      {
        ...entry,
        pointer: '/result/y',
      },
      {
        ...entry,
        id: 2,
      },
      {
        ...entry,
        case: 'storage/b',
      },
      {
        ...entry,
        id: null,
      },
      {
        ...entry,
        pointer: '',
      },
    ])).toHaveLength(6)
  })

  it('keys an entry by case, id and pointer', () => {
    expect(knownEntryKey(entry)).toBe('storage/secrets-empty-secret-retest 3 /result/present')
    expect(knownEntryKey({
      caseName: 'storage/a',
      requestId: null,
      pointer: '',
      reason: 'r',
      source: 'S1',
    })).toBe('storage/a null ')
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
