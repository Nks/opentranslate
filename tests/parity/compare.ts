import { exitCodes } from '@tests/parity/compare/cli-args'
import type { CliOptions } from '@tests/parity/compare/cli-args'
import { parseCliArgs } from '@tests/parity/compare/cli-args'
import type { CompareFailure } from '@tests/parity/compare/evaluate'
import { runCompare } from '@tests/parity/compare/runner'
import type { CompareRun } from '@tests/parity/compare/runner'

function writeLine(text: string): void {
  process.stdout.write(`${text}\n`)
}

function writeFailure(failure: CompareFailure): void {
  writeLine(`  line ${String(failure.lineIndex)} id ${String(failure.requestId)}` +
    ` pointers ${failure.pointers.join(', ')}`)

  if (failure.oracleLine !== null) {
    writeLine(`    oracle ${failure.oracleLine}`)
  }

  if (failure.rustLine !== null) {
    writeLine(`    rust   ${failure.rustLine}`)
  }
}

async function main(): Promise<number> {
  const options: CliOptions | string = parseCliArgs(process.argv.slice(2))

  if (typeof options === 'string') {
    process.stderr.write(`${options}\n`)

    return exitCodes.usage
  }

  const run: CompareRun = await runCompare({
    casesDir: options.casesDir,
    knownPath: options.knownPath,
    oracleCommand: options.oracleCommand,
    rustCommand: options.rustCommand,
    timeoutMs: options.timeoutMs,
  })

  if (run.reports.length === 0) {
    process.stderr.write(`compare: no case files under ${options.casesDir}\n`)

    return exitCodes.usage
  }

  let totalLines: number = 0
  const usedKnownKeys: Set<string> = new Set()
  const failures: CompareFailure[] = []

  for (const report of run.reports) {
    totalLines += report.lineCount
    failures.push(...report.failures)

    for (const hit of report.knownHits) {
      usedKnownKeys.add(`${hit.caseName} ${String(hit.requestId)} ${hit.pointer}`)
    }

    if (report.failures.length === 0 && report.knownHits.length > 0) {
      writeLine(`case ${report.name}: known ${String(report.knownHits.length)}`)
    }
  }

  for (const failure of failures) {
    writeLine(`case ${failure.caseName}: FAILED`)
    writeFailure(failure)
  }

  writeLine(`summary: cases=${String(run.reports.length)} lines=${String(totalLines)}` +
    ` known_differences_used=${String(usedKnownKeys.size)}/${String(run.knownListed)}` +
    ` failures=${String(failures.length)}`)

  return failures.length === 0 ? exitCodes.clean : exitCodes.differences
}

void main().then(
  (code: number): void => {
    process.exitCode = code
  },
  (err: unknown): void => {
    process.stderr.write(`compare failed: ${String(err)}\n`)
    process.exitCode = exitCodes.usage
  },
)
