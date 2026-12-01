import {
  describe, expect, it,
} from 'vitest'
import type { RenderedError } from '@tests/parity/oracle/protocol'
import { parseRendered } from '@tests/parity/oracle/protocol'

const EM_DASH: string = ' \u2014 '

const SETTINGS_UPDATE_MESSAGE: string =
  'Invalid settings update at app.historyEnabled: ' +
  'Invalid input: expected boolean, received undefined'
const PROVIDER_PATCH_MESSAGE: string =
  'Invalid settings patch for provider "libretranslate": ' +
  'Invalid input: expected object, received string'
const HISTORY_INIT_PREFIX: string =
  'History store is unavailable. better-sqlite3 failed to initialise: '
const HISTORY_INIT_CAUSE: string = 'Cannot find module \'better-sqlite3\''
const HISTORY_INIT_TAIL: string = `. Reinstall (pnpm install)${EM_DASH}` +
  ' postinstall rebuilds the native module against the current Electron ABI.'
const TRANSPORT_MESSAGE: string = `libretranslate: network error${EM_DASH}fetch failed`
const INTERRUPTED_MESSAGE: string = `google: response interrupted${EM_DASH}terminated`
const DOWNLOAD_INTERRUPTED_MESSAGE: string =
  `libretranslate: download interrupted${EM_DASH}aborted`
const TOKEN_MESSAGE: string = `google: failed to obtain access token${EM_DASH}` +
  'request to https://oauth2.googleapis.com/token failed, reason: socket hang up'
const PROJECT_ID_MESSAGE: string = `google: failed to read project id${EM_DASH}` +
  'Could not load the default credentials. Browse to ' +
  'https://cloud.google.com/docs/authentication/getting-started for more information.'
const OUTPUT_WRITE_PREFIX: string = 'document: could not save the translated file ('
const OUTPUT_WRITE_SUFFIX: string = `)${EM_DASH}` +
  'Check that the folder is writable and has free space.'
const SYNTAX_ERROR_MESSAGE: string =
  'Expected property name or \'}\' in JSON at position 1 (line 1 column 2)'
const NORMALIZE_MESSAGE: string = 'normalizeLanguage: providerCode must be non-empty'

function renderedLine(category: string, name: string, message: string): string {
  return `[${category}] ${name}: ${message}`
}

function expectParts(
  line: RenderedError,
  category: string,
  name: string,
  message: string,
  appText: string,
  detail: string | null,
): void {
  expect(line.category).toBe(category)
  expect(line.name).toBe(name)
  expect(line.message).toBe(message)
  expect(line.appText).toBe(appText)
  expect(line.detail).toBe(detail)
}

