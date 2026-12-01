import {
  describe, expect, it,
} from 'vitest'
import type { MessageParts } from '@tests/parity/oracle/message-split'
import {
  isAppAuthoredPlainErrorMessage,
  splitAdapterErrorText,
  splitMessageParts,
} from '@tests/parity/oracle/message-split'

const EM_DASH: string = ' \u2014 '
const NORMALIZE_CODE_MESSAGE: string = 'normalizeLanguage: providerCode must be non-empty'
const NORMALIZE_NAME_MESSAGE: string = 'normalizeLanguage: name must be non-empty'
const REGISTRY_MESSAGE: string = 'Unknown provider: __proto__'
const RAW_FS_MESSAGE: string =
  'ENOENT: no such file or directory, open \'/tmp/data/sa-key.json\''
const TOKEN_MARKER: string = `: failed to obtain access token${EM_DASH}`
const NETWORK_MARKER: string = `: network error${EM_DASH}`
const NESTED_MESSAGE: string = `google${TOKEN_MARKER}google${NETWORK_MARKER}error sending request`
const TRANSPORT_MESSAGE: string = `libretranslate: network error${EM_DASH}fetch failed`

function expectParts(parts: MessageParts, appText: string, detail: string | null): void {
  expect(parts.appText).toBe(appText)
  expect(parts.detail).toBe(detail)
}

describe('shared message split, section 6.4 app-authored plain Errors', () => {
  it('lists the two normalizeLanguage texts as app-authored', (): void => {
    expect(isAppAuthoredPlainErrorMessage(NORMALIZE_CODE_MESSAGE)).toBe(true)
    expect(isAppAuthoredPlainErrorMessage(NORMALIZE_NAME_MESSAGE)).toBe(true)
  })

  it('lists the registry Unknown provider texts as app-authored', (): void => {
    expect(isAppAuthoredPlainErrorMessage(REGISTRY_MESSAGE)).toBe(true)
    expect(isAppAuthoredPlainErrorMessage('Unknown provider: bogus')).toBe(true)
  })

  it('splits the app-authored normalizeLanguage plain Error like an AppError', (): void => {
    expectParts(splitMessageParts('Error', NORMALIZE_CODE_MESSAGE), NORMALIZE_CODE_MESSAGE, null)
    expectParts(splitMessageParts('Error', NORMALIZE_NAME_MESSAGE), NORMALIZE_NAME_MESSAGE, null)
  })

  it('splits the app-authored registry plain Error like an AppError', (): void => {
    expectParts(splitMessageParts('Error', REGISTRY_MESSAGE), REGISTRY_MESSAGE, null)
  })

  it('keeps a plain Error that is not an app-authored text whole in detail', (): void => {
    expectParts(splitMessageParts('Error', RAW_FS_MESSAGE), '', RAW_FS_MESSAGE)
  })

  it('keeps an app-authored message that is not the listed literal whole in detail', (): void => {
    const nearMiss: string = 'normalizeLanguage: providerCode must be empty'

    expectParts(splitMessageParts('Error', nearMiss), '', nearMiss)
  })

  it('keeps an app-authored text under a non-Error name whole in detail', (): void => {
    expectParts(splitMessageParts('SyntaxError', NORMALIZE_NAME_MESSAGE), '', NORMALIZE_NAME_MESSAGE)
  })

  it('splits a message with two detail markers at the earliest separator', (): void => {
    expectParts(
      splitMessageParts('AppError', NESTED_MESSAGE),
      `google${TOKEN_MARKER}`,
      `google${NETWORK_MARKER}error sending request`,
    )
  })

  it('splits a token message whose caught text carries a network marker at the first marker', (): void => {
    const caughtTokenMessage: string =
      `google${TOKEN_MARKER}request to https://oauth2.googleapis.com/token failed${NETWORK_MARKER}retry later`

    expectParts(
      splitMessageParts('AppError', caughtTokenMessage),
      `google${TOKEN_MARKER}`,
      `request to https://oauth2.googleapis.com/token failed${NETWORK_MARKER}retry later`,
    )
  })

  it('does not split a LibreTranslate body that contains a detail marker', (): void => {
    const bodyMessage: string =
      `libretranslate: invalid response body${EM_DASH}{"error":"upstream${NETWORK_MARKER}down"}`

    expectParts(splitMessageParts('AppError', bodyMessage), bodyMessage, null)
  })
})

describe('shared message split, provider:switch error strings', () => {
  it('splits an adapter error string after its earliest detail marker', (): void => {
    expectParts(
      splitAdapterErrorText(TRANSPORT_MESSAGE),
      `libretranslate: network error${EM_DASH}`,
      'fetch failed',
    )
  })

  it('splits an adapter error text without a detail marker as an AppError', (): void => {
    expectParts(splitAdapterErrorText(RAW_FS_MESSAGE), RAW_FS_MESSAGE, null)
  })

  it('splits app-authored adapter error texts with no detail span', (): void => {
    expectParts(splitAdapterErrorText(NORMALIZE_CODE_MESSAGE), NORMALIZE_CODE_MESSAGE, null)
  })
})
