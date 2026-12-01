import {
  mkdtemp, readFile, rm,
} from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { discoverCaseFiles } from '@tests/parity/compare/cases'
import type { CaseFile } from '@tests/parity/compare/cases'
import { runTranscript } from '@tests/parity/compare/child'
import type { ChildResult } from '@tests/parity/compare/child'
import { evaluateCase } from '@tests/parity/compare/evaluate'
import type { CaseReport } from '@tests/parity/compare/evaluate'
import {
  knownEntryKey,
  parseKnownDifferences,
} from '@tests/parity/compare/known'
import type { KnownDifference } from '@tests/parity/compare/known'
import { parseSideChannel } from '@tests/parity/compare/side-channel'
import type { SideChannelInfo } from '@tests/parity/compare/side-channel'
import type { TranscriptContext } from '@tests/parity/normalize'
import {
  isRecord,
  thrownText,
} from '@tests/parity/oracle/protocol'

export const defaultTimeoutMs: number = 120_000

export interface CompareOptions {
  casesDir: string
  knownPath: string
  oracleCommand: string[]
  rustCommand: string[]
  timeoutMs: number
}

export interface FailedCase {
  name: string
  reason: string
}

export interface CompareRun {
  reports: CaseReport[]
  failedCases: FailedCase[]
  knownEntries: KnownDifference[]
}

interface SideOk {
  ok: true
  context: TranscriptContext
}

interface SideFailure {
  ok: false
  failure: FailedCase
}

type SideOutcome = SideOk | SideFailure

interface CaseOk {
  ok: true
  report: CaseReport
}

interface CaseFailure {
  ok: false
  failure: FailedCase
}

type CaseOutcome = CaseOk | CaseFailure

function isNotFound(err: unknown): boolean {
  return isRecord(err) && err.code === 'ENOENT'
}

export async function loadKnownDifferences(path: string): Promise<KnownDifference[]> {
  let text: string

  try {
    text = await readFile(path, 'utf8')
  } catch (err: unknown) {
    if (isNotFound(err)) {
      return []
    }

    throw new Error(`known-differences: cannot read ${path}: ${thrownText(err)}`, {
      cause: err,
    })
  }

  let source: unknown

  try {
    source = JSON.parse(text)
  } catch (err: unknown) {
    throw new Error(`known-differences: ${path} is not valid JSON: ${thrownText(err)}`, {
      cause: err,
    })
  }

  return parseKnownDifferences(source)
}

function sideOutcome(name: string, side: string, result: ChildResult): SideOutcome {
  if (result.problem !== null) {
    return {
      ok: false,
      failure: {
        name,
        reason: `${side} ${result.problem}`,
      },
    }
  }

  const sideInfo: SideChannelInfo = parseSideChannel(result.stderr)

  if (sideInfo.dataDir === null) {
    return {
      ok: false,
      failure: {
        name,
        reason: `${side} printed no data_dir line on stderr`,
      },
    }
  }

  return {
    ok: true,
    context: {
      fakeOrigin: sideInfo.fakeOrigin,
      dataDir: sideInfo.dataDir,
    },
  }
}

async function readTranscriptFile(path: string): Promise<string> {
  const text: string = await readFile(path, 'utf8')

  return text.endsWith('\n') ? text : `${text}\n`
}

async function compareOne(
  caseFile: CaseFile,
  options: CompareOptions,
  entries: KnownDifference[],
  runsRoot: string,
): Promise<CaseOutcome> {
  const transcript: string = await readTranscriptFile(caseFile.path)
  const oracleRoot: string = await mkdtemp(join(runsRoot, 'oracle-'))

  try {
    const oracle: ChildResult = await runTranscript(options.oracleCommand, transcript, {
      timeoutMs: options.timeoutMs,
      env: {
        ORACLE_TMP_ROOT: oracleRoot,
      },
    })
    const oracleSide: SideOutcome = sideOutcome(caseFile.name, 'oracle', oracle)

    if (!oracleSide.ok) {
      return oracleSide
    }

    const rust: ChildResult = await runTranscript(options.rustCommand, transcript, {
      timeoutMs: options.timeoutMs,
    })
    const rustSide: SideOutcome = sideOutcome(caseFile.name, 'rust', rust)

    if (!rustSide.ok) {
      return rustSide
    }

    return {
      ok: true,
      report: evaluateCase(
        caseFile.name,
        oracle.stdout,
        rust.stdout,
        {
          oracle: oracleSide.context,
          rust: rustSide.context,
        },
        entries,
      ),
    }
  } finally {
    await rm(oracleRoot, {
      recursive: true,
      force: true,
    })
  }
}

export function unusedKnownDifferences(
  entries: KnownDifference[],
  reports: CaseReport[],
): KnownDifference[] {
  const used: Set<string> = new Set()

  for (const report of reports) {
    for (const hit of report.knownHits) {
      used.add(knownEntryKey(hit))
    }
  }

  return entries.filter(
    (entry: KnownDifference): boolean => !used.has(knownEntryKey(entry)),
  )
}

export async function runCompare(options: CompareOptions): Promise<CompareRun> {
  const caseFiles: CaseFile[] = await discoverCaseFiles(options.casesDir)
  const entries: KnownDifference[] = await loadKnownDifferences(options.knownPath)
  const runsRoot: string = await mkdtemp(join(tmpdir(), 'translator-rn-cases-compare-'))
  const reports: CaseReport[] = []
  const failedCases: FailedCase[] = []

  try {
    for (const caseFile of caseFiles) {
      const outcome: CaseOutcome = await compareOne(caseFile, options, entries, runsRoot)

      if (outcome.ok) {
        reports.push(outcome.report)
      } else {
        failedCases.push(outcome.failure)
      }
    }
  } finally {
    await rm(runsRoot, {
      recursive: true,
      force: true,
    })
  }

  return {
    reports,
    failedCases,
    knownEntries: entries,
  }
}
