import {
  mkdirSync, writeFileSync,
} from 'node:fs'
import {
  dirname, join,
} from 'node:path'

export type ScenarioStatus = 'pass' | 'fail' | 'skip'

export interface ScenarioResult {
  scenario: string
  app: 'electron'
  status: ScenarioStatus
  step: number | null
  reason: string | null
}

export function runIdFromEnv(envValue: string | undefined, timestamp: number): string {
  if (envValue !== undefined && envValue.length > 0) {
    return envValue
  }

  return new Date(timestamp).toISOString().slice(0, 19).replaceAll(':', '-')
}

export function resultsFilePath(rootDir: string, runId: string): string {
  return join(rootDir, 'tests/parity/results', runId, 'electron.json')
}

export function writeResults(filePath: string, results: readonly ScenarioResult[]): void {
  mkdirSync(dirname(filePath), {
    recursive: true,
  })
  writeFileSync(filePath, `${JSON.stringify(results, null, 2)}\n`, 'utf8')
}

export function summarize(results: readonly ScenarioResult[]): string {
  const pass: number = results.filter((entry: ScenarioResult): boolean => entry.status === 'pass').length
  const fail: number = results.filter((entry: ScenarioResult): boolean => entry.status === 'fail').length
  const skip: number = results.filter((entry: ScenarioResult): boolean => entry.status === 'skip').length

  return `scenarios=${String(results.length)} pass=${String(pass)} fail=${String(fail)} skip=${String(skip)}`
}
