import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import { field } from '@tests/parity/oracle/protocol'
import {
  buildBundle, numberField, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  googleFakeRoutes,
  lineShapes,
  outputLines,
  PINNED_MS,
  tokenPath,
  transcriptOf,
} from '@tests/unit/parity/oracle-fake-lines'
import {
  bundleTimeoutMs,
  clientEmail,
  credentialsName,
  INVALID_SA_LINE,
  saTranscriptOf,
  switchGoogle,
  translateCall,
} from '@tests/unit/parity/oracle-sa-support'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const tokenRoutesExcluded: JsonLine[] = googleFakeRoutes.filter(
  (entry: JsonLine): boolean => stringField(entry, 'match') !== `POST ${tokenPath}`,
)

function tokenEntriesOf(lines: JsonLine[]): JsonLine[] {
  return lines.filter(
    (entry: JsonLine): boolean =>
      stringField(entry, 't') === 'http' && stringField(entry, 'path') === tokenPath,
  )
}

describe('oracle service_account token endpoint failures', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('answers an authentication error when the token endpoint returns 400', async (): Promise<void> => {
    buildBundle()

    const transcript: string = saTranscriptOf(
      [
        {
          match: `POST ${tokenPath}`,
          status: 400,
          headers: {},
          body: {
            error: 'invalid_grant',
          },
        },
        ...tokenRoutesExcluded,
      ],
      credentialsName,
      clientEmail,
      [
        switchGoogle(2),
        translateCall(3),
      ],
    )
    const lines: JsonLine[] = outputLines(await runBundle(transcript))

    expect(lineShapes(lines)).toEqual([
      'result:1',
      'http:2',
      'result:2',
      'http:3',
      'error:3',
    ])

    for (const entry of tokenEntriesOf(lines)) {
      expect(entry['sig_ok']).toBe(true)
    }

    expect(String(field(field(lines[2] ?? {}, 'result'), 'error')))
      .toContain('google: failed to obtain access token')

    const failure: JsonLine = lines[4] ?? {}

    expect(stringField(failure, 'category')).toBe('authentication_failure')
    expect(String(field(failure, 'message'))).toContain(
      'google: failed to obtain access token',
    )
  }, bundleTimeoutMs)

  it(
    'answers an authentication error when the token endpoint resets the connection',
    async (): Promise<void> => {
      buildBundle()

      const transcript: string = saTranscriptOf(
        [
          {
            match: `POST ${tokenPath}`,
            reset: true,
          },
          ...tokenRoutesExcluded,
        ],
        credentialsName,
        clientEmail,
        [
          switchGoogle(2),
        ],
      )
      const lines: JsonLine[] = outputLines(await runBundle(transcript))

      expect(lineShapes(lines)).toEqual([
        'result:1',
        'http:2',
        'http:2',
        'http:2',
        'result:2',
      ])

      for (const entry of tokenEntriesOf(lines)) {
        expect(entry['sig_ok']).toBe(true)
      }

      expect(String(field(field(lines[4] ?? {}, 'result'), 'error')))
        .toContain('socket hang up')
    },
    bundleTimeoutMs,
  )

  it('answers invalid request lines for unusable names and missing fields', async (): Promise<void> => {
    buildBundle()

    const transcript: string = transcriptOf([
      {
        t: 'clock',
        ms: PINNED_MS,
      },
      {
        t: 'service_account',
        id: 5,
        name: 'sub/dir-sa.json',
        client_email: clientEmail,
      },
      {
        t: 'service_account',
        id: 6,
        name: credentialsName,
      },
      {
        t: 'service_account',
        id: 7,
        name: 'sa-file.txt',
        client_email: clientEmail,
      },
    ])
    const lines: JsonLine[] = outputLines(await runBundle(transcript))

    expect(lineShapes(lines)).toEqual(['error:5', 'error:6', 'error:7'])

    for (const entry of lines) {
      expect(stringField(entry, 'message')).toBe(INVALID_SA_LINE)
      expect(numberField(entry, 'id')).toBeGreaterThanOrEqual(5)
    }
  }, bundleTimeoutMs)
})
