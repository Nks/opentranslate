import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import { field } from '@tests/parity/oracle/protocol'
import {
  booleanField,
  buildBundle, rows, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  FAKE_TOKEN,
  googleFakeRoutes,
  googleSettingsUpdate,
  HARNESS_API_KEY,
  headerOf,
  httpLines,
  lineShapes,
  normalizedLanguages,
  outputLines,
  PINNED_MS,
  queryOf,
  requestTarget,
  transcriptOf,
  tokenPath,
  v2LanguagesPath,
  v2TranslatePath,
  withForeignServiceAccountKey,
  withServiceAccountFile,
} from '@tests/unit/parity/oracle-fake-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const bundleTimeoutMs: number = 300_000
const tokenGrantField: string = 'grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer'
const bearerToken: string = `Bearer ${FAKE_TOKEN}`
const urlencodedType: string = 'application/x-www-form-urlencoded'

const translateArgs: JsonLine = {
  text: 'Hi',
  source: {
    mode: 'auto',
  },
  targetLanguage: 'es',
}

function apiKeyTranscript(): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: PINNED_MS,
    },
    {
      t: 'fake',
      routes: googleFakeRoutes,
    },
    googleSettingsUpdate('api-key', {}),
    {
      t: 'call',
      id: 2,
      channel: 'secrets:set',
      args: {
        providerId: 'google',
        secret: HARNESS_API_KEY,
      },
    },
    {
      t: 'call',
      id: 3,
      channel: 'provider:switch',
      args: {
        providerId: 'google',
      },
    },
    {
      t: 'call',
      id: 4,
      channel: 'translation:translate',
      args: translateArgs,
    },
  ])
}

function serviceAccountTranscript(
  credentialsPath: string,
  jwtPublicKey?: string,
): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: PINNED_MS,
    },
    {
      t: 'fake',
      routes: googleFakeRoutes,
      ...(jwtPublicKey === undefined
        ? {}
        : {
            jwt_public_key: jwtPublicKey,
          }),
    },
    googleSettingsUpdate('service-account', {
      credentialsJsonPath: credentialsPath,
    }),
    {
      t: 'call',
      id: 2,
      channel: 'provider:switch',
      args: {
        providerId: 'google',
      },
    },
    {
      t: 'call',
      id: 3,
      channel: 'translation:translate',
      args: translateArgs,
    },
  ])
}

