import {
  describe, expect, it,
} from 'vitest'
import { parseScenarios } from '@tests/parity/scenario-runner/loader.ts'
import type {
  Scenario, StepTarget, WaitSpec,
} from '@tests/parity/scenario-runner/loader.ts'
import {
  runScenario, ScenarioStepError,
} from '@tests/parity/scenario-runner/verbs.ts'
import type {
  AppAdapter,
} from '@tests/parity/scenario-runner/verbs.ts'

const target: StepTarget = {
  role: 'button',
  name: 'Swap languages',
}

class RecordingAdapter implements AppAdapter {
  readonly calls: string[] = []
  failOnCall: string | null = null

  async start(): Promise<void> {
    this.calls.push('start')
  }

  async stop(): Promise<void> {
    this.calls.push('stop')
  }

  private async record(name: string, detail: unknown): Promise<void> {
    if (this.failOnCall === name) {
      throw new Error(`boom in ${name}`)
    }

    this.calls.push(`${name}:${JSON.stringify(detail)}`)
  }

  launch(fresh: boolean): Promise<void> {
    return this.record('launch', fresh)
  }

  restart(): Promise<void> {
    return this.record('restart', null)
  }

  configureProvider(payload: Record<string, unknown>): Promise<void> {
    return this.record('configure-provider', payload)
  }

  switchProvider(id: string): Promise<void> {
    return this.record('switch-provider', id)
  }

  typeText(into: StepTarget, text: string): Promise<void> {
    return this.record('type', [into, text])
  }

  press(pressed: StepTarget): Promise<void> {
    return this.record('press', pressed)
  }

  pressKey(key: string, modifiers: string[]): Promise<void> {
    return this.record('press-key', [key, modifiers])
  }

  selectOption(selected: StepTarget, option: string): Promise<void> {
    return this.record('select', [selected, option])
  }

  clipboardSet(text: string): Promise<void> {
    return this.record('clipboard-set', text)
  }

  pickFile(fixture: string): Promise<void> {
    return this.record('pick-file', fixture)
  }

  waitFor(wait: WaitSpec): Promise<void> {
    return this.record('wait-for', wait)
  }

  expectText(expectedTarget: StepTarget | null, text: string): Promise<void> {
    return this.record('expect-text', [expectedTarget, text])
  }

  expectValue(valueTarget: StepTarget, value: string): Promise<void> {
    return this.record('expect-value', [valueTarget, value])
  }

  expectEnabled(enabledTarget: StepTarget, enabled: boolean, reason: string): Promise<void> {
    return this.record('expect-enabled', [enabledTarget, enabled, reason])
  }

  expectAbsent(absentTarget: StepTarget): Promise<void> {
    return this.record('expect-absent', absentTarget)
  }

  expectHistoryRows(count: number): Promise<void> {
    return this.record('expect-history-rows', count)
  }

  expectFileExists(name: string): Promise<void> {
    return this.record('expect-file-exists', name)
  }
}

function singleScenario(steps: unknown[]): Scenario {
  const [scenario] = parseScenarios(JSON.stringify([
    {
      id: 'test-01',
      title: 't',
      spec: '1',
      sources: [],
      tags: [],
      steps,
    },
  ]), 'inline')

  if (scenario === undefined) {
    throw new Error('fixture produced no scenario')
  }

  return scenario
}

describe('scenario verb layer', () => {
  it('dispatches every verb in order onto the adapter', async () => {
    const scenario: Scenario = singleScenario([
      {
        do: 'launch',
        fresh: true,
      },
      {
        do: 'configure-provider',
        payload: {
          providers: {
            libretranslate: {
              enabled: true,
            },
          },
        },
      },
      {
        do: 'switch-provider',
        id: 'libretranslate',
      },
      {
        do: 'restart',
      },
      {
        do: 'wait-for',
        target,
      },
      {
        do: 'select',
        target,
        option: 'Spanish',
      },
      {
        do: 'type',
        into: target,
        text: 'Hello',
      },
      {
        do: 'press',
        target,
      },
      {
        do: 'press-key',
        key: 'Escape',
        modifiers: [],
      },
      {
        do: 'clipboard-set',
        text: 'Bonjour',
      },
      {
        do: 'pick-file',
        fixture: 'notes.txt',
      },
      {
        do: 'wait-for',
        text: 'Ready',
      },
      {
        do: 'expect-text',
        target,
        text: 'Copied',
      },
      {
        do: 'expect-text',
        text: 'Ready',
      },
      {
        do: 'expect-value',
        target,
        value: 'Hola',
      },
      {
        do: 'expect-enabled',
        target,
        enabled: false,
        reason: 'nope',
      },
      {
        do: 'expect-absent',
        target,
      },
      {
        do: 'expect-history-rows',
        count: 2,
      },
      {
        do: 'expect-file-exists',
        name: 'notes.ru.translated.txt',
      },
    ])
    const adapter: RecordingAdapter = new RecordingAdapter()
    await runScenario(scenario, adapter)

    expect(adapter.calls).toHaveLength(19)
    expect(adapter.calls[0]).toContain('launch')
    expect(adapter.calls[4]).toContain('"kind":"target"')
    expect(adapter.calls[11]).toContain('"kind":"text"')
    expect(adapter.calls[13]).toContain('null')
    expect(adapter.calls[18]).toContain('notes.ru.translated.txt')
  })

  it('wraps an adapter failure in a ScenarioStepError with step position', async () => {
    const scenario: Scenario = singleScenario([
      {
        do: 'launch',
        fresh: true,
      },
      {
        do: 'restart',
      },
      {
        do: 'press',
        target,
      },
    ])
    const adapter: RecordingAdapter = new RecordingAdapter()
    adapter.failOnCall = 'press'
    let caught: unknown = null

    try {
      await runScenario(scenario, adapter)
    } catch (err: unknown) {
      caught = err
    }

    expect(caught).toBeInstanceOf(ScenarioStepError)

    if (caught instanceof ScenarioStepError) {
      expect(caught.scenarioId).toBe('test-01')
      expect(caught.stepIndex).toBe(2)
      expect(caught.verb).toBe('press')
      expect(caught.message).toContain('boom in press')
    }
  })

  it('does not manage adapter lifecycle', async () => {
    const scenario: Scenario = singleScenario([
      {
        do: 'restart',
      },
    ])
    const adapter: RecordingAdapter = new RecordingAdapter()
    await runScenario(scenario, adapter)

    expect(adapter.calls).toEqual(['restart:null'])
  })
})