describe('oracle error line split', () => {
  it('splits the settings update template at the first colon separator', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('unknown', 'Error', SETTINGS_UPDATE_MESSAGE),
    )

    expectParts(
      parsed,
      'unknown',
      'Error',
      SETTINGS_UPDATE_MESSAGE,
      'Invalid settings update at app.historyEnabled: ',
      'Invalid input: expected boolean, received undefined',
    )
  })

  it('splits the provider slice reject template at the colon separator', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('unknown', 'Error', PROVIDER_PATCH_MESSAGE),
    )

    expectParts(
      parsed,
      'unknown',
      'Error',
      PROVIDER_PATCH_MESSAGE,
      'Invalid settings patch for provider "libretranslate": ',
      'Invalid input: expected object, received string',
    )
  })

  it('cuts the caught cause out of the history init template', (): void => {
    const historyMessage: string = `${HISTORY_INIT_PREFIX}${HISTORY_INIT_CAUSE}${HISTORY_INIT_TAIL}`
    const parsed: RenderedError = parseRendered(
      renderedLine('unknown', 'Error', historyMessage),
    )

    expectParts(
      parsed,
      'unknown',
      'Error',
      historyMessage,
      `${HISTORY_INIT_PREFIX}${HISTORY_INIT_TAIL}`,
      HISTORY_INIT_CAUSE,
    )
  })

  it('keeps an untagged http status line whole in app_text', (): void => {
    const message: string = `libretranslate: http 429${EM_DASH}slow down`
    const parsed: RenderedError = parseRendered(renderedLine('rate_limited', 'AppError', message))

    expectParts(parsed, 'rate_limited', 'AppError', message, message, null)
  })

  it('keeps the redirect template whole in app_text', (): void => {
    const message: string = `google: endpoint answered with a redirect (HTTP 302)${EM_DASH}` +
      ' Redirects are not followed; use the final URL as the endpoint in Settings.'
    const parsed: RenderedError = parseRendered(
      renderedLine('endpoint_unreachable', 'AppError', message),
    )

    expectParts(parsed, 'endpoint_unreachable', 'AppError', message, message, null)
  })

  it('keeps the provider body span whole in app_text', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('authentication_failure', 'AppError', 'google: Denied'),
    )

    expectParts(parsed, 'authentication_failure', 'AppError', 'google: Denied', 'google: Denied', null)
  })

  it('keeps an em-dash that is not a detail marker whole in app_text', (): void => {
    const message: string = `no active provider adapter${EM_DASH}call setAdapter before translate`
    const parsed: RenderedError = parseRendered(
      renderedLine('internal_app_error', 'AppError', message),
    )

    expectParts(parsed, 'internal_app_error', 'AppError', message, message, null)
  })

  it('splits the transport template after the em-dash separator', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('endpoint_unreachable', 'AppError', TRANSPORT_MESSAGE),
    )

    expectParts(
      parsed,
      'endpoint_unreachable',
      'AppError',
      TRANSPORT_MESSAGE,
      `libretranslate: network error${EM_DASH}`,
      'fetch failed',
    )
  })

  it('splits the response interrupted template after the em-dash separator', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('endpoint_unreachable', 'AppError', INTERRUPTED_MESSAGE),
    )

    expectParts(
      parsed,
      'endpoint_unreachable',
      'AppError',
      INTERRUPTED_MESSAGE,
      `google: response interrupted${EM_DASH}`,
      'terminated',
    )
  })

  it('splits the download interrupted template after the em-dash separator', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('endpoint_unreachable', 'AppError', DOWNLOAD_INTERRUPTED_MESSAGE),
    )

    expectParts(
      parsed,
      'endpoint_unreachable',
      'AppError',
      DOWNLOAD_INTERRUPTED_MESSAGE,
      `libretranslate: download interrupted${EM_DASH}`,
      'aborted',
    )
  })

  it('splits the caught token failure after the em-dash separator', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('authentication_failure', 'AppError', TOKEN_MESSAGE),
    )

    expectParts(
      parsed,
      'authentication_failure',
      'AppError',
      TOKEN_MESSAGE,
      `google: failed to obtain access token${EM_DASH}`,
      'request to https://oauth2.googleapis.com/token failed, reason: socket hang up',
    )
  })

  it('splits the caught project id failure after the em-dash separator', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('authentication_failure', 'AppError', PROJECT_ID_MESSAGE),
    )

    expectParts(
      parsed,
      'authentication_failure',
      'AppError',
      PROJECT_ID_MESSAGE,
      `google: failed to read project id${EM_DASH}`,
      'Could not load the default credentials. Browse to ' +
      'https://cloud.google.com/docs/authentication/getting-started for more information.',
    )
  })

  it('splits a caught text that repeats the marker at the first separator', (): void => {
    const repeated: string = `libretranslate: network error${EM_DASH}${TRANSPORT_MESSAGE}`
    const parsed: RenderedError = parseRendered(
      renderedLine('endpoint_unreachable', 'AppError', repeated),
    )

    expectParts(
      parsed,
      'endpoint_unreachable',
      'AppError',
      repeated,
      `libretranslate: network error${EM_DASH}`,
      TRANSPORT_MESSAGE,
    )
  })

  it('cuts the code span out of the output write template keeping both parens', (): void => {
    const message: string = `${OUTPUT_WRITE_PREFIX}EACCES${OUTPUT_WRITE_SUFFIX}`
    const parsed: RenderedError = parseRendered(
      renderedLine('internal_app_error', 'AppError', message),
    )

    expectParts(
      parsed,
      'internal_app_error',
      'AppError',
      message,
      `${OUTPUT_WRITE_PREFIX}${OUTPUT_WRITE_SUFFIX}`,
      'EACCES',
    )
  })

  it('splits the literal unknown code of the output write template', (): void => {
    const message: string = `${OUTPUT_WRITE_PREFIX}unknown${OUTPUT_WRITE_SUFFIX}`
    const parsed: RenderedError = parseRendered(
      renderedLine('internal_app_error', 'AppError', message),
    )

    expectParts(
      parsed,
      'internal_app_error',
      'AppError',
      message,
      `${OUTPUT_WRITE_PREFIX}${OUTPUT_WRITE_SUFFIX}`,
      'unknown',
    )
  })

  it('keeps a raw fs code-free message whole in app_text for AppError', (): void => {
    const message: string = `${OUTPUT_WRITE_PREFIX}EACCES - unparenthesised tail`
    const parsed: RenderedError = parseRendered(
      renderedLine('internal_app_error', 'AppError', message),
    )

    expectParts(parsed, 'internal_app_error', 'AppError', message, message, null)
  })

  it('sends a whole corrupt-file SyntaxError to detail', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('unknown', 'SyntaxError', SYNTAX_ERROR_MESSAGE),
    )

    expectParts(parsed, 'unknown', 'SyntaxError', SYNTAX_ERROR_MESSAGE, '', SYNTAX_ERROR_MESSAGE)
  })

  it('splits an app-authored plain normalizeLanguage error like an AppError', (): void => {
    const parsed: RenderedError = parseRendered(
      renderedLine('unknown', 'Error', NORMALIZE_MESSAGE),
    )

    expectParts(parsed, 'unknown', 'Error', NORMALIZE_MESSAGE, NORMALIZE_MESSAGE, null)
  })

  it('splits an app-authored registry plain Error like an AppError', (): void => {
    const message: string = 'Unknown provider: __proto__'
    const parsed: RenderedError = parseRendered(renderedLine('unknown', 'Error', message))

    expectParts(parsed, 'unknown', 'Error', message, message, null)
  })

  it('keeps a plain fs error that is not app-authored whole in detail', (): void => {
    const message: string =
      'ENOENT: no such file or directory, open \'/tmp/data/sa-key.json\''
    const parsed: RenderedError = parseRendered(renderedLine('unknown', 'Error', message))

    expectParts(parsed, 'unknown', 'Error', message, '', message)
  })

  it('splits a message carrying two detail markers at the earliest separator', (): void => {
    const nested: string =
      `google: failed to obtain access token${EM_DASH}google: network error${EM_DASH}` +
      'error sending request'
    const parsed: RenderedError = parseRendered(
      renderedLine('authentication_failure', 'AppError', nested),
    )

    expectParts(
      parsed,
      'authentication_failure',
      'AppError',
      nested,
      `google: failed to obtain access token${EM_DASH}`,
      `google: network error${EM_DASH}error sending request`,
    )
  })

  it('sends a raw TypeError whole to detail', (): void => {
    const message: string = 'Cannot read properties of undefined (reading \'providerId\')'
    const parsed: RenderedError = parseRendered(renderedLine('unknown', 'TypeError', message))

    expectParts(parsed, 'unknown', 'TypeError', message, '', message)
  })
})
