import { _electron as electron } from '@playwright/test'
import type {
  ElectronApplication, Page,
} from '@playwright/test'
import { resolve } from 'node:path'
import { guardCleanup } from './cleanup-guard'
import { readVersion } from './electron-bridge'
import { closeAppBounded } from './electron-close'
import {
  appKillGraceTimeout, appLaunchTimeout, appRollbackTimeout, appStopTimeout,
  appTermGraceTimeout, deadline, stepTimeout,
} from './timeouts'

export interface LaunchedElectron {
  app: ElectronApplication
  page: Page
}

async function bringUpWindow(app: ElectronApplication): Promise<Page> {
  const page: Page = await app.firstWindow({
    timeout: appLaunchTimeout,
  })

  await page.waitForLoadState('domcontentloaded', {
    timeout: appLaunchTimeout,
  })
  await page.waitForFunction((): boolean => typeof (globalThis as unknown as {
    api?: unknown
  }).api === 'object', null, {
    timeout: appLaunchTimeout,
  })
  await deadline(stepTimeout, readVersion(page), 'electron launch: app:get-version')

  return page
}

export async function launchElectron(
  rootDir: string,
  dataDir: string,
  fakeOrigin: string,
): Promise<LaunchedElectron> {
  const wrapperEntry: string = resolve(
    rootDir,
    'tests/parity/scenario-runner/electron-main-entry.cjs',
  )
  const app: ElectronApplication = await electron.launch({
    args: [
      wrapperEntry,
      resolve(rootDir, 'dist-electron/main.cjs'),
      `--user-data-dir=${dataDir}`,
    ],
    cwd: rootDir,
    env: {
      ...process.env,
      NODE_ENV: 'test',
      OPENTRANSLATE_FAKE_ORIGIN: fakeOrigin,
    },
    timeout: appLaunchTimeout,
  })
  const page: Page = await guardCleanup(
    'electron launch',
    {
      close: async (): Promise<void> => {
        await closeAppBounded(app, appStopTimeout, appTermGraceTimeout, appKillGraceTimeout)
      },
    },
    appRollbackTimeout,
    async (): Promise<Page> => bringUpWindow(app),
  )

  return {
    app,
    page,
  }
}
