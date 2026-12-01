import {
  pushDialogResult, removeUserDataDirectory, resetElectronStub,
  setVaultEncryptionAvailable, userDataDirectory,
} from './electron-stub'
import {
  pinClock, requirePinnedClock,
} from './clock'
import {
  queueId, resetIds,
} from './ids'
import { handleDump } from './dumps'
import {
  isOracleBooted, pointLibretranslateAt, resetBootState,
} from './bootstrap'
import {
  isSeedableName, seedDataFile,
} from './seed'
import {
  isServiceAccountFileName, writeServiceAccountCredentials,
} from './service-account'
import { announceDataDir } from './side-channel'
import {
  installNetworkRewrite,
} from './network-rewrite'
import {
  applyFakeRoutes, stopFake,
} from './fake-client'
import {
  hasStartedCall, resetCalls, runCall, startCall, waitCall,
} from './calls'
import { handleDocumentFileLine } from './document-files'
import {
  handleQuickTranslateLine,
  resetQuickTranslate,
} from './quick-translate'
import { dataTokenExpanded } from './data-token'
import {
  handlePlatformLine,
  noteCaseLine,
} from './case-platform'
import {
  field,
  INVALID_REQUEST_LINE_MESSAGE,
  NOT_WIRED_MESSAGE,
  oracleErrorLine,
  plainError,
  readBoolean,
  readNumber,
  readString,
  SEED_AFTER_BOOT_MESSAGE,
  VAULT_AFTER_BOOT_MESSAGE,
} from './protocol'
import { resolve } from 'node:path'
import { createInterface } from 'node:readline'

export function resetOracle(): void {
  removeUserDataDirectory()
  resetElectronStub()
  requirePinnedClock()
  resetIds()
  resetCalls()
  stopFake()
  resetBootState()
  resetQuickTranslate()
}

async function dispatch(request: unknown, id: number | null): Promise<string | null> {
  const type: string | null = readString(field(request, 't'))

  if (type === null) {
    return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
  }

  const isFirstCaseLine: boolean = noteCaseLine()

  if (type === 'platform') {
    return handlePlatformLine(request, id, isFirstCaseLine)
  }

  if (type === 'clock') {
    const ms: number | null = readNumber(field(request, 'ms'))

    if (ms === null) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    pinClock(ms)

    return null
  }

  if (type === 'uuid') {
    const value: string | null = readString(field(request, 'value'))

    if (value === null) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    queueId(value)

    return null
  }

  if (type === 'dialog') {
    const path: string | null = readString(field(request, 'path'))
    const canceled: boolean | null = readBoolean(field(request, 'cancel'))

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
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    return null
  }

  if (type === 'vault_encrypt_available') {
    if (isOracleBooted()) {
      return plainError(id, VAULT_AFTER_BOOT_MESSAGE)
    }

    const value: boolean | null = readBoolean(field(request, 'value'))

    if (value === null) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    setVaultEncryptionAvailable(value)

    return null
  }

  if (type === 'seed') {
    if (isOracleBooted()) {
      return plainError(id, SEED_AFTER_BOOT_MESSAGE)
    }

    const name: string | null = readString(field(request, 'name'))
    const text: string | null = readString(field(request, 'text'))

    if (name === null || text === null || !isSeedableName(name)) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    await seedDataFile(name, text)

    return null
  }

  if (type === 'file') {
    return handleDocumentFileLine(request, id)
  }

  if (type === 'service_account') {
    const name: string | null = readString(field(request, 'name'))
    const clientEmail: string | null = readString(field(request, 'client_email'))

    if (name === null || clientEmail === null || !isServiceAccountFileName(name)) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    await writeServiceAccountCredentials(name, clientEmail)

    return null
  }

  if (type === 'fake') {
    await pointLibretranslateAt(await applyFakeRoutes(
      field(request, 'routes'),
      field(request, 'jwt_public_key'),
    ))

    return null
  }

  if (type === 'dump') {
    return handleDump(id, field(request, 'what'))
  }

  if (type === 'call') {
    return runCall(id, request)
  }

  if (type === 'start') {
    if (id === null || hasStartedCall(id)) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    startCall(id, request)

    return null
  }

  if (type === 'wait') {
    if (id === null) {
      return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
    }

    const lines: string | null = await waitCall(id)

    return lines ?? plainError(id, INVALID_REQUEST_LINE_MESSAGE)
  }

  if (
    type === 'shortcut' ||
    type === 'clipboard' ||
    type === 'key' ||
    type === 'tray_quick_translate' ||
    type === 'settle'
  ) {
    return handleQuickTranslateLine(type, request, id)
  }

  return plainError(id, NOT_WIRED_MESSAGE)
}

export async function handleLine(line: string): Promise<string | null> {
  const expanded: string = dataTokenExpanded(line)
  let request: unknown

  try {
    request = JSON.parse(expanded)
  } catch (_err: unknown) {
    return plainError(null, INVALID_REQUEST_LINE_MESSAGE)
  }

  const id: number | null = readNumber(field(request, 'id'))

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

function cleanUpOnExit(): void {
  removeUserDataDirectory()
  stopFake()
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
    cleanUpOnExit()
  }
}

export function startStdinLoop(): void {
  installNetworkRewrite()
  requirePinnedClock()
  announceDataDir(userDataDirectory())

  process.on('SIGTERM', (): void => {
    cleanUpOnExit()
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
