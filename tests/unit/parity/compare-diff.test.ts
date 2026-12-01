import {
  describe, expect, it,
} from 'vitest'
import {
  detailStateOf,
  diffNormalizedLines,
  diffTranscriptLine,
} from '@tests/parity/compare/diff'

function pointers(left: unknown, right: unknown): string[] {
  return diffTranscriptLine(left, right)
}

function errorLine(id: number, overrides: Record<string, unknown>): Record<string, unknown> {
  return {
    t: 'error',
    id,
    category: 'unknown',
    name: 'Error',
    message: 'Invalid settings update at app.debounceMs: Number must be at most 5000',
    app_text: 'Invalid settings update at app.debounceMs: ',
    detail: 'Number must be at most 5000',
    rendered: '[unknown] Error: Invalid settings update at app.debounceMs: ' +
      'Number must be at most 5000',
    ...overrides,
  }
}

describe('compare diff', () => {
  it('ignores object key order', () => {
    const left: Record<string, unknown> = {
      a: 1,
      b: {
        c: 2,
        d: [3],
      },
    }
    const right: Record<string, unknown> = {
      b: {
        d: [3],
        c: 2,
      },
      a: 1,
    }

    expect(pointers(left, right)).toEqual([])
  })

  it('keeps array order', () => {
    const left: Record<string, unknown> = {
      rows: ['first', 'second'],
    }
    const right: Record<string, unknown> = {
      rows: ['second', 'first'],
    }

    expect(pointers(left, right)).toEqual(['/rows/0', '/rows/1'])
  })

  it('reports a differing array length at the array itself', () => {
    const left: Record<string, unknown> = {
      rows: ['only'],
    }
    const right: Record<string, unknown> = {
      rows: ['only', 'extra'],
    }

    expect(pointers(left, right)).toEqual(['/rows'])
  })

  it('reports missing keys on each side at the key', () => {
    const left: Record<string, unknown> = {
      app: {
        theme: 'dark',
        legacy: true,
      },
    }
    const right: Record<string, unknown> = {
      app: {
        theme: 'dark',
        added: 1,
      },
    }

    expect(pointers(left, right)).toEqual(['/app/added', '/app/legacy'])
  })

  it('reports a type change at the value', () => {
    const left: Record<string, unknown> = {
      data: {
        present: true,
      },
    }
    const right: Record<string, unknown> = {
      data: 'no file',
    }

    expect(pointers(left, right)).toEqual(['/data'])
  })

  it('escapes JSON pointer tokens in object keys', () => {
    const left: Record<string, unknown> = {
      'a/b': 1,
      'c~d': 2,
    }
    const right: Record<string, unknown> = {
      'a/b': 2,
      'c~d': 3,
    }

    expect(pointers(left, right)).toEqual(['/a~1b', '/c~0d'])
  })

  it('compares error detail by presence, not text', () => {
    const otherTail: string = 'Number too big (5000)'

    expect(pointers(
      errorLine(1, {}),
      errorLine(1, {
        detail: otherTail,
        message: `Invalid settings update at app.debounceMs: ${otherTail}`,
      }),
    )).toEqual([])
  })

  it('fails an error line whose detail appears or disappears', () => {
    expect(pointers(
      errorLine(1, {}),
      errorLine(1, {
        detail: null,
        message: 'short',
        rendered: '[unknown] Error: short',
      }),
    )).toEqual(['/detail'])
  })

  it('compares error message and rendered only when both details are null', () => {
    const nullDetail: Record<string, unknown> = errorLine(1, {
      detail: null,
      message: 'first text',
      rendered: '[unknown] Error: first text',
    })
    const otherNull: Record<string, unknown> = errorLine(1, {
      detail: null,
      message: 'second text',
      rendered: '[unknown] Error: second text',
    })

    expect(pointers(nullDetail, otherNull)).toEqual(['/message', '/rendered'])
  })

  it('compares error app_text exactly', () => {
    expect(pointers(
      errorLine(1, {}),
      errorLine(1, {
        app_text: 'Invalid settings update at app.theme: ',
      }),
    )).toEqual(['/app_text'])
  })

  it('compares error category and name exactly', () => {
    expect(pointers(
      errorLine(1, {}),
      errorLine(1, {
        category: 'internal_app_error',
        name: 'TypeError',
      }),
    )).toEqual(['/category', '/name'])
  })

  it('falls back to whole-line diff when only one side is an error', () => {
    const left: string = JSON.stringify(errorLine(1, {}))
    const right: string = JSON.stringify({
      t: 'result',
      id: 1,
      result: null,
    })

    expect(diffNormalizedLines([left], [right]).flat()).toContain('/t')
  })

  it('marks error detail absent distinctly from null', () => {
    const line: Record<string, unknown> = errorLine(1, {})
    const absentLine: Record<string, unknown> = {
      ...line,
      detail: undefined,
    }
    const nullLine: Record<string, unknown> = {
      ...line,
      detail: null,
    }

    expect(detailStateOf(absentLine)).toBe('absent')
    expect(detailStateOf(nullLine)).toBe('null')
    expect(detailStateOf(line)).toBe('text')
  })
})
