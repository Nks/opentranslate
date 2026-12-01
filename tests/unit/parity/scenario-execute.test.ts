import {
  describe, expect, it,
} from 'vitest'
import { parseScenarios } from '@tests/parity/scenario-runner/loader.ts'
import type {
  Scenario, StepTarget, WaitSpec,
} from '@tests/parity/scenario-runner/loader.ts'
import { executeScenario } from '@tests/parity/scenario-runner/scenario-execute.ts'
import type {
  ScenarioLifecycle,
} from '@tests/parity/scenario-runner/scenario-execute.ts'
import type {
  ScenarioResult,
} from '@tests/parity/scenario-runner/results.ts'

const target: StepTarget = {
  role: 'button',
  name: 'Go',
}

function sleep(ms: number): Promise<void> {
  return new Promise<void>((done: () => void): void => {
    setTimeout(done, ms)
  })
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

class FakeLifecycle implements ScenarioLifecycle {
  readonly calls: string[] = []
  readonly reports: string[] = []
  failOn: string | null = null
  hangOn: string | null = null
  dumpFails: boolean = false
  dumpText: string = 'dumped'

  async start(): Promise<void> {
    await this.track('start', null)
  }

  async stop(): Promise<void> {
    this.calls.push('stop')

    if (this.failOn === 'stop') {
      throw new Error('stop refused')
    }
  }

  private async track(name: string, detail?: unknown): Promise<void> {
    if (this.hangOn === name) {
      this.calls.push(`${name}:hang`)
      await sleep(300)
      this.calls.push(`${name}:late`)

      return
    }

    if (this.failOn === name) {
      throw new Error(`boom in ${name}`)
    }

    this.calls.push(`${name}:${String(detail)}`)
  }

  async launch(fresh: boolean): Promise<void> {
    await this.track('launch', fresh)
  }

  async restart(): Promise<void> {
    await this.track('restart')
  }

  async configureProvider(payload: Record<string, unknown>): Promise<void> {
    await this.track('configure-provider', payload)
  }

  async switchProvider(id: string): Promise<void> {
    await this.track('switch-provider', id)
  }

  async typeText(into: StepTarget, text: string): Promise<void> {
    await this.track('type', [into, text])
  }

  async press(pressed: StepTarget): Promise<void> {
    await this.track('press', pressed)
  }

  async pressKey(key: string, modifiers: string[]): Promise<void> {
    await this.track('press-key', [key, modifiers])
  }

  async selectOption(selected: StepTarget, option: string): Promise<void> {
    await this.track('select', [selected, option])
  }

  async clipboardSet(text: string): Promise<void> {
    await this.track('clipboard-set', text)
  }

  async pickFile(fixture: string): Promise<void> {
    await this.track('pick-file', fixture)
  }

  async waitFor(wait: WaitSpec): Promise<void> {
    await this.track('wait-for', wait)
  }

  async expectText(expectedTarget: StepTarget | null, text: string): Promise<void> {
    await this.track('expect-text', [expectedTarget, text])
  }

  async expectValue(valueTarget: StepTarget, value: string): Promise<void> {
    await this.track('expect-value', [valueTarget, value])
  }

  async expectEnabled(enabledTarget: StepTarget, enabled: boolean, reason: string): Promise<void> {
    await this.track('expect-enabled', [enabledTarget, enabled, reason])
  }

  async expectAbsent(absentTarget: StepTarget): Promise<void> {
    await this.track('expect-absent', absentTarget)
  }

  async expectHistoryRows(count: number): Promise<void> {
    await this.track('expect-history-rows', count)
  }

  async expectFileExists(name: string): Promise<void> {
    await this.track('expect-file-exists', name)
  }

  async debugDump(): Promise<string> {
    if (this.dumpFails) {
      throw new Error('dump exploded')
    }

    return this.dumpText
  }
}

describe('scenario execution', () => {
  it('stops the lifecycle on a passing scenario and skips the dump', async () => {
    const lifecycle: FakeLifecycle = new FakeLifecycle()

    const result: ScenarioResult = await executeScenario(
      singleScenario([{ do: 'restart' }]),
      lifecycle,
      5_000,
      (line: string): void => {
        lifecycle.reports.push(line)
      },
    )

    expect(result.status).toBe('pass')
    expect(result.step).toBeNull()
    expect(lifecycle.calls).toEqual(['start:null', 'restart:undefined', 'stop'])
    expect(lifecycle.reports).toEqual([])
  })

  it('records the failing step and still stops when the dump succeeds', async () => {
    const lifecycle: FakeLifecycle = new FakeLifecycle()

    lifecycle.failOn = 'restart'

    const result: ScenarioResult = await executeScenario(
      singleScenario([
        {
          do: 'launch',
          fresh: true,
        },
        { do: 'restart' },
      ]),
      lifecycle,
      5_000,
      (line: string): void => {
        lifecycle.reports.push(line)
      },
    )

    expect(result.status).toBe('fail')
    expect(result.step).toBe(1)
    expect(result.reason).toContain('boom in restart')
    expect(lifecycle.calls).toEqual(['start:null', 'launch:true', 'stop'])
    expect(lifecycle.reports[0]).toContain('test-01 debug: dumped')
  })

  it('runs the stop even when the debug dump throws', async () => {
    const lifecycle: FakeLifecycle = new FakeLifecycle()

    lifecycle.failOn = 'restart'
    lifecycle.dumpFails = true

    const result: ScenarioResult = await executeScenario(
      singleScenario([{ do: 'restart' }]),
      lifecycle,
      5_000,
      (line: string): void => {
        lifecycle.reports.push(line)
      },
    )

    expect(result.status).toBe('fail')
    expect(result.reason).toContain('boom in restart')
    expect(lifecycle.reports[0]).toContain('debug dump failed: dump exploded')
    expect(lifecycle.calls).toContain('stop')
  })

  it('reports a stop failure without changing the recorded outcome', async () => {
    const lifecycle: FakeLifecycle = new FakeLifecycle()

    lifecycle.failOn = 'stop'

    const result: ScenarioResult = await executeScenario(
      singleScenario([{ do: 'restart' }]),
      lifecycle,
      5_000,
      (line: string): void => {
        lifecycle.reports.push(line)
      },
    )

    expect(result.status).toBe('pass')
    expect(lifecycle.reports).toEqual(['test-01 app stop failed: stop refused'])
  })

  it('fails the scenario when it blows its budget and still stops', async () => {
    const lifecycle: FakeLifecycle = new FakeLifecycle()

    lifecycle.hangOn = 'press'

    const result: ScenarioResult = await executeScenario(
      singleScenario([
        {
          do: 'press',
          target,
        },
      ]),
      lifecycle,
      100,
      (line: string): void => {
        lifecycle.reports.push(line)
      },
    )

    expect(result.status).toBe('fail')
    expect(result.step).toBeNull()
    expect(result.reason).toContain('test-01 scenario: timed out after 100ms')
    expect(lifecycle.calls).toContain('press:hang')
    expect(lifecycle.calls).toContain('stop')
  })
})
