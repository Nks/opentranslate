import {
  ipcHandlers, pushDialogResult, removeUserDataDirectory, resetElectronStub,
  setVaultEncryptionAvailable,
} from './electron-stub'
import type { IpcHandler } from './electron-stub'
import {
  pinClock, requirePinnedClock,
} from './clock'
import {
  queueId, resetIds,
} from './ids'
import { handleDump } from './dumps'
import { setVaultReadCallId } from './vault-effects'
import {
  errorLine,
  field,
  NO_PINNED_CLOCK_MESSAGE,
  NO_PINNED_UUID_MESSAGE,
  NOT_WIRED_MESSAGE,
  oracleErrorLine,
  parseRendered,
  plainError,
  readBoolean,
  readNumber,
  readString,
  resultLine,
  thrownText,
  VAULT_AFTER_BOOT_MESSAGE,
} from './protocol'
import { resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { channels } from '@electron/ipc/channels'
import { registerIpcHandlers } from '@electron/main/ipc-setup'
import type { IpcSetupDeps } from '@electron/main/ipc-setup'

const INVALID_LINE_MESSAGE: string = 'oracle: invalid request line'

const wiredChannels: Set<string> = new Set<string>([
  channels['app:get-version'],
  channels['app:get-platform'],
  channels['settings:get'],
  channels['settings:update'],
  channels['settings:reset'],
  channels['settings:pick-file'],
  channels['secrets:set'],
  channels['secrets:test'],
  channels['history:add'],
  channels['history:list'],
  channels['history:search'],
  channels['history:delete'],
  channels['history:clear'],
  channels['history:toggle'],
])

let handlersFromBoot: Map<string, IpcHandler> | null = null

function boot(): Map<string, IpcHandler> {
  if (handlersFromBoot === null) {
    const deps: IpcSetupDeps = {
      isDev: false,
      quickTranslateController: () => null,
      appSettingsApplier: {
        apply: (): void => undefined,
      },
    }

    registerIpcHandlers(deps)
    handlersFromBoot = ipcHandlers
  }

  return handlersFromBoot
}

export function resetOracle(): void {
  removeUserDataDirectory()
  resetElectronStub()
  requirePinnedClock()
  resetIds()
  handlersFromBoot = null
}

async function handleCall(
  id: number | null,
  channel: unknown,
  args: unknown,
): Promise<string> {
  const name = readString(channel)

  if (name === null || !wiredChannels.has(name)) {
    return plainError(id, NOT_WIRED_MESSAGE)
  }

  const handler: IpcHandler | undefined = boot().get(name)

  if (handler === undefined) {
    return plainError(id, NOT_WIRED_MESSAGE)
  }

  setVaultReadCallId(id)

  try {
    return resultLine(id, await handler({}, args === null ? undefined : args))
  } catch (err: unknown) {
    const rendered = thrownText(err)
    const parts = parseRendered(rendered)

    if (parts.message === NO_PINNED_UUID_MESSAGE || parts.message === NO_PINNED_CLOCK_MESSAGE) {
      return plainError(id, parts.message)
    }

    return errorLine(id, parts, rendered)
  } finally {
    setVaultReadCallId(null)
  }
}

async function dispatch(request: unknown, id: number | null): Promise<string | null> {
  const type = readString(field(request, 't'))

  if (type === 'clock') {
    const ms = readNumber(field(request, 'ms'))

    if (ms === null) {
      return plainError(id, INVALID_LINE_MESSAGE)
    }

    pinClock(ms)

    return null
  }

  if (type === 'uuid') {
    const value = readString(field(request, 'value'))

    if (value === null) {
      return plainError(id, INVALID_LINE_MESSAGE)
    }

    queueId(value)

    return null
  }

  if (type === 'dialog') {
    const path = readString(field(request, 'path'))
    const canceled = readBoolean(field(request, 'cancel'))

    if (path !== null) {
      pushDialogResult({
        canceled: false,
        filePaths: [path],
      })
    } else if (canceled === true) {
      pushDialogResult({
        canceled: true,
        filePaths: [],
      })
    } else {
      return plainError(id, INVALID_LINE_MESSAGE)
    }

    return null
  }

  if (type === 'vault_encrypt_available') {
    if (handlersFromBoot !== null) {
      return plainError(id, VAULT_AFTER_BOOT_MESSAGE)
    }

    const value = readBoolean(field(request, 'value'))

    if (value === null) {
      return plainError(id, INVALID_LINE_MESSAGE)
    }

    setVaultEncryptionAvailable(value)

    return null
  }

  if (type === 'call') {
    return handleCall(id, field(request, 'channel'), field(request, 'args'))
  }

  if (type === 'dump') {
    return handleDump(id, field(request, 'what'))
  }

  return plainError(id, NOT_WIRED_MESSAGE)
}

export async function handleLine(line: string): Promise<string | null> {
  let request: unknown

  try {
    request = JSON.parse(line)
  } catch (_err: unknown) {
    return plainError(null, INVALID_LINE_MESSAGE)
  }

  const id = readNumber(field(request, 'id'))

  try {
    return await dispatch(request, id)
  } catch (err: unknown) {
    return oracleErrorLine(id, err)
  }
}

function writeResponse(line: string | null): void {
  if (line === null) {
    return
  }

  process.stdout.write(`${line}\n`)
}

async function runStdinLines(): Promise<void> {
  const reader = createInterface({
    input: process.stdin,
  })

  try {
    for await (const line of reader) {
      writeResponse(await handleLine(line))
    }
  } catch (err: unknown) {
    writeResponse(oracleErrorLine(null, err))
  } finally {
    removeUserDataDirectory()
  }
}

export function startStdinLoop(): void {
  requirePinnedClock()
  process.on('SIGTERM', (): void => {
    removeUserDataDirectory()
    process.exit(0)
  })

  void runStdinLines()
}

function runsAsMainBundle(): boolean {
  const invoked: string | undefined = process.argv[1]

  if (invoked === undefined || typeof __filename !== 'string') {
    return false
  }

  return resolve(invoked) === __filename
}

if (runsAsMainBundle()) {
  startStdinLoop()
}
