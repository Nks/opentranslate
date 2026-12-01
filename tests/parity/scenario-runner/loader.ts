import { ScenarioLoadError } from './scenario-contract'
import type {
  FakeRoute, Scenario, ScenarioStep,
} from './scenario-contract'
import {
  checkKeys, parseRoute, parseStep, recordOf, stringOf, stringArrayOf,
} from './step-parser'

export { ScenarioLoadError } from './scenario-contract'
export type {
  FakeRoute, Scenario, ScenarioStep, StepTarget, WaitSpec,
} from './scenario-contract'

const scenarioFields: readonly string[] = [
  'id', 'title', 'spec', 'sources', 'tags', 'fake_provider', 'steps',
]
const scenarioRequired: readonly string[] = [
  'id', 'title', 'spec', 'sources', 'tags', 'steps',
]

function fail(message: string): never {
  throw new ScenarioLoadError(message)
}

function parseScenario(value: unknown, where: string): Scenario {
  const record = recordOf(value, where)
  checkKeys(record, scenarioFields, where)

  for (const key of scenarioRequired) {
    if (!(key in record)) {
      fail(`${where}: "${key}" is required`)
    }
  }

  const fakeProvider: Record<string, unknown> | null = record.fake_provider === undefined
    ? null
    : recordOf(record.fake_provider, `${where}.fake_provider`)
  const stepsValue: unknown = record.steps

  if (!Array.isArray(stepsValue) || stepsValue.length === 0) {
    fail(`${where}.steps must be a non-empty array`)
  }

  let routes: unknown[] = []

  if (fakeProvider !== null) {
    checkKeys(fakeProvider, ['routes'], `${where}.fake_provider`)

    if (!Array.isArray(fakeProvider.routes)) {
      fail(`${where}.fake_provider.routes must be an array`)
    }
    routes = fakeProvider.routes
  }

  return {
    id: stringOf(record.id, `${where}.id`),
    title: stringOf(record.title, `${where}.title`),
    spec: stringOf(record.spec, `${where}.spec`),
    sources: stringArrayOf(record.sources, `${where}.sources`),
    tags: stringArrayOf(record.tags, `${where}.tags`),
    routes: routes.map((route: unknown, index: number): FakeRoute => parseRoute(
      route,
      `${where}.route ${String(index)}`,
    )),
    steps: stepsValue.map((step: unknown, index: number): ScenarioStep => parseStep(step, index)),
  }
}

export function parseScenarios(jsonText: string, sourceName: string): Scenario[] {
  let parsed: unknown

  try {
    parsed = JSON.parse(jsonText)
  } catch (err: unknown) {
    fail(`${sourceName} is not valid JSON: ${String(err)}`)
  }

  if (!Array.isArray(parsed)) {
    fail(`${sourceName} must be an array of scenarios`)
  }

  return parsed.map((entry: unknown, index: number): Scenario => parseScenario(
    entry,
    `${sourceName}[${String(index)}]`,
  ))
}
