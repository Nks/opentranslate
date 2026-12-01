import {
  field,
  INVALID_REQUEST_LINE_MESSAGE,
  plainError,
  readString,
} from './protocol'

const CASE_PLATFORMS: string[] = ['darwin', 'linux']

const DEFAULT_CASE_PLATFORM: string = 'linux'

let caseLineCount: number = 0

export function pinPlatform(platform: string): void {
  Object.defineProperty(process, 'platform', {
    value: platform,
    configurable: true,
    writable: true,
  })
}

export function resetCasePlatform(): void {
  caseLineCount = 0

  pinPlatform(DEFAULT_CASE_PLATFORM)
}

export function noteCaseLine(): boolean {
  const isFirst: boolean = caseLineCount === 0

  caseLineCount += 1

  return isFirst
}

export function handlePlatformLine(
  request: unknown,
  id: number | null,
  isFirstCaseLine: boolean,
): string | null {
  const platform: string | null = readString(field(request, 'platform'))

  if (
    !isFirstCaseLine ||
    platform === null ||
    !CASE_PLATFORMS.includes(platform)
  ) {
    return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
  }

  pinPlatform(platform)

  return null
}
