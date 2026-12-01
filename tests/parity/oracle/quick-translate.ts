import {
  createQuickTranslateController,
  CLIPBOARD_READ_DELAY_MS,
} from '@electron/main/quick-translate-controller'
import type {
  QuickTranslateController,
  QuickTranslateControllerDeps,
} from '@electron/main/quick-translate-controller'
import {
  resolveUiohookKeycode,
} from '@shared/shortcuts/quick-translate'
import {
  deliverKeyEvent,
  resetUiohookStub,
  UiohookKey,
} from './uiohook-stub'
import { emitEffectLine } from './call-effects'
import {
  field,
  INVALID_REQUEST_LINE_MESSAGE,
  plainError,
  readBoolean,
  readString,
} from './protocol'

const EVENT_NAME: string = 'quick_translate_text'

const REGISTRATION_FAILURE_LOG_MESSAGES: string[] = [
  '[shortcuts] quick-translate registration failed',
  '[shortcuts] quick-translate re-registration failed',
]

const SUPPORTED_PLATFORMS: string[] = ['darwin', 'win32', 'linux']

const UNMAPPED_KEYCODE: number = -1

const DRAIN_ROUNDS: number = 3

const ORIGINAL_PLATFORM: string = process.platform

interface QuickTranslateRuntime {
  controller: QuickTranslateController | null
  clipboardText: string
  clipboardReadFails: boolean
  eventCount: number
  shortcutFailureReason: string | null
  pendingReads: Promise<void>[]
}

const runtime: QuickTranslateRuntime = {
  controller: null,
  clipboardText: '',
  clipboardReadFails: false,
  eventCount: 0,
  shortcutFailureReason: null,
  pendingReads: [],
}

function readClipboardText(): Promise<string> {
  const result: Promise<string> = runtime.clipboardReadFails
    ? Promise.reject(new Error('oracle: quick-translate clipboard read failed'))
    : Promise.resolve(runtime.clipboardText)

  runtime.clipboardReadFails = false

  const settledRead: Promise<void> = result.then(
    (): void => undefined,
    (): void => undefined,
  )

  runtime.pendingReads.push(settledRead)

  return result
}

function buildController(): QuickTranslateController {
  const deps: QuickTranslateControllerDeps = {
    ensureAccessibilityPermission: (): boolean => true,
    readClipboardText,
    sendTextToMainWindow: (text: string): void => {
      runtime.eventCount += 1

      emitEffectLine((): string => JSON.stringify({
        t: 'event',
        name: EVENT_NAME,
        text,
      }))
    },
    showWarning: (_input: {
      title: string
      message: string
      detail: string
    }): void => undefined,
    logger: (message: string, err?: unknown): void => {
      if (REGISTRATION_FAILURE_LOG_MESSAGES.includes(message) && typeof err === 'string') {
        runtime.shortcutFailureReason = err
      }
    },
    onAppExit: (_listener: () => void): void => undefined,
    get platform(): NodeJS.Platform {
      return process.platform
    },
  }

  return createQuickTranslateController(deps)
}

function controller(): QuickTranslateController {
  const existing: QuickTranslateController | null = runtime.controller

  if (existing !== null) {
    return existing
  }

  const built: QuickTranslateController = buildController()

  runtime.controller = built

  return built
}

function pinPlatform(platform: string): void {
  Object.defineProperty(process, 'platform', {
    value: platform,
    configurable: true,
    writable: true,
  })
}

function handleShortcutLine(request: unknown, id: number | null): string | null {
  const accelerator: string | null = readString(field(request, 'accelerator'))
  const enabled: boolean | null = readBoolean(field(request, 'enabled'))
  const platformRaw: unknown = field(request, 'platform')

  if (accelerator === null || enabled === null) {
    return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
  }

  if (platformRaw !== undefined) {
    const platform: string | null = readString(platformRaw)

    if (platform === null || !SUPPORTED_PLATFORMS.includes(platform)) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    pinPlatform(platform)
  }

  runtime.shortcutFailureReason = null

  controller().applyFromSettings(accelerator, enabled)

  const reason: string | null = runtime.shortcutFailureReason

  runtime.shortcutFailureReason = null

  if (reason !== null) {
    return plainError(id, reason)
  }

  return null
}

function handleClipboardLine(request: unknown, id: number | null): string | null {
  const textRaw: unknown = field(request, 'text')
  const failRaw: unknown = field(request, 'fail')

  if (textRaw !== undefined) {
    const text: string | null = readString(textRaw)

    if (text === null || failRaw !== undefined) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    runtime.clipboardText = text
    runtime.clipboardReadFails = false

    return null
  }

  if (failRaw === true) {
    runtime.clipboardReadFails = true

    return null
  }

  return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
}

function readOptionalBoolean(source: unknown, key: string): boolean | null {
  const raw: unknown = field(source, key)

  if (raw === undefined) {
    return false
  }

  return readBoolean(raw)
}

function handleKeyLine(request: unknown, id: number | null): string | null {
  const key: string | null = readString(field(request, 'key'))

  if (key === null) {
    return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
  }

  const meta: boolean | null = readOptionalBoolean(request, 'meta')
  const ctrl: boolean | null = readOptionalBoolean(request, 'ctrl')
  const alt: boolean | null = readOptionalBoolean(request, 'alt')
  const shift: boolean | null = readOptionalBoolean(request, 'shift')

  if (meta === null || ctrl === null || alt === null || shift === null) {
    return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
  }

  const keycode: number = resolveUiohookKeycode(key, UiohookKey) ?? UNMAPPED_KEYCODE

  deliverKeyEvent({
    keycode,
    metaKey: meta,
    ctrlKey: ctrl,
    altKey: alt,
    shiftKey: shift,
  })

  return null
}

function realSleep(ms: number): Promise<void> {
  return new Promise<void>((resolveSleep: () => void): void => {
    setTimeout(resolveSleep, ms)
  })
}

async function drainPendingReads(): Promise<void> {
  for (let round: number = 0; round < DRAIN_ROUNDS; round += 1) {
    const pending: Promise<void>[] = runtime.pendingReads

    runtime.pendingReads = []
    await Promise.all(pending)
    await realSleep(0)
  }
}

async function handleSettleLine(): Promise<string> {
  await realSleep(CLIPBOARD_READ_DELAY_MS)
  await drainPendingReads()

  return JSON.stringify({
    t: 'settled',
    events: runtime.eventCount,
  })
}

export async function handleQuickTranslateLine(
  type: string,
  request: unknown,
  id: number | null,
): Promise<string | null> {
  if (type === 'shortcut') {
    return handleShortcutLine(request, id)
  }

  if (type === 'clipboard') {
    return handleClipboardLine(request, id)
  }

  if (type === 'key') {
    return handleKeyLine(request, id)
  }

  if (type === 'tray_quick_translate') {
    void controller().forwardClipboardText()

    return null
  }

  return handleSettleLine()
}

export function resetQuickTranslate(): void {
  runtime.controller = null
  runtime.clipboardText = ''
  runtime.clipboardReadFails = false
  runtime.eventCount = 0
  runtime.shortcutFailureReason = null
  runtime.pendingReads = []

  resetUiohookStub()

  if (process.platform !== ORIGINAL_PLATFORM) {
    Object.defineProperty(process, 'platform', {
      value: ORIGINAL_PLATFORM,
      configurable: true,
      writable: true,
    })
  }
}
