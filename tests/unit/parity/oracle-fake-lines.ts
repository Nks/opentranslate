import {
  field,
  isRecord,
  readString,
} from '@tests/parity/oracle/protocol'
import { generateKeyPairSync } from 'node:crypto'
import {
  mkdtemp, rm, writeFile,
} from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'

export const saScratchPrefix: string = 'translator-rn-oracle3b-google-sa-'

export const PINNED_MS: number = 1700000000000
export const HARNESS_API_KEY: string = 'AIzaHarnessKeyNotASecret'
export const FAKE_TOKEN: string = 'fake-access-token'

export const v2LanguagesPath: string = '/language/translate/v2/languages'
export const v2TranslatePath: string = '/language/translate/v2'
export const v2DetectPath: string = '/language/translate/v2/detect'
export const tokenPath: string = '/token'

export const englishLanguage: JsonLine = {
  code: 'en',
  name: 'English',
  providerCode: 'en',
  supportsSource: true,
  supportsTarget: true,
}
export const spanishLanguage: JsonLine = {
  code: 'es',
  name: 'Spanish',
  providerCode: 'es',
  supportsSource: true,
  supportsTarget: true,
}
export const normalizedLanguages: JsonLine[] = [englishLanguage, spanishLanguage]

const v2LanguageBodies: JsonLine[] = [
  {
    language: 'en',
    name: 'English',
  },
  {
    language: 'es',
    name: 'Spanish',
  },
]

export const googleFakeRoutes: JsonLine[] = [
  fakeRoute('POST /token', {
    access_token: FAKE_TOKEN,
    expires_in: 3600,
    token_type: 'Bearer',
  }),
  fakeRoute(`GET ${v2LanguagesPath}`, {
    data: {
      languages: v2LanguageBodies,
    },
  }),
  fakeRoute(`POST ${v2TranslatePath}`, {
    data: {
      translations: [
        {
          translatedText: 'Hola',
        },
      ],
    },
  }),
  fakeRoute(`POST ${v2DetectPath}`, {
    data: {
      detections: [
        [
          {
            language: 'fr',
            confidence: 0.95,
          },
        ],
      ],
    },
  }),
]

export function transcriptOf(requests: JsonLine[]): string {
  return `${requests.map((entry: JsonLine): string => JSON.stringify(entry)).join('\n')}\n`
}

export function outputLines(stdout: string): JsonLine[] {
  const text: string = stdout.trim()

  return text === ''
    ? []
    : text.split('\n').map((line: string): JsonLine => JSON.parse(line))
}

export function lineShapes(lines: JsonLine[]): string[] {
  return lines.map(
    (entry: JsonLine): string => `${String(field(entry, 't'))}:${String(field(entry, 'id'))}`,
  )
}

export function fakeRoute(match: string, body: unknown): JsonLine {
  return {
    match,
    status: 200,
    headers: {},
    body,
  }
}

export function delayedRoute(match: string, body: unknown, delayMs: number): JsonLine {
  return {
    ...fakeRoute(match, body),
    delay_ms: delayMs,
  }
}

export function linesOfType(lines: JsonLine[], type: string): JsonLine[] {
  return lines.filter((entry: JsonLine): boolean => readString(field(entry, 't')) === type)
}

export function httpLines(lines: JsonLine[]): JsonLine[] {
  return linesOfType(lines, 'http')
}

export function requestTarget(line: JsonLine): string {
  return `${String(field(line, 'method'))} ${String(field(line, 'path'))}`
}

export function queryOf(httpLine: JsonLine): JsonLine {
  const query: unknown = field(httpLine, 'query')

  return isRecord(query) ? query : {}
}

export function headerOf(httpLine: JsonLine, name: string): string | null {
  return readString(field(field(httpLine, 'headers'), name))
}

export interface ServiceAccountMaterial {
  credentialsJson: string
  jwtPublicKey: string
}

export function serviceAccountMaterial(): ServiceAccountMaterial {
  const generated = generateKeyPairSync('rsa', {
    modulusLength: 2048,
  })
  const privateKey: string = generated.privateKey.export({
    type: 'pkcs8',
    format: 'pem',
  }).toString()
  const publicKey: string = generated.publicKey.export({
    type: 'spki',
    format: 'pem',
  }).toString()

  return {
    credentialsJson: JSON.stringify({
      type: 'service_account',
      project_id: 'fake-project',
      private_key: privateKey,
      client_email: 'fake-service-account@fake-project.iam.googleapis.com',
    }),
    jwtPublicKey: publicKey,
  }
}

export function serviceAccountJson(): string {
  return serviceAccountMaterial().credentialsJson
}

export async function withServiceAccountFile<T>(
  run: (path: string, jwtPublicKey: string) => Promise<T>,
): Promise<T> {
  const dir: string = await mkdtemp(join(tmpdir(), saScratchPrefix))

  try {
    const credentialsPath: string = join(dir, 'credentials.json')
    const material: ServiceAccountMaterial = serviceAccountMaterial()

    await writeFile(credentialsPath, material.credentialsJson, 'utf8')

    return await run(credentialsPath, material.jwtPublicKey)
  } finally {
    await rm(dir, {
      force: true,
      recursive: true,
    })
  }
}

export async function withForeignServiceAccountKey<T>(
  run: (path: string, foreignJwtPublicKey: string) => Promise<T>,
): Promise<T> {
  const dir: string = await mkdtemp(join(tmpdir(), saScratchPrefix))

  try {
    const credentialsPath: string = join(dir, 'credentials.json')
    const signer: ServiceAccountMaterial = serviceAccountMaterial()
    const foreign: ServiceAccountMaterial = serviceAccountMaterial()

    await writeFile(credentialsPath, signer.credentialsJson, 'utf8')

    return await run(credentialsPath, foreign.jwtPublicKey)
  } finally {
    await rm(dir, {
      force: true,
      recursive: true,
    })
  }
}

export function googleSettingsUpdate(authMode: string, extra: JsonLine): JsonLine {
  return {
    t: 'call',
    id: 1,
    channel: 'settings:update',
    args: {
      providers: {
        google: {
          authMode,
          projectId: 'fake-project',
          ...extra,
        },
      },
    },
  }
}
