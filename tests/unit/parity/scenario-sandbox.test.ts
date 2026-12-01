import { existsSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  describe, expect, it,
} from 'vitest'
import {
  assembleSandboxArtifacts, ScenarioSandbox,
} from '@tests/parity/scenario-runner/scenario-sandbox.ts'
import type {
  ProviderHandle,
} from '@tests/parity/scenario-runner/scenario-sandbox.ts'
import type {
  FixtureWorkspace,
} from '@tests/parity/scenario-runner/fixture-workspace.ts'

const rootDir: string = resolve(fileURLToPath(new URL('../../../', import.meta.url)))

class FakeHandle implements ProviderHandle {
  readonly origin: string = 'http://127.0.0.1:1'
  stops: number = 0

  async stop(): Promise<void> {
    this.stops += 1
  }
}

class BrokenHandle implements ProviderHandle {
  readonly origin: string = 'http://127.0.0.1:1'
  stops: number = 0

  async stop(): Promise<void> {
    this.stops += 1

    throw new Error('provider refused to stop')
  }
}

describe('scenario sandbox creation', () => {
  it('stops the fake provider when sandbox assembly fails', async () => {
    const handle: FakeHandle = new FakeHandle()

    await expect(ScenarioSandbox.create(
      'bad/id',
      [],
      rootDir,
      async (): Promise<ProviderHandle> => handle,
    )).rejects.toThrow(/ENOENT/)

    expect(handle.stops).toBe(1)
  })

  it('returns a ready sandbox and dispose stops the provider', async () => {
    const handle: FakeHandle = new FakeHandle()

    const sandbox: ScenarioSandbox = await ScenarioSandbox.create(
      'unit-01',
      [],
      rootDir,
      async (): Promise<ProviderHandle> => handle,
    )

    expect(handle.stops).toBe(0)
    expect(existsSync(sandbox.dataDir)).toBe(true)

    await sandbox.dispose()

    expect(handle.stops).toBe(1)
    expect(existsSync(sandbox.dataDir)).toBe(false)
  })

  it('removes workspace and data dir when the finish step fails', () => {
    let workspaceDir: string = ''
    let dataDir: string = ''

    expect(() => assembleSandboxArtifacts(
      'unit-02',
      rootDir,
      (
        workspace: FixtureWorkspace,
        dir: string,
      ): ScenarioSandbox => {
        workspaceDir = workspace.directory
        dataDir = dir

        throw new Error('finish refused')
      },
    )).toThrow('finish refused')

    expect(existsSync(workspaceDir)).toBe(false)
    expect(existsSync(dataDir)).toBe(false)
  })

  it('reports failure even when stopping the provider also fails', async () => {
    const handle: BrokenHandle = new BrokenHandle()

    await expect(ScenarioSandbox.create(
      'bad/id',
      [],
      rootDir,
      async (): Promise<ProviderHandle> => handle,
    )).rejects.toThrow(/ENOENT/)

    expect(handle.stops).toBe(1)
  })
})
