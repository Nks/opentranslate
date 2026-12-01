import { field } from '@tests/parity/oracle/protocol'
import {
  rows, startBundleRun, stringField,
} from '@tests/unit/parity/oracle-lines'
import type {
  BundleRun, JsonLine,
} from '@tests/unit/parity/oracle-lines'
import {
  googleSettingsUpdate,
  transcriptOf,
  tokenPath,
} from '@tests/unit/parity/oracle-fake-lines'

export const credentialsName: string = 'parity-sa.json'
export const clientEmail: string = 'parity-service@translator-parity.test'
export const bearerToken: string = 'Bearer fake-access-token'
export const refreshMs: number = 3_400_000
export const bundleTimeoutMs: number = 300_000
export const INVALID_SA_LINE: string = 'oracle: invalid request line'

const assertionPrefix: string = 'assertion='

export const translateArgs: JsonLine = {
  text: 'Hi',
  source: {
    mode: 'auto',
  },
  targetLanguage: 'es',
}

export function serviceAccountLine(name: string, email: string): JsonLine {
  return {
    t: 'service_account',
    name,
    client_email: email,
  }
}

export function saSettingsUpdate(credentialsPath: string): JsonLine {
  return googleSettingsUpdate('service-account', {
    credentialsJsonPath: credentialsPath,
  })
}

export function switchGoogle(id: number): JsonLine {
  return {
    t: 'call',
    id,
    channel: 'provider:switch',
    args: {
      providerId: 'google',
    },
  }
}

export function translateCall(id: number): JsonLine {
  return {
    t: 'call',
    id,
    channel: 'translation:translate',
    args: translateArgs,
  }
}

function dataDirFromStderr(stderr: string): string {
  const marker: string = '{"t":"data_dir"'
  const announced: string | undefined = stderr.split('\n').find(
    (text: string): boolean => text.startsWith(marker),
  )

  if (announced === undefined) {
    throw new Error(`oracle printed no data_dir line on stderr: ${stderr}`)
  }

  const path: string | null = stringField(JSON.parse(announced), 'path')

  if (path === null) {
    throw new Error(`oracle data_dir line has no path: ${announced}`)
  }

  return path
}

export interface BundleOutcome {
  lines: JsonLine[]
  dataDir: string
}

export async function runBundleWithStderr(
  transcript: string,
  outputLines: (stdout: string) => JsonLine[],
): Promise<BundleOutcome> {
  const run: BundleRun = startBundleRun(transcript)

  run.endInput()

  const stdout: string = await run.output

  return {
    lines: outputLines(stdout),
    dataDir: dataDirFromStderr(run.stderrText()),
  }
}

export function tokenPathOf(): string {
  return tokenPath
}

export function tokenEntries(lines: JsonLine[]): JsonLine[] {
  return lines.filter(
    (entry: JsonLine): boolean =>
      stringField(entry, 't') === 'http' && stringField(entry, 'path') === tokenPath,
  )
}

export function assertionOf(entry: JsonLine): string {
  const form: unknown[] | null = rows(field(entry, 'body_form'))
  const pair: string | undefined = form?.find(
    (text: unknown): text is string =>
      typeof text === 'string' && text.startsWith(assertionPrefix),
  )

  if (pair === undefined) {
    throw new Error(`token entry carries no assertion: ${JSON.stringify(entry)}`)
  }

  return pair.slice(assertionPrefix.length)
}

export function jwtPayload(assertion: string): JsonLine {
  const payloadSegment: string | undefined = assertion.split('.')[1]

  return JSON.parse(Buffer.from(payloadSegment ?? '', 'base64url').toString('utf8'))
}

export function saTranscriptOf(
  routes: JsonLine[],
  name: string,
  email: string,
  requests: JsonLine[],
): string {
  return transcriptOf([
    {
      t: 'clock',
      ms: 1700000000000,
    },
    {
      t: 'fake',
      routes,
    },
    serviceAccountLine(name, email),
    saSettingsUpdate(`<data>/${name}`),
    ...requests,
  ])
}
