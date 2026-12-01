import { messageOf } from './errors'
import type {
  Scenario, ScenarioStep, StepTarget, WaitSpec,
} from './loader'
import {
  deadline, stepDeadlineTimeout,
} from './timeouts'

export interface AppAdapter {
  start: () => Promise<void>
  stop: () => Promise<void>
  launch: (fresh: boolean) => Promise<void>
  restart: () => Promise<void>
  configureProvider: (payload: Record<string, unknown>) => Promise<void>
  switchProvider: (id: string) => Promise<void>
  typeText: (into: StepTarget, text: string) => Promise<void>
  press: (target: StepTarget) => Promise<void>
  pressKey: (key: string, modifiers: string[]) => Promise<void>
  selectOption: (target: StepTarget, option: string) => Promise<void>
  clipboardSet: (text: string) => Promise<void>
  pickFile: (fixture: string) => Promise<void>
  waitFor: (wait: WaitSpec) => Promise<void>
  expectText: (target: StepTarget | null, text: string) => Promise<void>
  expectValue: (target: StepTarget, value: string) => Promise<void>
  expectEnabled: (target: StepTarget, enabled: boolean, reason: string) => Promise<void>
  expectAbsent: (target: StepTarget) => Promise<void>
  expectHistoryRows: (count: number) => Promise<void>
  expectFileExists: (name: string) => Promise<void>
}

export class ScenarioStepError extends Error {
  readonly scenarioId: string
  readonly stepIndex: number
  readonly verb: string

  constructor(scenarioId: string, stepIndex: number, verb: string, reason: string) {
    super(`${scenarioId} step ${String(stepIndex)} (${verb}) failed: ${reason}`)
    this.scenarioId = scenarioId
    this.stepIndex = stepIndex
    this.verb = verb
  }
}

async function runStep(adapter: AppAdapter, step: ScenarioStep): Promise<void> {
  switch (step.do) {
    case 'launch':
      await adapter.launch(step.fresh)

      return
    case 'restart':
      await adapter.restart()

      return
    case 'configure-provider':
      await adapter.configureProvider(step.payload)

      return
    case 'switch-provider':
      await adapter.switchProvider(step.id)

      return
    case 'type':
      await adapter.typeText(step.into, step.text)

      return
    case 'press':
      await adapter.press(step.target)

      return
    case 'press-key':
      await adapter.pressKey(step.key, step.modifiers)

      return
    case 'select':
      await adapter.selectOption(step.target, step.option)

      return
    case 'clipboard-set':
      await adapter.clipboardSet(step.text)

      return
    case 'pick-file':
      await adapter.pickFile(step.fixture)

      return
    case 'wait-for':
      await adapter.waitFor(step.wait)

      return
    case 'expect-text':
      await adapter.expectText(step.target, step.text)

      return
    case 'expect-value':
      await adapter.expectValue(step.target, step.value)

      return
    case 'expect-enabled':
      await adapter.expectEnabled(step.target, step.enabled, step.reason)

      return
    case 'expect-absent':
      await adapter.expectAbsent(step.target)

      return
    case 'expect-history-rows':
      await adapter.expectHistoryRows(step.count)

      return
    default:
      await adapter.expectFileExists(step.name)
  }
}

export async function runScenario(scenario: Scenario, adapter: AppAdapter): Promise<void> {
  const steps: readonly ScenarioStep[] = scenario.steps

  for (let index = 0; index < steps.length; index += 1) {
    const step: ScenarioStep = steps[index] as ScenarioStep

    try {
      await deadline(
        stepDeadlineTimeout,
        runStep(adapter, step),
        `${scenario.id} step ${String(index)} (${step.do})`,
      )
    } catch (err: unknown) {
      throw new ScenarioStepError(scenario.id, index, step.do, messageOf(err))
    }
  }
}
