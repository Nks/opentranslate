import {
  test, expect,
} from '@playwright/test'
import {
  readdirSync,
  readFileSync,
} from 'node:fs'
import {
  join,
  resolve,
} from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseScenarios } from './loader'
import type {
  Scenario,
} from './loader'
import { executeScenario } from './scenario-execute'
import { ElectronScenarioAdapter } from './electron-adapter'
import {
  resultsFilePath, runIdFromEnv, summarize, writeResults,
} from './results'
import type {
  ScenarioResult,
} from './results'
import { scenarioTimeout } from './timeouts'

const rootDir: string = resolve(fileURLToPath(new URL('../../../', import.meta.url)))
const scenarioDir: string = join(rootDir, 'tests/parity/scenarios')
const bindingFile: string = join(rootDir, 'tests/parity/scenario-runner/bindings/electron.json')
const envReasonPrefix: string = 'env-reason:'

function loadAllScenarios(): Scenario[] {
  const files: string[] = readdirSync(scenarioDir)
    .filter((name: string): boolean => name.endsWith('.json'))
    .sort()

  return files.flatMap((name: string): Scenario[] => parseScenarios(
    readFileSync(join(scenarioDir, name), 'utf8'),
    name,
  ))
}

function filterScenarios(scenarios: Scenario[]): Scenario[] {
  const include: string | undefined = process.env.SCENARIO_INCLUDE

  if (include === undefined || include.length === 0) {
    return scenarios
  }
  const wanted: string[] = include.split(',')

  return scenarios.filter((entry: Scenario): boolean => wanted.some(
    (pattern: string): boolean => pattern.endsWith('*')
      ? entry.id.startsWith(pattern.slice(0, -1))
      : entry.id === pattern,
  ))
}

function skipReasonOf(scenario: Scenario): string {
  const reasonTag: string | undefined = scenario.tags.find(
    (tag: string): boolean => tag.startsWith(envReasonPrefix),
  )

  return reasonTag === undefined ? 'env-dependent' : reasonTag.slice(envReasonPrefix.length)
}

test('electron scenario matrix', async () => {
  const scenarios: Scenario[] = filterScenarios(loadAllScenarios())
  const bindingJson: string = readFileSync(bindingFile, 'utf8')
  const results: ScenarioResult[] = []

  for (const scenario of scenarios) {
    if (scenario.tags.includes('env-dependent')) {
      const reason: string = skipReasonOf(scenario)

      results.push({
        scenario: scenario.id,
        app: 'electron',
        status: 'skip',
        step: null,
        reason,
      })
      process.stdout.write(`${scenario.id}: skip (${reason})\n`)

      continue
    }
    const adapter: ElectronScenarioAdapter = new ElectronScenarioAdapter(
      scenario,
      rootDir,
      bindingJson,
    )
    const result: ScenarioResult = await executeScenario(
      scenario,
      adapter,
      scenarioTimeout,
      (line: string): void => {
        process.stderr.write(`${line}\n`)
      },
    )

    results.push(result)
    process.stdout.write(`${scenario.id}: ${result.status}${result.reason === null ? '' : ` (${result.reason})`}\n`)
  }

  const resultsPath: string = process.env.SCENARIO_RESULTS_FILE ??
    resultsFilePath(rootDir, runIdFromEnv(process.env.SCENARIO_RUN_ID, Date.now()))

  writeResults(resultsPath, results)
  process.stdout.write(`${summarize(results)}\n`)
  const failed: ScenarioResult[] = results.filter(
    (entry: ScenarioResult): boolean => entry.status === 'fail',
  )

  expect(
    failed.map((entry: ScenarioResult): string => entry.scenario),
    'scenario failures',
  ).toHaveLength(0)
})
