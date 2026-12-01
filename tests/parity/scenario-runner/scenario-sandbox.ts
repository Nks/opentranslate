import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import {
  join,
  resolve,
} from 'node:path'
import { guardCleanup } from './cleanup-guard'
import { FakeProvider } from './fake-provider'
import { createFixtureWorkspace } from './fixture-workspace'
import type {
  FixtureWorkspace,
} from './fixture-workspace'
import type {
  FakeRoute,
} from './loader'
import { providerStopTimeout } from './timeouts'

export interface ProviderHandle {
  origin: string
  stop: () => Promise<void>
}

export function assembleSandboxArtifacts<T>(
  scenarioId: string,
  rootDir: string,
  finish: (workspace: FixtureWorkspace, dataDir: string) => T,
): T {
  const workspace: FixtureWorkspace = createFixtureWorkspace(
    resolve(rootDir, 'tests/parity/scenario-runner/fixtures'),
    scenarioId,
  )
  let dataDir: string = ''

  try {
    dataDir = mkdtempSync(join(tmpdir(), `translator-rn-scenel-${scenarioId}-`))

    return finish(workspace, dataDir)
  } catch (err: unknown) {
    workspace.dispose()

    if (dataDir.length > 0 && existsSync(dataDir)) {
      rmSync(dataDir, {
        recursive: true,
        force: true,
      })
    }

    throw err
  }
}

export class ScenarioSandbox {
  readonly fake: ProviderHandle
  readonly workspace: FixtureWorkspace
  readonly dataDir: string

  private constructor(fake: ProviderHandle, workspace: FixtureWorkspace, dataDir: string) {
    this.fake = fake
    this.workspace = workspace
    this.dataDir = dataDir
  }

  static async create(
    scenarioId: string,
    routes: FakeRoute[],
    rootDir: string,
    startFake: () => Promise<ProviderHandle> = (): Promise<ProviderHandle> => FakeProvider.start(
      routes,
      resolve(rootDir, 'tests/parity/fake-provider/server.ts'),
    ),
  ): Promise<ScenarioSandbox> {
    const fake: ProviderHandle = await startFake()

    return guardCleanup(
      `sandbox ${scenarioId}`,
      {
        close: async (): Promise<void> => {
          await fake.stop()
        },
      },
      providerStopTimeout,
      async (): Promise<ScenarioSandbox> => assembleSandboxArtifacts(
        scenarioId,
        rootDir,
        (
          workspace: FixtureWorkspace,
          dataDir: string,
        ): ScenarioSandbox => new ScenarioSandbox(fake, workspace, dataDir),
      ),
    )
  }

  freshDataDir(): void {
    if (existsSync(this.dataDir)) {
      rmSync(this.dataDir, {
        recursive: true,
        force: true,
      })
    }

    mkdirSync(this.dataDir, {
      recursive: true,
    })
  }

  async dispose(): Promise<void> {
    await this.fake.stop()
    this.workspace.dispose()

    if (existsSync(this.dataDir)) {
      rmSync(this.dataDir, {
        recursive: true,
        force: true,
      })
    }
  }
}
