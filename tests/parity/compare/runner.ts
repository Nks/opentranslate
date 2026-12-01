import {
  mkdtemp, readFile, rm,
} from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { discoverCaseFiles } from '@tests/parity/compare/cases'
import type { CaseFile } from '@tests/parity/compare/cases'
import { runTranscript } from '@tests/parity/compare/child'
import { evaluateCase } from '@tests/parity/compare/evaluate'
import type { CaseReport } from '@tests/parity/compare/evaluate'
import { parseKnownDifferences } from '@tests/parity/compare/known'
import type { KnownDifference } from '@tests/parity/compare/known'
import type { TranscriptContext } from '@tests/parity/normalize'

export const defaultTimeoutMs: number = 120_000

export interface CompareOptions {
  casesDir: string
  knownPath: string
  oracleCommand: string[]
  rustCommand: string[]
  timeoutMs: number
}

export interface CompareRun {
  reports: CaseReport[]
  knownListed: number
}

export async function loadKnownDifferences(path: string): Promise<KnownDifference[]> {
  let text: string

  try {
    text = await readFile(path, 'utf8')
  } catch (_err: unknown) {
    return []
  }

  return parseKnownDifferences(JSON.parse(text))
}

const fakeOriginPattern: RegExp = /https?:\/\/(?:localhost|127\.0\.0\.1):\d{1,5}/u

export function transcriptContextFor(output: string): TranscriptContext {
  const match: RegExpExecArray | null = fakeOriginPattern.exec(output)

  return {
    fakeOrigin: match === null ? '' : match[0],
    dataDir: '',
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
): Promise<CaseReport> {
  const transcript: string = await readTranscriptFile(caseFile.path)
  const oracleRoot: string = await mkdtemp(join(runsRoot, 'oracle-'))

  try {
    const oracleOutput: string = await runTranscript(options.oracleCommand, transcript, {
      timeoutMs: options.timeoutMs,
      env: {
        ORACLE_TMP_ROOT: oracleRoot,
      },
    })
    const rustOutput: string = await runTranscript(options.rustCommand, transcript, {
      timeoutMs: options.timeoutMs,
    })

    return evaluateCase(
      caseFile.name,
      oracleOutput,
      rustOutput,
      {
        oracle: transcriptContextFor(oracleOutput),
        rust: transcriptContextFor(rustOutput),
      },
      entries,
    )
  } finally {
    await rm(oracleRoot, {
      recursive: true,
      force: true,
    })
  }
}

export async function runCompare(options: CompareOptions): Promise<CompareRun> {
  const caseFiles: CaseFile[] = await discoverCaseFiles(options.casesDir)
  const entries: KnownDifference[] = await loadKnownDifferences(options.knownPath)
  const runsRoot: string = await mkdtemp(join(tmpdir(), 'translator-rn-cases-compare-'))
  const reports: CaseReport[] = []

  try {
    for (const caseFile of caseFiles) {
      reports.push(await compareOne(caseFile, options, entries, runsRoot))
    }
  } finally {
    await rm(runsRoot, {
      recursive: true,
      force: true,
    })
  }

  return {
    reports,
    knownListed: entries.length,
  }
}
