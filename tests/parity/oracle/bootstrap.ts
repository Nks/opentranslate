import {
  ipcHandlers,
} from './electron-stub'
import type { IpcHandler } from './electron-stub'
import {
  registerHarnessProviders,
} from './harness-providers'
import {
  installNetworkRewrite,
} from './network-rewrite'
import { readString } from './protocol'
import { resetProviderRegistryForTest } from '@electron/providers'
import { channels } from '@electron/ipc/channels'
import { registerIpcHandlers } from '@electron/main/ipc-setup'
import type { IpcSetupDeps } from '@electron/main/ipc-setup'
import type { SettingsStore } from '@electron/services/settings/store'

const LIBRETRANSLATE_PROVIDER_ID: string = 'libretranslate'

const bootDeps: IpcSetupDeps = {
  isDev: false,
  quickTranslateController: (): null => null,
  appSettingsApplier: {
    apply: (): void => undefined,
  },
}

const wiredChannels: Set<string> = new Set<string>([
  channels['app:get-version'],
  channels['app:get-platform'],
  channels['providers:list'],
  channels['provider:switch'],
  channels['settings:get'],
  channels['settings:update'],
  channels['settings:reset'],
  channels['settings:pick-file'],
  channels['secrets:set'],
  channels['secrets:test'],
  channels['translation:translate'],
  channels['translation:cancel'],
  channels['translation:detect'],
  channels['language:list'],
  channels['history:add'],
  channels['history:list'],
  channels['history:search'],
  channels['history:delete'],
  channels['history:clear'],
  channels['history:toggle'],
  channels['document:status'],
  channels['document:pick'],
  channels['document:drop'],
  channels['document:translate'],
  channels['document:reveal'],
])

export interface OracleBoot {
  handlers: Map<string, IpcHandler>
  settings: SettingsStore
}

let bootState: OracleBoot | null = null

export function bootOracle(): OracleBoot {
  if (bootState === null) {
    installNetworkRewrite()

    const setup = registerIpcHandlers(bootDeps)

    registerHarnessProviders()
    bootState = {
      handlers: ipcHandlers,
      settings: setup.store,
    }
  }

  return bootState
}

export function isOracleBooted(): boolean {
  return bootState !== null
}

export function resetBootState(): void {
  bootState = null
  resetProviderRegistryForTest()
}

export function wiredHandler(channel: unknown): IpcHandler | null {
  const name: string | null = readString(channel)

  if (name === null || !wiredChannels.has(name)) {
    return null
  }

  return bootOracle().handlers.get(name) ?? null
}

export async function pointLibretranslateAt(origin: string): Promise<void> {
  const settings: SettingsStore = bootOracle().settings

  await settings.save({
    providers: {
      [LIBRETRANSLATE_PROVIDER_ID]: {
        endpoint: origin,
      },
    },
  })
}
