import {
  mkdtempSync, rmSync,
} from 'node:fs'
import {
  createCipheriv, createDecipheriv, createHash,
} from 'crypto'
import type {
  Cipheriv, Decipheriv,
} from 'crypto'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

export type IpcHandler = (event: unknown, payload?: unknown) => Promise<unknown>

export interface DialogResult {
  canceled: boolean
  filePaths: string[]
}

interface StubApp {
  getVersion: () => string
  getPath: (name: string) => string
}

interface StubDialog {
  showOpenDialog: (options: unknown) => Promise<DialogResult>
}

interface StubShell {
  showItemInFolder: (fullPath: string) => void
}

interface StubIpcMain {
  handle: (channel: string, handler: IpcHandler) => void
}

interface StubSafeStorage {
  isEncryptionAvailable: () => boolean
  encryptString: (plainText: string) => Buffer
  decryptString: (encrypted: Buffer) => string
}

export const ORACLE_APP_VERSION: string = '0.1.1'

export const ipcHandlers: Map<string, IpcHandler> = new Map()
export const revealedPaths: string[] = []

const dialogQueue: DialogResult[] = []
const cipherKey: Buffer = createHash('sha256')
  .update('translator-parity-oracle-safe-storage-stub')
  .digest()
const cipherIv: Buffer = Buffer.alloc(16)

let vaultEncryptionAvailable: boolean = true
let userDataDir: string = ''

function tempParentDirectory(): string {
  const configured: string | undefined = process.env.ORACLE_TMP_ROOT

  return configured === undefined || configured === '' ? tmpdir() : configured
}

export function userDataDirectory(): string {
  if (userDataDir === '') {
    userDataDir = mkdtempSync(join(tempParentDirectory(), 'translator-rn-oracle-userdata-'))
  }

  return userDataDir
}

export function removeUserDataDirectory(): void {
  if (userDataDir !== '') {
    rmSync(userDataDir, {
      force: true,
      recursive: true,
    })

    userDataDir = ''
  }
}

export function pushDialogResult(result: DialogResult): void {
  dialogQueue.push(result)
}

export function setVaultEncryptionAvailable(value: boolean): void {
  vaultEncryptionAvailable = value
}

export function resetElectronStub(): void {
  ipcHandlers.clear()
  revealedPaths.length = 0
  dialogQueue.length = 0
  vaultEncryptionAvailable = true
  userDataDir = ''
}

export const app: StubApp = {
  getVersion: (): string => ORACLE_APP_VERSION,
  getPath: (name: string): string => {
    if (name !== 'userData') {
      throw new Error(`oracle: unsupported app path "${name}"`)
    }

    return userDataDirectory()
  },
}

export const dialog: StubDialog = {
  showOpenDialog: async (_options: unknown): Promise<DialogResult> => {
    const next: DialogResult | undefined = dialogQueue.shift()

    return next ?? {
      canceled: true,
      filePaths: [],
    }
  },
}

export const shell: StubShell = {
  showItemInFolder: (fullPath: string): void => {
    revealedPaths.push(fullPath)
  },
}

export const ipcMain: StubIpcMain = {
  handle: (channel: string, handler: IpcHandler): void => {
    ipcHandlers.set(channel, handler)
  },
}

export const safeStorage: StubSafeStorage = {
  isEncryptionAvailable: (): boolean => vaultEncryptionAvailable,
  encryptString: (plainText: string): Buffer => {
    const cipher: Cipheriv = createCipheriv('aes-256-cbc', cipherKey, cipherIv)

    return Buffer.concat([
      cipher.update(plainText, 'utf8'),
      cipher.final(),
    ])
  },
  decryptString: (encrypted: Buffer): string => {
    const decipher: Decipheriv = createDecipheriv('aes-256-cbc', cipherKey, cipherIv)

    return Buffer.concat([
      decipher.update(encrypted),
      decipher.final(),
    ]).toString('utf8')
  },
}

export const clipboard: Record<string, never> = {}
