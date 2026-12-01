import {
  cpSync, existsSync, mkdirSync, mkdtempSync, rmSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

export interface FixtureWorkspace {
  directory: string
  prepare: (fixture: string) => string
  dispose: () => void
}

export function createFixtureWorkspace(
  sourceDirectory: string,
  scenarioId: string,
): FixtureWorkspace {
  const directory: string = mkdtempSync(
    join(tmpdir(), `translator-rn-scenel-${scenarioId}-`),
  )

  function prepare(fixture: string): string {
    const target: string = join(directory, fixture)

    if (existsSync(target)) {
      return target
    }
    const source: string = join(sourceDirectory, fixture)

    if (existsSync(source)) {
      cpSync(source, target, {
        recursive: true,
      })
    }

    return target
  }

  function dispose(): void {
    if (existsSync(directory)) {
      rmSync(directory, {
        recursive: true,
        force: true,
      })
    }
  }

  mkdirSync(directory, {
    recursive: true,
  })

  return {
    directory,
    prepare,
    dispose,
  }
}
