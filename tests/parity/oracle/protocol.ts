export interface MessageParts {
  appText: string
  detail: string | null
}

export interface RenderedError {
  category: string
  name: string
  message: string
  appText: string
  detail: string | null
}

export interface ResultLine {
  t: 'result'
  id: number | null
  result: unknown
}

export interface ErrorLine {
  t: 'error'
  id: number | null
  category: string
  name: string
  message: string
  app_text: string
  detail: string | null
  rendered: string
}

export interface DumpLine {
  t: 'dump'
  id: number | null
  what: string
  data: unknown
}

export const NOT_WIRED_MESSAGE: string = 'oracle: not wired yet'
export const NO_PINNED_CLOCK_MESSAGE: string = 'oracle: no pinned clock'
export const NO_PINNED_UUID_MESSAGE: string = 'oracle: no pinned uuid'
export const VAULT_AFTER_BOOT_MESSAGE: string = 'oracle: vault_encrypt_available after boot'
export const SEED_AFTER_BOOT_MESSAGE: string = 'oracle: seed after boot'
export const FAKE_SERVER_MISSING_MESSAGE: string = 'oracle: fake provider script not found'
export const FAKE_PORT_MESSAGE: string = 'oracle: fake provider did not report a port'
export const FAKE_ROUTES_MESSAGE: string = 'oracle: fake routes rejected'
export const FAKE_LOG_MESSAGE: string = 'oracle: fake provider log is unreadable'
export const OUTBOUND_BLOCKED_MESSAGE_PREFIX: string = 'oracle: outbound request blocked'
export const UNATTRIBUTED_HTTP_MESSAGE: string = 'oracle: unattributed http entry'
export const PARITY_CALL_HEADER: string = 'x-parity-call'
export const PARITY_CALL_FIELD: string = 'call'
export const PARITY_HOST_HEADER: string = 'x-parity-host'
export const PARITY_HOST_FIELD: string = 'host'

const APP_ERROR_NAME: string = 'AppError'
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
const DOCUMENT_OUTPUT_WRITE_PREFIX: string =
  'document: could not save the translated file ('
const DOCUMENT_OUTPUT_WRITE_SUFFIX: string =
  `)${EM_DASH_SEPARATOR}Check that the folder is writable and has free space.`

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

export function field(source: unknown, key: string): unknown {
  if (isRecord(source)) {
    return source[key]
  }

  return undefined
}

export function readString(value: unknown): string | null {
  return typeof value === 'string' ? value : null
}

export function readNumber(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null
}

export function readBoolean(value: unknown): boolean | null {
  return typeof value === 'boolean' ? value : null
}

export function thrownText(err: unknown): string {
  return err instanceof Error ? err.message : String(err)
}

export function renderError(category: string, name: string, message: string): string {
  return `[${category}] ${name}: ${message}`
}

function splitAppErrorDetail(message: string): MessageParts | null {
  for (const marker of APP_ERROR_DETAIL_MARKERS) {
    const markerIndex: number = message.indexOf(marker)

    if (markerIndex !== -1) {
      const splitPoint: number = markerIndex + marker.length

      return {
        appText: message.slice(0, splitPoint),
        detail: message.slice(splitPoint),
      }
    }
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

function splitMessageParts(name: string, message: string): MessageParts {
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

  if (name === APP_ERROR_NAME) {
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

export function parseRendered(rendered: string): RenderedError {
  const bracket = /^\[([a-z_]+)\]\s*/.exec(rendered)

  if (bracket === null) {
    return {
      category: 'unknown',
      name: 'Error',
      message: rendered,
      ...splitMessageParts('Error', rendered),
    }
  }

  const body = rendered.slice(bracket[0].length)
  const separatorIndex = body.indexOf(': ')
  const name = separatorIndex === -1 ? 'Error' : body.slice(0, separatorIndex)
  const message = separatorIndex === -1 ? body : body.slice(separatorIndex + 2)

  return {
    category: bracket[1] ?? 'unknown',
    name,
    message,
    ...splitMessageParts(name, message),
  }
}

export function errorName(err: unknown): string {
  return err instanceof Error && err.name !== '' ? err.name : 'Error'
}

export function oracleErrorLine(id: number | null, err: unknown): string {
  const name = errorName(err)
  const message = thrownText(err)
  const rendered = renderError('unknown', name, message)

  return errorLine(id, parseRendered(rendered), rendered)
}

export function errorLine(id: number | null, parts: RenderedError, rendered: string): string {
  const line: ErrorLine = {
    t: 'error',
    id,
    category: parts.category,
    name: parts.name,
    message: parts.message,
    app_text: parts.appText,
    detail: parts.detail,
    rendered,
  }

  return JSON.stringify(line)
}

export function plainError(id: number | null, message: string): string {
  const parts: RenderedError = {
    category: 'unknown',
    name: 'Error',
    message,
    appText: message,
    detail: null,
  }

  return errorLine(id, parts, renderError('unknown', 'Error', message))
}

export function resultLine(id: number | null, result: unknown): string {
  const line: ResultLine = {
    t: 'result',
    id,
    result: result === undefined ? null : result,
  }

  return JSON.stringify(line)
}

export function dumpLine(id: number | null, what: string, data: unknown): string {
  const line: DumpLine = {
    t: 'dump',
    id,
    what,
    data,
  }

  return JSON.stringify(line)
}

export function blockedOutboundError(host: string): Error {
  return new Error(`${OUTBOUND_BLOCKED_MESSAGE_PREFIX}: ${host}`)
}

export function httpEffectLine(fallbackId: number | null, entry: unknown): string | null {
  if (!isRecord(entry)) {
    return null
  }

  const rest: Record<string, unknown> = {}

  for (const name of Object.keys(entry)) {
    if (name !== PARITY_CALL_FIELD) {
      rest[name] = entry[name]
    }
  }

  const call: number | null = readNumber(entry[PARITY_CALL_FIELD])

  return JSON.stringify({
    t: 'http',
    id: call ?? fallbackId,
    ...rest,
  })
}

export function joinLines(lines: string[]): string {
  return lines.join('\n')
}
