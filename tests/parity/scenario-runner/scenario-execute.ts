import { messageOf } from './errors'
import type {
  Scenario,
} from './loader'
import type {
  ScenarioResult,
} from './results'
import {
  debugDumpTimeout, deadline,
} from './timeouts'
import {
  runScenario, ScenarioStepError,
} from './verbs'
import type {
  AppAdapter,
} from './verbs'

export interface ScenarioLifecycle extends AppAdapter {
  debugDump: () => Promise<string>
}

export async function executeScenario(
  scenario: Scenario,
  lifecycle: ScenarioLifecycle,
  budgetMs: number,
  report: (line: string) => void,
): Promise<ScenarioResult> {
  let result: ScenarioResult = {
    scenario: scenario.id,
    app: 'electron',
    status: 'pass',
    step: null,
    reason: null,
  }

  try {
    try {
      await lifecycle.start()
      await deadline(budgetMs, runScenario(scenario, lifecycle), `${scenario.id} scenario`)
    } catch (err: unknown) {
      result = {
        scenario: scenario.id,
        app: 'electron',
        status: 'fail',
        step: err instanceof ScenarioStepError ? err.stepIndex : null,
        reason: messageOf(err),
      }

      try {
        const dump: string = await deadline(
          debugDumpTimeout,
          lifecycle.debugDump(),
          `${scenario.id} debug dump`,
        )

        report(`${scenario.id} debug: ${dump}`)
      } catch (dumpErr: unknown) {
        report(`${scenario.id} debug dump failed: ${messageOf(dumpErr)}`)
      }
    }
  } finally {
    try {
      await lifecycle.stop()
    } catch (stopErr: unknown) {
      report(`${scenario.id} app stop failed: ${messageOf(stopErr)}`)
    }
  }

  return result
}
