import {
  afterAll, describe, expect, it, vi,
} from 'vitest'
import http from 'node:http'
import https from 'node:https'
import {
  OUTBOUND_BLOCKED_MESSAGE_PREFIX,
} from '@tests/parity/oracle/protocol'
import {
  clearFakeOrigin, setFakeOrigin,
} from '@tests/parity/oracle/network-gate'
import { installNetworkRewrite } from '@tests/parity/oracle/network-rewrite'
import {
  buildBundle, numberField, runBundle, stringField, terminateOracleChildren,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  googleFakeRoutes,
  googleSettingsUpdate,
  HARNESS_API_KEY,
  httpLines,
  outputLines,
  PINNED_MS,
  transcriptOf,
} from '@tests/unit/parity/oracle-fake-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const bundleTimeoutMs: number = 300_000
const proxyEnvNames: readonly string[] = [
  'HTTP_PROXY',
  'HTTPS_PROXY',
  'ALL_PROXY',
  'NO_PROXY',
  'http_proxy',
  'https_proxy',
  'all_proxy',
  'no_proxy',
]
const blockedProxyUrl: string = 'http://127.0.0.1:9'
const fakeRefusedOrigin: string = 'http://127.0.0.1:1'

const translateArgs: JsonLine = {
  text: 'Hi',
  source: {
    mode: 'auto',
  },
  targetLanguage: 'es',
}

function blockedMessage(host: string): string {
  return `${OUTBOUND_BLOCKED_MESSAGE_PREFIX}: ${host}`
}

function connectError(makeRequest: () => http.ClientRequest): Promise<Error> {
  return new Promise<Error>((resolveError: (err: Error) => void): void => {
    const request: http.ClientRequest = makeRequest()

    request.on('error', (err: Error): void => {
      resolveError(err)
    })
    request.end()
  })
}

function errorLineWithId(lines: JsonLine[], id: number): JsonLine {
  const found: JsonLine | undefined = lines.find(
    (entry: JsonLine): boolean =>
      stringField(entry, 't') === 'error' && numberField(entry, 'id') === id,
  )

  return found ?? {}
}

describe('oracle outbound network gate', (): void => {
  afterAll((): void => {
    terminateOracleChildren()
    clearFakeOrigin()
  })

  it('removes every proxy variable from the environment when the gate installs', (): void => {
    for (const name of proxyEnvNames) {
      process.env[name] = blockedProxyUrl
    }

    installNetworkRewrite()

    for (const name of proxyEnvNames) {
      expect(process.env[name]).toBeUndefined()
    }
  })

  it('fails every outbound target with the blocked error while no fake is running', async (): Promise<void> => {
    await expect(
      globalThis.fetch('https://translation.googleapis.com/language/translate/v2'),
    ).rejects.toThrow(blockedMessage('translation.googleapis.com'))
    await expect(
      globalThis.fetch('https://oauth2.googleapis.com/token'),
    ).rejects.toThrow(blockedMessage('oauth2.googleapis.com'))
    await expect(
      globalThis.fetch('http://example.invalid/x'),
    ).rejects.toThrow(blockedMessage('example.invalid'))

    expect((): unknown => https.request({
      hostname: 'example.invalid',
      path: '/',
    })).toThrow(blockedMessage('example.invalid'))
    expect((): unknown => http.request('http://example.invalid/x'))
      .toThrow(blockedMessage('example.invalid'))
  })

  it('rewrites Google hosts to the fake origin once a fake is set', async (): Promise<void> => {
    setFakeOrigin(fakeRefusedOrigin)

    const refused: Error = await connectError(
      (): http.ClientRequest => https.request('https://oauth2.googleapis.com/token'),
    )

    expect(refused.message).toContain('127.0.0.1')
    expect(refused.message).not.toContain(OUTBOUND_BLOCKED_MESSAGE_PREFIX)
    expect((): void => {
      const direct: http.ClientRequest = http.request({
        hostname: '127.0.0.1',
        port: '1',
        path: '/',
      })

      direct.on('error', (): void => undefined)
      direct.destroy()
    }).not.toThrow()

    clearFakeOrigin()

    await expect(
      globalThis.fetch('https://translation.googleapis.com/language/translate/v2'),
    ).rejects.toThrow(blockedMessage('translation.googleapis.com'))
  })

  it('answers a Google translate before any fake line with the blocked error', async (): Promise<void> => {
    buildBundle()

    const transcript: string = transcriptOf([
      {
        t: 'clock',
        ms: PINNED_MS,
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

    const lines: JsonLine[] = outputLines(await runBundle(transcript))

    expect(httpLines(lines)).toEqual([])
    expect(stringField(errorLineWithId(lines, 4), 'message'))
      .toContain(blockedMessage('translation.googleapis.com'))
  }, bundleTimeoutMs)

  it('answers a LibreTranslate endpoint on another host with the blocked error', async (): Promise<void> => {
    buildBundle()

    const transcript: string = transcriptOf([
      {
        t: 'clock',
        ms: PINNED_MS,
      },
      {
        t: 'fake',
        routes: googleFakeRoutes,
      },
      {
        t: 'call',
        id: 1,
        channel: 'settings:update',
        args: {
          providers: {
            libretranslate: {
              endpoint: 'http://libre.example.invalid/',
            },
          },
        },
      },
      {
        t: 'call',
        id: 2,
        channel: 'provider:switch',
        args: {
          providerId: 'libretranslate',
        },
      },
      {
        t: 'call',
        id: 3,
        channel: 'translation:translate',
        args: translateArgs,
      },
    ])

    const lines: JsonLine[] = outputLines(await runBundle(transcript))

    expect(httpLines(lines)).toEqual([])
    expect(stringField(errorLineWithId(lines, 3), 'message'))
      .toContain(blockedMessage('libre.example.invalid'))
  }, bundleTimeoutMs)
})