describe('oracle Google Cloud Translation through the fake provider', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
  })

  it('sends the api key as a query parameter and never a bearer token', async (): Promise<void> => {
    buildBundle()

    const lines: JsonLine[] = outputLines(await runBundle(apiKeyTranscript()))

    expect(lineShapes(lines)).toEqual([
      'result:1',
      'result:2',
      'vault_read:3',
      'http:3',
      'result:3',
      'http:4',
      'result:4',
    ])
    expect(stringField(lines[2], 'provider_id')).toBe('google')
    expect(field(lines[4], 'result')).toEqual({
      languages: normalizedLanguages,
      capabilities: {
        textTranslation: true,
        languageDetection: true,
        supportedLanguagesDiscovery: true,
        documentTranslation: false,
      },
      selection: {
        source: {
          mode: 'auto',
        },
        target: null,
      },
      error: null,
    })
    expect(field(lines[6], 'result')).toEqual({
      translatedText: 'Hola',
      provider: 'google',
    })

    const logged: JsonLine[] = httpLines(lines)
    const languagesRequest: JsonLine = logged[0] ?? {}
    const translateRequest: JsonLine = logged[1] ?? {}

    expect(logged.map(requestTarget)).toEqual([`GET ${v2LanguagesPath}`, `POST ${v2TranslatePath}`])
    expect(queryOf(languagesRequest)).toEqual({
      target: 'en',
      key: HARNESS_API_KEY,
    })
    expect(field(languagesRequest, 'auth')).toBe(true)
    expect(headerOf(languagesRequest, 'authorization')).toBeNull()
    expect(rows(field(translateRequest, 'body_form'))).toEqual([
      'q=Hi',
      'target=es',
      'format=text',
    ])
    expect(queryOf(translateRequest)).toEqual({
      key: HARNESS_API_KEY,
    })
  }, bundleTimeoutMs)

  it('logs the service-account token POST before the first bearer request', async (): Promise<void> => {
    buildBundle()

    await withServiceAccountFile(async (credentialsPath: string): Promise<void> => {
      const lines: JsonLine[] = outputLines(
        await runBundle(serviceAccountTranscript(credentialsPath)),
      )

      expect(lineShapes(lines)).toEqual([
        'result:1',
        'http:2',
        'http:2',
        'result:2',
        'http:3',
        'result:3',
      ])

      const logged: JsonLine[] = httpLines(lines)
      const tokenRequest: JsonLine = logged[0] ?? {}
      const languagesRequest: JsonLine = logged[1] ?? {}
      const translateRequest: JsonLine = logged[2] ?? {}
      const tokenFields: unknown[] = rows(field(tokenRequest, 'body_form')) ?? []

      expect(requestTarget(tokenRequest)).toBe(`POST ${tokenPath}`)
      expect(tokenFields[0]).toBe(tokenGrantField)
      expect(String(tokenFields[1] ?? '').startsWith('assertion=')).toBe(true)
      expect(field(tokenRequest, 'auth')).toBe(false)
      expect(headerOf(tokenRequest, 'content-type')).toBe(urlencodedType)
      expect(queryOf(tokenRequest)).toEqual({})
      expect(field(tokenRequest, 'sig_ok')).toBeNull()
      expect(stringField(tokenRequest, 'host')).toBe('oauth2.googleapis.com')
      expect(requestTarget(languagesRequest)).toBe(`GET ${v2LanguagesPath}`)
      expect(stringField(languagesRequest, 'host')).toBe('translation.googleapis.com')
      expect(headerOf(languagesRequest, 'authorization')).toBe(bearerToken)
      expect(queryOf(languagesRequest)).toEqual({
        target: 'en',
      })
      expect(headerOf(translateRequest, 'authorization')).toBe(bearerToken)
      expect(logged.filter(
        (entry: JsonLine): boolean => stringField(entry, 'path') === tokenPath,
      ).length).toBe(1)
    })
  }, bundleTimeoutMs)

  it('verifies the service-account assertion against the key on the fake line', async (): Promise<void> => {
    buildBundle()

    await withServiceAccountFile(async (
      credentialsPath: string,
      jwtPublicKey: string,
    ): Promise<void> => {
      const lines: JsonLine[] = outputLines(
        await runBundle(serviceAccountTranscript(credentialsPath, jwtPublicKey)),
      )

      const logged: JsonLine[] = httpLines(lines)
      const tokenRequest: JsonLine = logged[0] ?? {}

      expect(requestTarget(tokenRequest)).toBe(`POST ${tokenPath}`)
      expect(booleanField(tokenRequest, 'sig_ok')).toBe(true)
      expect(field(lines[lines.length - 1] ?? {}, 'result')).toEqual({
        translatedText: 'Hola',
        provider: 'google',
      })
    })
  }, bundleTimeoutMs)

  it('logs sig_ok false when the fake holds another public key than the signer', async (): Promise<void> => {
    buildBundle()

    await withForeignServiceAccountKey(async (
      credentialsPath: string,
      foreignJwtPublicKey: string,
    ): Promise<void> => {
      const lines: JsonLine[] = outputLines(
        await runBundle(serviceAccountTranscript(credentialsPath, foreignJwtPublicKey)),
      )

      const logged: JsonLine[] = httpLines(lines)
      const tokenRequest: JsonLine = logged[0] ?? {}

      expect(requestTarget(tokenRequest)).toBe(`POST ${tokenPath}`)
      expect(booleanField(tokenRequest, 'sig_ok')).toBe(false)
      expect(field(lines[lines.length - 1] ?? {}, 'result')).toEqual({
        translatedText: 'Hola',
        provider: 'google',
      })
    })
  }, bundleTimeoutMs)
})
