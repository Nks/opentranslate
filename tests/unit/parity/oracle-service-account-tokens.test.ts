import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import { field } from '@tests/parity/oracle/protocol'
import {
  buildBundle, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  googleFakeRoutes,
  headerOf,
  httpLines,
  lineShapes,
  outputLines,
  PINNED_MS,
  requestTarget,
  tokenPath,
  transcriptOf,
} from '@tests/unit/parity/oracle-fake-lines'
import {
  assertionOf,
  bearerToken,
  bundleTimeoutMs,
  clientEmail,
  credentialsName,
  jwtPayload,
  refreshMs,
  saSettingsUpdate,
  saTranscriptOf,
  serviceAccountLine,
  switchGoogle,
  translateCall,
} from '@tests/unit/parity/oracle-sa-support'
import type { BundleOutcome } from '@tests/unit/parity/oracle-sa-support'
import { runBundleWithStderr } from '@tests/unit/parity/oracle-sa-support'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

function tokenEntriesOf(lines: JsonLine[]): JsonLine[] {
  return httpLines(lines).filter(
    (entry: JsonLine): boolean => stringField(entry, 'path') === tokenPath,
  )
}

describe('oracle service_account token flow', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it(
    'writes credentials into the data directory, signs tokens the fake verifies, and uses bearer',
    async (): Promise<void> => {
      buildBundle()

      const transcript: string = saTranscriptOf(
        googleFakeRoutes,
        credentialsName,
        clientEmail,
        [
          switchGoogle(2),
          translateCall(3),
          {
            t: 'dump',
            id: 4,
            what: 'settings',
          },
        ],
      )
      const outcome: BundleOutcome = await runBundleWithStderr(transcript, outputLines)
      const lines: JsonLine[] = outcome.lines

      expect(lineShapes(lines)).toEqual([
        'result:1',
        'http:2',
        'http:2',
        'result:2',
        'http:3',
        'result:3',
        'dump:4',
      ])

      const tokens: JsonLine[] = tokenEntriesOf(lines)

      expect(tokens.length).toBe(1)
      expect(requestTarget(tokens[0] ?? {})).toBe(`POST ${tokenPath}`)
      expect(stringField(tokens[0], 'host')).toBe('oauth2.googleapis.com')
      expect(field(tokens[0], 'sig_ok')).toBe(true)

      const payload: JsonLine = jwtPayload(assertionOf(tokens[0] ?? {}))

      expect(payload['iss']).toBe(clientEmail)
      expect(payload['scope']).toBe('https://www.googleapis.com/auth/cloud-translation')
      expect(payload['iat']).toBe(Math.floor(PINNED_MS / 1000))
      expect(payload['exp']).toBe(Math.floor(PINNED_MS / 1000) + 3600)

      const logged: JsonLine[] = httpLines(lines)

      expect(headerOf(logged[1] ?? {}, 'authorization')).toBe(bearerToken)
      expect(headerOf(logged[2] ?? {}, 'authorization')).toBe(bearerToken)

      const providers: unknown = field(field(lines[6], 'data'), 'providers')

      expect(stringField(field(providers, 'google'), 'credentialsJsonPath'))
        .toBe(`${outcome.dataDir}/${credentialsName}`)
    },
    bundleTimeoutMs,
  )

  it(
    'registers the key with the fake even when service_account precedes the fake line',
    async (): Promise<void> => {
      buildBundle()

      const transcript: string = transcriptOf([
        {
          t: 'clock',
          ms: PINNED_MS,
        },
        serviceAccountLine('early-sa.json', clientEmail),
        {
          t: 'fake',
          routes: googleFakeRoutes,
        },
        saSettingsUpdate('<data>/early-sa.json'),
        switchGoogle(2),
      ])
      const lines: JsonLine[] = outputLines(await runBundle(transcript))
      const tokens: JsonLine[] = tokenEntriesOf(lines)

      expect(tokens.length).toBe(1)
      expect(field(tokens[0], 'sig_ok')).toBe(true)
      expect(stringField(lines[lines.length - 1], 't')).toBe('result')
    },
    bundleTimeoutMs,
  )

  it('refreshes the token once the pinned clock passes the expiry margin', async (): Promise<void> => {
    buildBundle()

    const transcript: string = saTranscriptOf(
      googleFakeRoutes,
      credentialsName,
      clientEmail,
      [
        switchGoogle(2),
        translateCall(3),
        {
          t: 'clock',
          ms: PINNED_MS + refreshMs,
        },
        translateCall(4),
      ],
    )
    const lines: JsonLine[] = outputLines(await runBundle(transcript))

    expect(lineShapes(lines)).toEqual([
      'result:1',
      'http:2',
      'http:2',
      'result:2',
      'http:3',
      'result:3',
      'http:4',
      'http:4',
      'result:4',
    ])
    expect(tokenEntriesOf(lines).map(
      (entry: JsonLine): unknown => entry['sig_ok'],
    )).toEqual([true, true])
  }, bundleTimeoutMs)
})
