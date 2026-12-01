import {
  createPublicKey, verify,
} from 'node:crypto'
import type {
  KeyObject,
} from 'node:crypto'

const jwtSegmentCount: number = 3
const signatureSegmentIndex: number = 2
const signedDataSeparator: string = '.'

function signedSegment(segments: string[], index: number): string | null {
  return segments[index] ?? null
}

export function isParseableJwtPublicKey(pem: string): boolean {
  try {
    createPublicKey(pem)

    return true
  } catch (_err: unknown) {
    return false
  }
}

export function verifyRs256Assertion(assertion: string, pem: string): boolean {
  const segments: string[] = assertion.split('.')

  if (segments.length !== jwtSegmentCount) {
    return false
  }

  const header: string | null = signedSegment(segments, 0)
  const payload: string | null = signedSegment(segments, 1)
  const signature: string | null = signedSegment(segments, signatureSegmentIndex)

  if (header === null || payload === null || signature === null) {
    return false
  }

  let key: KeyObject

  try {
    key = createPublicKey(pem)
  } catch (_err: unknown) {
    return false
  }

  try {
    return verify(
      'RSA-SHA256',
      Buffer.from(`${header}${signedDataSeparator}${payload}`, 'utf8'),
      key,
      Buffer.from(signature, 'base64url'),
    )
  } catch (_err: unknown) {
    return false
  }
}
