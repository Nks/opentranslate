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

function switchResultRecord(error: string | null): Record<string, unknown> {
  return {
    languages: [],
    capabilities: {
      textTranslation: false,
      languageDetection: false,
      supportedLanguagesDiscovery: false,
      documentTranslation: false,
    },
    selection: {
      source: {
        mode: 'auto',
      },
      target: null,
    },
    error,
  }
}

function switchResultLine(id: number, error: string | null): Record<string, unknown> {
  return {
    t: 'result',
    id,
    result: switchResultRecord(error),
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

  it('compares switch error strings by app_text and detail presence', () => {
    expect(pointers(
      switchResultLine(1, 'libretranslate: network error \u2014 fetch failed'),
      switchResultLine(1, 'libretranslate: network error \u2014 error sending request'),
    )).toEqual([])
    expect(pointers(
      switchResultLine(1, 'google: failed to obtain access token \u2014 request to ' +
      'https://oauth2.googleapis.com/token failed, reason: socket hang up'),
      switchResultLine(1, 'google: failed to obtain access token \u2014 ' +
      'google: network error \u2014 error sending request'),
    )).toEqual([])
    expect(pointers(
      switchResultLine(1, 'google: failed to obtain access token \u2014 ' +
      'ENOENT: no such file or directory, open \'/data/missing-sa-key.json\''),
      switchResultLine(1, 'google: failed to obtain access token \u2014 ' +
      'No such file or directory (os error 2): /data/missing-sa-key.json'),
    )).toEqual([])
  })

  it('fails a switch error string whose app_text differs', () => {
    expect(pointers(
      switchResultLine(1, 'libretranslate: network error \u2014 fetch failed'),
      switchResultLine(1, 'fetch failed'),
    )).toEqual(['/result/error'])
  })

  it('fails two different non-marker adapter error texts', () => {
    expect(pointers(
      switchResultLine(1, 'libretranslate: http 401 \u2014 Invalid API key'),
      switchResultLine(1, 'libretranslate: http 403 \u2014 Forbidden'),
    )).toEqual(['/result/error'])
  })

  it('fails non-marker adapter texts that differ only after the separator', () => {
    expect(pointers(
      switchResultLine(1, 'libretranslate: http 401 \u2014 Invalid API key'),
      switchResultLine(1, 'libretranslate: http 401 \u2014 Wrong key'),
    )).toEqual(['/result/error'])
  })

  it('fails a switch error string whose detail appears or disappears', () => {
    expect(pointers(
      switchResultLine(1, 'libretranslate: network error \u2014 fetch failed'),
      switchResultLine(1, 'libretranslate: network error'),
    )).toEqual(['/result/error'])
    expect(pointers(
      switchResultLine(1, 'libretranslate: network error \u2014 fetch failed'),
      switchResultLine(1, null),
    )).toEqual(['/result/error'])
  })

  it('keeps comparing the rest of a switch result exactly', () => {
    const left: Record<string, unknown> = switchResultLine(1, null)
    const right: Record<string, unknown> = {
      ...switchResultLine(1, null),
      result: {
        ...switchResultRecord(null),
        languages: [
          {
            code: 'en',
            name: 'English',
          },
        ],
      },
    }

    expect(pointers(left, right)).toEqual(['/result/languages'])
  })

  it('fails switch result lines whose request ids differ', () => {
    expect(pointers(
      switchResultLine(4, null),
      switchResultLine(5, null),
    )).toEqual(['/id'])
  })

  it('fails a switch result line with an extra top-level key', () => {
    expect(pointers(
      switchResultLine(1, null),
      {
        ...switchResultLine(1, null),
        extra: true,
      },
    )).toEqual(['/extra'])
  })

  it('fails a switch result with an extra key inside result', () => {
    expect(pointers(
      switchResultLine(1, null),
      {
        ...switchResultLine(1, null),
        result: {
          ...switchResultRecord(null),
          extra: 1,
        },
      },
    )).toEqual(['/result/extra'])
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
