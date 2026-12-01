import type {
  ElectronApplication, Page,
} from '@playwright/test'

interface SettingsBridge {
  api: {
    settings: {
      update: (patch: Record<string, unknown>) => Promise<unknown>
    }
  }
}

interface VersionBridge {
  api: {
    getVersion: () => Promise<string>
  }
}

export interface SwitchResult {
  error?: string | null
}

interface SwitchBridge {
  api: {
    providers: {
      switch: (input: {
        providerId: string
      }) => Promise<SwitchResult>
    }
  }
}

interface HistoryBridge {
  api: {
    history: {
      list: (input: {
        limit?: number
      }) => Promise<unknown[]>
    }
  }
}

export interface SwitchResult {
  error?: string | null
}

export async function updateSettings(
  page: Page,
  patch: Record<string, unknown>,
): Promise<void> {
  await page.evaluate(async (settingsPatch: Record<string, unknown>): Promise<void> => {
    const bridge: SettingsBridge = globalThis as unknown as SettingsBridge

    await bridge.api.settings.update(settingsPatch)
  }, patch)
}

export async function readVersion(page: Page): Promise<string> {
  return page.evaluate(async (): Promise<string> => {
    const bridge: VersionBridge = globalThis as unknown as VersionBridge

    return bridge.api.getVersion()
  })
}

export async function switchProviderApi(
  page: Page,
  providerId: string,
): Promise<SwitchResult> {
  return page.evaluate(async (id: string): Promise<SwitchResult> => {
    const bridge: SwitchBridge = globalThis as unknown as SwitchBridge

    return bridge.api.providers.switch({
      providerId: id,
    })
  }, providerId)
}

export async function readHistorySummary(page: Page): Promise<string> {
  return page.evaluate(async (): Promise<string> => {
    const bridge: HistoryBridge = globalThis as unknown as HistoryBridge
    const entries: unknown[] = await bridge.api.history.list({
      limit: 50,
    })

    return JSON.stringify(entries.map((entry: unknown): unknown[] => {
      const item: Record<string, unknown> = entry as Record<string, unknown>

      return [item.sourceLanguageCode, item.targetLanguageCode, item.provider, item.sourceText]
    }))
  })
}

export async function writeClipboard(
  app: ElectronApplication,
  text: string,
): Promise<void> {
  await app.evaluate(({
    clipboard,
  }): void => {
    clipboard.writeText(text)
  })
}

export async function stubOpenDialog(
  app: ElectronApplication,
  pickedPath: string,
): Promise<void> {
  await app.evaluate(({
    dialog,
  }, path: string): void => {
    dialog.showOpenDialog = (async (): Promise<{
      canceled: boolean
      filePaths: string[]
    }> => ({
      canceled: false,
      filePaths: [path],
    })) as unknown as typeof dialog.showOpenDialog
  }, pickedPath)
}
