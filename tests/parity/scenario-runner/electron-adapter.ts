import type {
  ElectronApplication, Locator, Page,
} from '@playwright/test'
import {
  expectAbsentTarget,
  expectEnabledState,
  expectFileAt,
  expectHistoryRowCount,
  expectTextAt,
  expectValueOf,
  targetLocator,
  waitForSpec,
} from './assertions'
import {
  loadBinding, resolveText, rewriteProviderPayload, withFakeOrigin,
} from './bindings'
import type {
  AppBinding,
} from './bindings'
import {
  readHistorySummary,
  stubOpenDialog,
  switchProviderApi,
  updateSettings,
  writeClipboard,
} from './electron-bridge'
import { closeAppBounded } from './electron-close'
import {
  clickFilePicker, keyCombination, openAndPick,
} from './electron-interactions'
import { launchElectron } from './electron-launch'
import type {
  LaunchedElectron,
} from './electron-launch'
import type {
  Scenario, StepTarget, WaitSpec,
} from './loader'
import { ScenarioSandbox } from './scenario-sandbox'
import {
  actionTimeout, appKillGraceTimeout, appStopTimeout, appTermGraceTimeout,
} from './timeouts'
import type {
  AppAdapter,
} from './verbs'
import type {
  FixtureWorkspace,
} from './fixture-workspace'

export class ElectronScenarioAdapter implements AppAdapter {
  private readonly scenario: Scenario
  private readonly rootDir: string
  private readonly binding: AppBinding
  private sandbox: ScenarioSandbox | null = null
  private app: ElectronApplication | null = null
  private page: Page | null = null
  private stopped: boolean = false

  constructor(scenario: Scenario, rootDir: string, bindingJson: string | null) {
    this.scenario = scenario
    this.rootDir = rootDir
    this.binding = loadBinding(bindingJson)
  }

  async start(): Promise<void> {
    this.sandbox = await ScenarioSandbox.create(
      this.scenario.id,
      this.scenario.routes,
      this.rootDir,
    )
  }

  async stop(): Promise<void> {
    this.stopped = true

    try {
      await this.closeApp()
    } catch (err: unknown) {
      const detail: string = err instanceof Error ? err.message : String(err)

      process.stderr.write(`scenario-runner: closing app after ${this.scenario.id} failed: ${detail}\n`)
    }

    if (this.sandbox !== null) {
      await this.sandbox.dispose()
      this.sandbox = null
    }
  }

  private async closeApp(): Promise<void> {
    const app: ElectronApplication | null = this.app

    if (app !== null) {
      this.app = null
      this.page = null
      await this.closeElectron(app)
    }
  }

  private async closeElectron(app: ElectronApplication): Promise<void> {
    await closeAppBounded(app, appStopTimeout, appTermGraceTimeout, appKillGraceTimeout)
  }

  private currentSandbox(): ScenarioSandbox {
    if (this.sandbox === null) {
      throw new Error('adapter: sandbox not started')
    }

    return this.sandbox
  }

  private fakeOrigin(): string {
    return this.currentSandbox().fake.origin
  }

  private currentWorkspace(): FixtureWorkspace {
    return this.currentSandbox().workspace
  }

  private currentPage(): Page {
    if (this.page === null) {
      throw new Error('adapter: app not launched')
    }

    return this.page
  }

  private currentApp(): ElectronApplication {
    if (this.app === null) {
      throw new Error('adapter: app not launched')
    }

    return this.app
  }

  private resolved(text: string): string {
    return withFakeOrigin(resolveText(this.binding, text), this.fakeOrigin())
  }

  async launch(fresh: boolean): Promise<void> {
    if (this.stopped) {
      throw new Error(`adapter: ${this.scenario.id} launched after stop`)
    }

    if (!fresh && this.app !== null) {
      return
    }
    await this.closeApp()
    const sandbox: ScenarioSandbox = this.currentSandbox()

    if (fresh) {
      sandbox.freshDataDir()
    }
    const launched: LaunchedElectron = await launchElectron(
      this.rootDir,
      sandbox.dataDir,
      sandbox.fake.origin,
    )

    if (this.stopped) {
      await this.closeElectron(launched.app)

      throw new Error(`adapter: ${this.scenario.id} launched during stop`)
    }

    this.app = launched.app
    this.page = launched.page

    if (this.scenario.routes.length > 0) {
      await updateSettings(this.currentPage(), {
        providers: {
          libretranslate: {
            endpoint: sandbox.fake.origin,
          },
        },
      })
    }
  }

