export interface MessageParts {
  appText: string
  detail: string | null
}

const APP_ERROR_NAME: string = 'AppError'
const PLAIN_ERROR_NAME: string = 'Error'
const APP_TEXT_TEMPLATES: readonly string[] = [
  'Invalid settings update at ',
  'Invalid settings patch for provider ',
]
const HISTORY_INIT_PREFIX: string =
  'History store is unavailable. better-sqlite3 failed to initialise: '
const HISTORY_INIT_TAIL: string = '. Reinstall (pnpm install)'
const EM_DASH_SEPARATOR: string = ' \u2014 '
const APP_ERROR_DETAIL_MARKERS: readonly string[] = [
  `: network error${EM_DASH_SEPARATOR}`,
  `: response interrupted${EM_DASH_SEPARATOR}`,
  `: download interrupted${EM_DASH_SEPARATOR}`,
  `: failed to obtain access token${EM_DASH_SEPARATOR}`,
  `: failed to read project id${EM_DASH_SEPARATOR}`,
]
const DETAIL_MARKER_ANCHOR: string = ': '
const DOCUMENT_OUTPUT_WRITE_PREFIX: string =
  'document: could not save the translated file ('
const DOCUMENT_OUTPUT_WRITE_SUFFIX: string =
  `)${EM_DASH_SEPARATOR}Check that the folder is writable and has free space.`
const APP_AUTHORED_PLAIN_MESSAGES: readonly string[] = [
  'normalizeLanguage: providerCode must be non-empty',
  'normalizeLanguage: name must be non-empty',
]
const APP_AUTHORED_PLAIN_MESSAGE_PREFIXES: readonly string[] = [
  'Unknown provider: ',
]

export function isAppAuthoredPlainErrorMessage(message: string): boolean {
  if (APP_AUTHORED_PLAIN_MESSAGES.includes(message)) {
    return true
  }

  for (const prefix of APP_AUTHORED_PLAIN_MESSAGE_PREFIXES) {
    if (message.startsWith(prefix)) {
      return true
    }
  }

  return false
}

function firstDetailMarkerSplit(message: string): MessageParts | null {
  const anchorIndex: number = message.indexOf(DETAIL_MARKER_ANCHOR)
  let markerIndex: number = -1
  let splitPoint: number = 0

  for (const marker of APP_ERROR_DETAIL_MARKERS) {
    const candidate: number = message.indexOf(marker)

    if (candidate === -1 || candidate !== anchorIndex) {
      continue
    }

    if (markerIndex === -1 || candidate < markerIndex) {
      markerIndex = candidate
      splitPoint = candidate + marker.length
    }
  }

  if (markerIndex === -1) {
    return null
  }

  return {
    appText: message.slice(0, splitPoint),
    detail: message.slice(splitPoint),
  }
}

function splitAppErrorDetail(message: string): MessageParts | null {
  const markerSplit: MessageParts | null = firstDetailMarkerSplit(message)

  if (markerSplit !== null) {
    return markerSplit
  }

  const suffixStart: number = message.length - DOCUMENT_OUTPUT_WRITE_SUFFIX.length

  if (message.startsWith(DOCUMENT_OUTPUT_WRITE_PREFIX) &&
    message.endsWith(DOCUMENT_OUTPUT_WRITE_SUFFIX) &&
    suffixStart >= DOCUMENT_OUTPUT_WRITE_PREFIX.length) {
    return {
      appText: `${DOCUMENT_OUTPUT_WRITE_PREFIX}${DOCUMENT_OUTPUT_WRITE_SUFFIX}`,
      detail: message.slice(DOCUMENT_OUTPUT_WRITE_PREFIX.length, suffixStart),
    }
  }

  return null
}

function splitsLikeAppError(name: string, message: string): boolean {
  return name === APP_ERROR_NAME ||
    (name === PLAIN_ERROR_NAME && isAppAuthoredPlainErrorMessage(message))
}

export function splitMessageParts(name: string, message: string): MessageParts {
  for (const template of APP_TEXT_TEMPLATES) {
    if (message.startsWith(template)) {
      const separatorIndex = message.indexOf(': ')

      return {
        appText: message.slice(0, separatorIndex + 2),
        detail: message.slice(separatorIndex + 2),
      }
    }
  }

  if (message.startsWith(HISTORY_INIT_PREFIX)) {
    const tailStart = message.indexOf(HISTORY_INIT_TAIL, HISTORY_INIT_PREFIX.length)

    if (tailStart === -1) {
      return {
        appText: HISTORY_INIT_PREFIX,
        detail: message.slice(HISTORY_INIT_PREFIX.length),
      }
    }

    return {
      appText: `${HISTORY_INIT_PREFIX}${message.slice(tailStart)}`,
      detail: message.slice(HISTORY_INIT_PREFIX.length, tailStart),
    }
  }

  if (splitsLikeAppError(name, message)) {
    const detailSplit: MessageParts | null = splitAppErrorDetail(message)

    if (detailSplit !== null) {
      return detailSplit
    }

    return {
      appText: message,
      detail: null,
    }
  }

  return {
    appText: '',
    detail: message,
  }
}

export function splitAdapterErrorText(text: string): MessageParts {
  return splitMessageParts(APP_ERROR_NAME, text)
}
