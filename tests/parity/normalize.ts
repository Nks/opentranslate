import {
  isRecord,
} from '@tests/parity/oracle/protocol'

export interface TranscriptContext {
  fakeOrigin: string
  dataDir: string
}

const fakeOriginPlaceholder: string = '<fake>'
const dataDirPlaceholder: string = '<data>'
const signaturePlaceholder: string = '<signature>'
const assertionPrefix: string = 'assertion='
const jwtSegmentCount: number = 3
const signatureSegmentIndex: number = 2

function replaceLiteral(text: string, needle: string, placeholder: string): string {
  if (needle === '') {
    return text
  }

  return text.split(needle).join(placeholder)
}

function signaturePairOf(pair: unknown): unknown {
  if (typeof pair !== 'string' || !pair.startsWith(assertionPrefix)) {
    return pair
  }

  const segments: string[] = pair.slice(assertionPrefix.length).split('.')

  if (segments.length !== jwtSegmentCount) {
    return pair
  }

  segments[signatureSegmentIndex] = signaturePlaceholder

  return `${assertionPrefix}${segments.join('.')}`
}

function signatureNormalized(text: string): string {
  let parsed: unknown

  try {
    parsed = JSON.parse(text)
  } catch (_err: unknown) {
    return text
  }

  if (!isRecord(parsed) || parsed['t'] !== 'http') {
    return text
  }

  const bodyForm: unknown = parsed['body_form']

  if (!Array.isArray(bodyForm)) {
    return text
  }

  parsed['body_form'] = bodyForm.map(signaturePairOf)

  return JSON.stringify(parsed)
}

export function normalizeTranscriptLine(
  line: string,
  context: TranscriptContext,
): string {
  const originNormalized: string = replaceLiteral(line, context.fakeOrigin, fakeOriginPlaceholder)
  const fakeHost: string = URL.canParse(context.fakeOrigin) ? new URL(context.fakeOrigin).host : ''
  const hostNormalized: string = replaceLiteral(originNormalized, fakeHost, fakeOriginPlaceholder)
  const dataNormalized: string = replaceLiteral(
    hostNormalized,
    context.dataDir,
    dataDirPlaceholder,
  )

  return signatureNormalized(dataNormalized)
}