  async restart(): Promise<void> {
    await this.closeApp()
    await this.launch(false)
  }

  async configureProvider(payload: Record<string, unknown>): Promise<void> {
    await updateSettings(
      this.currentPage(),
      rewriteProviderPayload(payload, this.fakeOrigin()),
    )
  }

  async switchProvider(id: string): Promise<void> {
    const result: { error?: string | null } = await switchProviderApi(this.currentPage(), id)

    if (typeof result.error === 'string' && result.error.length > 0) {
      throw new Error(`provider:switch ${id} reported: ${result.error}`)
    }
  }

  async typeText(into: StepTarget, text: string): Promise<void> {
    const control: Locator = targetLocator(
      this.currentPage(),
      this.binding,
      this.fakeOrigin(),
      into,
    )

    await control.first().fill(this.resolved(text), {
      timeout: actionTimeout,
    })
  }

  async press(target: StepTarget): Promise<void> {
    const control: Locator = targetLocator(
      this.currentPage(),
      this.binding,
      this.fakeOrigin(),
      target,
    )

    await control.first().click({
      timeout: actionTimeout,
    })
  }

  async pressKey(key: string, modifiers: string[]): Promise<void> {
    await this.currentPage().keyboard.press(keyCombination(key, modifiers))
  }

  async selectOption(target: StepTarget, option: string): Promise<void> {
    const control: Locator = targetLocator(
      this.currentPage(),
      this.binding,
      this.fakeOrigin(),
      target,
    ).first()

    await openAndPick(this.currentPage(), control, this.resolved(option))
  }

  async clipboardSet(text: string): Promise<void> {
    await writeClipboard(this.currentApp(), this.resolved(text))
  }

  async pickFile(fixture: string): Promise<void> {
    const filePath: string = this.currentWorkspace().prepare(fixture)

    await stubOpenDialog(this.currentApp(), filePath)
    await clickFilePicker(this.currentPage())
  }

  async waitFor(wait: WaitSpec): Promise<void> {
    await waitForSpec(this.currentPage(), this.binding, this.fakeOrigin(), wait)
  }

  async expectText(target: StepTarget | null, text: string): Promise<void> {
    await expectTextAt(this.currentPage(), this.binding, this.fakeOrigin(), target, text)
  }

  async expectValue(target: StepTarget, value: string): Promise<void> {
    await expectValueOf(this.currentPage(), this.binding, this.fakeOrigin(), target, value)
  }

  async expectEnabled(target: StepTarget, enabled: boolean, reason: string): Promise<void> {
    await expectEnabledState(
      this.currentPage(),
      this.binding,
      this.fakeOrigin(),
      target,
      enabled,
      reason,
    )
  }

  async expectAbsent(target: StepTarget): Promise<void> {
    await expectAbsentTarget(this.currentPage(), this.binding, this.fakeOrigin(), target)
  }

  async expectHistoryRows(count: number): Promise<void> {
    await expectHistoryRowCount(this.currentPage(), this.binding, this.fakeOrigin(), count)
  }

  async debugDump(): Promise<string> {
    if (this.page === null) {
      return 'no live window'
    }
    const rows: string = await readHistorySummary(this.currentPage())
    const text: string = await this.page.locator('body').innerText()
      .then((value: string): string => value.replace(/\s+/gu, ' ').slice(0, 1200))
      .catch((err: unknown): string => `body read failed: ${String(err)}`)

    return `rows=${rows} body=${text}`
  }

  async expectFileExists(name: string): Promise<void> {
    await expectFileAt(this.currentWorkspace().directory, name)
  }
}
