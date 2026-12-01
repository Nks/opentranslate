import {
  readFileSync,
} from 'node:fs'
import { fileURLToPath } from 'node:url'
import {
  describe, expect, it,
} from 'vitest'
import {
  parseScenarios, ScenarioLoadError,
} from '@tests/parity/scenario-runner/loader.ts'
import type {
  Scenario,
} from '@tests/parity/scenario-runner/loader.ts'

const scenarioFiles: string[] = [
  'documents.json', 'history.json', 'main.json',
  'quick-translate.json', 'settings.json', 'window.json',
]

function scenarioDirectory(): string {
  return fileURLToPath(new URL('../../parity/scenarios/', import.meta.url))
}

function loadAll(): Scenario[] {
  return scenarioFiles.flatMap((name: string): Scenario[] => parseScenarios(
    readFileSync(`${scenarioDirectory()}${name}`, 'utf8'),
    name,
  ))
}

function withSteps(steps: unknown[]): string {
  return JSON.stringify([
    {
      id: 'test-01',
      title: 'test',
      spec: '1',
      sources: [],
      tags: [],
      steps,
    },
  ])
}

describe('scenario loader', () => {
  it('loads every scenario from the shipped list', () => {
    const scenarios: Scenario[] = loadAll()

    expect(scenarios).toHaveLength(126)
    expect(new Set(scenarios.map((entry: Scenario): string => entry.id)).size).toBe(126)
  })

  it('keeps env-dependent tagging limited to the tagged files', () => {
    const tagged: string[] = loadAll()
      .filter((entry: Scenario): boolean => entry.tags.includes('env-dependent'))
      .map((entry: Scenario): string => entry.id)

    expect(tagged).toHaveLength(33)
    expect(tagged).toContain('settings-19')
    expect(tagged).toContain('settings-13b')
  })

  it('accepts only the fake origin token in scenario text', () => {
    for (const name of scenarioFiles) {
      const text: string = readFileSync(`${scenarioDirectory()}${name}`, 'utf8')

      expect(text, name).not.toContain('<origin>')
    }

    const documents: string = readFileSync(`${scenarioDirectory()}documents.json`, 'utf8')

    expect(documents).toContain('<fake>')
  })

  it('rejects an unknown verb', () => {
    expect(() => parseScenarios(withSteps([{
      do: 'frobnicate',
    }]), 'inline')).toThrowError(ScenarioLoadError)
    expect(() => parseScenarios(withSteps([{
      do: 'frobnicate',
    }]), 'inline')).toThrow(/unknown verb/)
  })

  it('rejects an unknown field on a step', () => {
    expect(() => parseScenarios(withSteps([{
      do: 'restart',
      quickly: true,
    }]), 'inline')).toThrow(/unknown field/)
  })

  it('rejects a launch step without fresh', () => {
    expect(() => parseScenarios(withSteps([{
      do: 'launch',
    }]), 'inline')).toThrow(/launch.fresh/)
  })

  it('rejects a wait-for with neither or both of target and text', () => {
    expect(() => parseScenarios(withSteps([{
      do: 'wait-for',
    }]), 'inline')).toThrow(/exactly one/)
    expect(() => parseScenarios(withSteps([{
      do: 'wait-for',
      text: 'a',
      target: {
        role: 'button',
        name: 'b',
      },
    }]), 'inline')).toThrow(/exactly one/)
  })

  it('rejects malformed targets and roles', () => {
    expect(() => parseScenarios(withSteps([{
      do: 'press',
      target: {
        role: 'button',
      },
    }]), 'inline')).toThrow(/role and name/)
    expect(() => parseScenarios(withSteps([{
      do: 'press',
      target: {
        role: 'button',
        name: 'ok',
        extra: 1,
      },
    }]), 'inline')).toThrow(/unknown field/)
  })

  it('defaults expect-enabled reason to empty and validates it', () => {
    const [scenario] = parseScenarios(withSteps([{
      do: 'expect-enabled',
      target: {
        role: 'button',
        name: 'Swap languages',
      },
      enabled: false,
    }]), 'inline')
    const step = scenario?.steps[0]

    expect(step?.do === 'expect-enabled' ? step.reason : null).toBe('')
    expect(() => parseScenarios(withSteps([{
      do: 'expect-enabled',
      target: {
        role: 'button',
        name: 'x',
      },
      enabled: 'false',
    }]), 'inline')).toThrow(/must be a boolean/)
  })

  it('validates fake provider routes', () => {
    expect(() => parseScenarios(JSON.stringify([
      {
        id: 'test-01',
        title: 't',
        spec: '1',
        sources: [],
        tags: [],
        fake_provider: {
          routes: [
            {
              match: 'GETx/y',
              status: 200,
              headers: {},
              body: {},
            },
          ],
        },
        steps: [
          {
            do: 'launch',
            fresh: true,
          },
        ],
      },
    ]), 'inline')).toThrow(/METHOD \/path/)
    expect(() => parseScenarios(JSON.stringify([
      {
        id: 'test-01',
        title: 't',
        spec: '1',
        sources: [],
        tags: [],
        fake_provider: {
          routes: [
            {
              match: 'GET /x',
              status: 200,
              headers: {},
            },
          ],
        },
        steps: [
          {
            do: 'launch',
            fresh: true,
          },
        ],
      },
    ]), 'inline')).toThrow(/body is required/)
  })

  it('rejects a non-array root and an empty steps list', () => {
    expect(() => parseScenarios('{"id":"x"}', 'inline')).toThrow(/must be an array/)
    expect(() => parseScenarios(withSteps([]), 'inline')).toThrow(/non-empty/)
  })
})
