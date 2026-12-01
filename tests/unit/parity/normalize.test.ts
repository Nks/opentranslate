import {
  describe, expect, it,
} from 'vitest'
import { normalizeTranscriptLine } from '@tests/parity/normalize'
import type { TranscriptContext } from '@tests/parity/normalize'

const fakeOrigin: string = 'http://127.0.0.1:43210'
const dataDir: string = '/tmp/translator-rn-oracle3b-normalize-abc123'
const tokenHeader: string = 'eyJhbGciOiJSUzI1NiJ9'
const tokenPayload: string = 'eyJhdWQiOiJodHRwczovL29hdXRoMi5nb29nbGVhcGlzLmNvbS90b2tlbiJ9'
const tokenSignature: string = 'c2lnLXBhcnQtMTIz'

const context: TranscriptContext = {
  fakeOrigin,
  dataDir,
}

const emptyContext: TranscriptContext = {
  fakeOrigin: '',
  dataDir: '',
}

function httpLineWithBodyForm(bodyForm: unknown[]): string {
  return JSON.stringify({
    t: 'http',
    id: 2,
    method: 'POST',
    path: '/token',
    query: {},
    headers: {},
    auth: false,
    body_form: bodyForm,
  })
}

function bodyFormOf(normalized: string): unknown[] {
  const parsed: { body_form: unknown[] } = JSON.parse(normalized)

  return parsed.body_form
}

describe('transcript line normalization', (): void => {
  it('replaces the fake origin wherever it appears in a line', (): void => {
    const line: string = JSON.stringify({
      t: 'dump',
      id: 4,
      what: 'settings',
      data: {
        providers: {
          libretranslate: {
            endpoint: fakeOrigin,
          },
        },
        note: `seen at ${fakeOrigin}/languages`,
      },
    })

    const normalized: string = normalizeTranscriptLine(line, context)

    expect(normalized).not.toContain(fakeOrigin)
    expect(normalized).toContain('"<fake>"')
    expect(normalized).toContain('<fake>/languages')
  })

  it('replaces the run data directory prefix with a placeholder', (): void => {
    const line: string = JSON.stringify({
      t: 'dump',
      id: 4,
      what: 'settings',
      data: {
        providers: {
          google: {
            credentialsJsonPath: `${dataDir}/credentials.json`,
          },
        },
      },
    })

    const normalized: string = normalizeTranscriptLine(line, context)

    expect(normalized).not.toContain(dataDir)
    expect(normalized).toContain('<data>/credentials.json')
  })

  it('masks only the signature segment of an assertion form pair', (): void => {
    const line: string = httpLineWithBodyForm([
      'grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer',
      `assertion=${tokenHeader}.${tokenPayload}.${tokenSignature}`,
    ])

    const normalized: string = normalizeTranscriptLine(line, context)
    const pairs: unknown[] = bodyFormOf(normalized)

    expect(pairs[0]).toBe('grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer')
    expect(pairs[1]).toBe(`assertion=${tokenHeader}.${tokenPayload}.<signature>`)
  })

  it('leaves non-assertion pairs, short assertions, and other lines untouched', (): void => {
    const line: string = httpLineWithBodyForm([
      'assertion=not-a-jwt',
      'q=Hi',
    ])

    expect(normalizeTranscriptLine(line, context)).toBe(line)

    const resultLine: string = JSON.stringify({
      t: 'result',
      id: 1,
      result: {
        assertion: `${tokenHeader}.${tokenPayload}.${tokenSignature}`,
      },
    })

    expect(normalizeTranscriptLine(resultLine, context)).toBe(resultLine)
    expect(normalizeTranscriptLine('plain text line', context)).toBe('plain text line')
  })

  it('replaces the bare fake host of a logged host field with the placeholder', (): void => {
    const directLine: string = JSON.stringify({
      t: 'http',
      id: 1,
      method: 'GET',
      path: '/languages',
      host: '127.0.0.1:43210',
      query: {},
      headers: {},
      auth: false,
      body_text: '',
    })
    const googleLine: string = JSON.stringify({
      t: 'http',
      id: 2,
      method: 'POST',
      path: '/token',
      host: 'oauth2.googleapis.com',
      query: {},
      headers: {},
      auth: false,
      body_text: '',
      sig_ok: false,
    })

    const normalizedDirect: string = normalizeTranscriptLine(directLine, context)
    const normalizedGoogle: string = normalizeTranscriptLine(googleLine, context)

    expect(normalizedDirect).toContain('"host":"<fake>"')
    expect(normalizedDirect).not.toContain('127.0.0.1:43210')
    expect(normalizedGoogle).toContain('"host":"oauth2.googleapis.com"')
  })

  it('leaves sig_ok untouched while masking the assertion signature', (): void => {
    const tokenLine: string = JSON.stringify({
      t: 'http',
      id: 2,
      method: 'POST',
      path: '/token',
      host: 'oauth2.googleapis.com',
      query: {},
      headers: {},
      auth: false,
      sig_ok: false,
      body_form: [
        `assertion=${tokenHeader}.${tokenPayload}.${tokenSignature}`,
      ],
    })

    const normalized: string = normalizeTranscriptLine(tokenLine, context)

    expect(normalized).toContain('"sig_ok":false')
    expect(normalized).toContain(`assertion=${tokenHeader}.${tokenPayload}.<signature>`)
  })

  it('is a no-op for the host rule when the context carries no origin', (): void => {
    const line: string = JSON.stringify({
      t: 'http',
      id: 1,
      method: 'GET',
      path: '/languages',
      host: '127.0.0.1:43210',
      query: {},
      headers: {},
      auth: false,
      body_text: '',
    })

    expect(normalizeTranscriptLine(line, emptyContext)).toBe(line)
  })

  it('keeps other rules active when the http line also carries volatile strings', (): void => {
    const line: string = httpLineWithBodyForm([
      `assertion=${tokenHeader}.${tokenPayload}.${tokenSignature}`,
    ])
    const volatile: string = line.replace('"path":"/token"', `"path":"${dataDir}/${fakeOrigin}"`)
    const normalized: string = normalizeTranscriptLine(volatile, context)

    expect(normalized).toContain('<data>/<fake>')
    expect(normalized).toContain(`${tokenPayload}.<signature>`)
  })

  it('is a no-op for empty context needles', (): void => {
    const line: string = httpLineWithBodyForm([
      `assertion=${tokenHeader}.${tokenPayload}.${tokenSignature}`,
    ])

    expect(normalizeTranscriptLine(line, emptyContext)).not.toBe(line)
    expect(bodyFormOf(normalizeTranscriptLine(line, emptyContext))[0])
      .toBe(`assertion=${tokenHeader}.${tokenPayload}.<signature>`)
    expect(normalizeTranscriptLine('{"t":"result","id":1,"result":null}', emptyContext))
      .toBe('{"t":"result","id":1,"result":null}')
  })
})
