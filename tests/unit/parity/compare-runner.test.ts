import {
  afterAll, beforeAll, describe, expect, it,
} from 'vitest'
import {
  mkdtemp, mkdir, rm, writeFile,
} from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import {
  loadKnownDifferences,
  runCompare,
  unusedKnownDifferences,
} from '@tests/parity/compare/runner'
import type {
  CompareOptions,
  CompareRun,
} from '@tests/parity/compare/runner'
import type { CaseReport } from '@tests/parity/compare/evaluate'
import type { KnownDifference } from '@tests/parity/compare/known'

let rootDir: string = ''
let missingKnownPath: string = ''

beforeAll(async () => {
  rootDir = await mkdtemp(join(tmpdir(), 'translator-rn-cases-runner-'))
  missingKnownPath = join(rootDir, 'no-such-known-differences.json')
})

afterAll(async () => {
  await rm(rootDir, {
    recursive: true,
    force: true,
  })
})

function payloadLine(payload: unknown): string {
  return JSON.stringify(`${JSON.stringify(payload)}\n`)
}

function sideSource(dataDir: string, fakeOrigin: string, resultValue: string): string {
  const dirPayload: string = payloadLine({
    t: 'data_dir',
    path: dataDir,
  })
  const originPayload: string = payloadLine({
    t: 'fake_origin',
    origin: fakeOrigin,
  })
  const resultPayload: string = payloadLine({
    t: 'result',
    id: 1,
    result: resultValue,
  })

  return [
    `process.stderr.write(${dirPayload})`,
    `process.stderr.write(${originPayload})`,
    'require("node:readline").createInterface({ input: process.stdin })',
    `  .on("close", () => process.stdout.write(${resultPayload}))`,
  ].join('\n')
}

function silentSideSource(): string {
  return 'require("node:readline").createInterface({ input: process.stdin })'
}

function exitSideSource(code: number): string {
  return silentSideSource() + `.on('close', () => process.exit(${String(code)}))`
}

function boomExitSideSource(code: number, marker: string): string {
  const dirPayload: string = payloadLine({
    t: 'data_dir',
    path: '/tmp/quiet',
  })
  const resultPayload: string = payloadLine({
    t: 'result',
    id: 1,
    result: 'quiet',
  })

  return [
    'let boom = false',
    'const rl = require("node:readline").createInterface({ input: process.stdin })',
    `rl.on('line', (line) => { if (line.includes(${JSON.stringify(marker)})) boom = true })`,
    `rl.on('close', () => { if (boom) process.exit(${String(code)})`,
    `process.stderr.write(${dirPayload})`,
    `process.stdout.write(${resultPayload}) })`,
  ].join('\n')
}

async function writeCaseDir(name: string, files: Record<string, string>): Promise<string> {
  const caseDir: string = join(rootDir, name)

  await mkdir(join(caseDir, 'storage'), {
    recursive: true,
  })

  for (const [file, text] of Object.entries(files)) {
    await writeFile(join(caseDir, 'storage', `${file}.jsonl`), text, 'utf8')
  }

  return caseDir
}

function options(casesDir: string, oracleSource: string, rustSource: string): CompareOptions {
  return {
    casesDir,
    knownPath: missingKnownPath,
    oracleCommand: [
      process.execPath,
      '-e',
      oracleSource,
    ],
    rustCommand: [
      process.execPath,
      '-e',
      rustSource,
    ],
    timeoutMs: 30_000,
  }
}

const sampleCall: string = '{"t":"call","id":1,"channel":"app:get-version","args":null}\n'

describe('compare runner side channels', () => {
  it('normalizes each side with its own data dir and fake origin from stderr', async () => {
    const casesDir: string = await writeCaseDir('twin', {
      sample: sampleCall,
    })
    const oracle: string = sideSource(
      '/tmp/oracle-userdata-aaa',
      'http://127.0.0.1:8111',
      'endpoint http://127.0.0.1:8111 under /tmp/oracle-userdata-aaa',
    )
    const rust: string = sideSource(
      '/tmp/rust-userdata-bbb',
      'http://127.0.0.1:9222',
      'endpoint http://127.0.0.1:9222 under /tmp/rust-userdata-bbb',
    )
    const run: CompareRun = await runCompare(options(casesDir, oracle, rust))

    expect(run.failedCases).toEqual([])
    expect(run.reports).toHaveLength(1)
    expect(run.reports[0]?.failures).toEqual([])
    expect(run.knownEntries).toEqual([])
  })

  it('fails the case when a side exits non-zero and continues the run', async () => {
    const casesDir: string = await writeCaseDir('crash', {
      a: '{"t":"boom line"}\n',
      b: '{"t":"quiet line"}\n',
    })
    const quiet: string = sideSource('/tmp/quiet', '', 'quiet')
    const run: CompareRun = await runCompare(
      options(casesDir, quiet, boomExitSideSource(2, 'boom')),
    )

    expect(run.reports).toHaveLength(1)
    expect(run.reports[0]?.name).toBe('storage/b')
    expect(run.failedCases).toHaveLength(1)
    expect(run.failedCases[0]?.name).toBe('storage/a')
    expect(run.failedCases[0]?.reason).toContain('rust')
    expect(run.failedCases[0]?.reason).toContain('exited 2')
  })

  it('fails the case when a side never prints a data_dir line', async () => {
    const casesDir: string = await writeCaseDir('nodir', {
      sample: sampleCall,
    })
    const run: CompareRun = await runCompare(
      options(casesDir, silentSideSource(), silentSideSource()),
    )

    expect(run.reports).toEqual([])
    expect(run.failedCases).toHaveLength(1)
    expect(run.failedCases[0]?.reason).toBe('oracle printed no data_dir line on stderr')
  })

  it('fails the case when the rust side crashes even after a clean oracle', async () => {
    const casesDir: string = await writeCaseDir('rustcrash', {
      sample: sampleCall,
    })
    const run: CompareRun = await runCompare(
      options(
        casesDir,
        sideSource('/tmp/quiet', '', 'quiet'),
        exitSideSource(7),
      ),
    )

    expect(run.failedCases).toHaveLength(1)
    expect(run.failedCases[0]?.reason).toContain('rust')
    expect(run.failedCases[0]?.reason).toContain('exited 7')
  })
})

describe('compare runner known differences', () => {
  it('treats a missing known-differences file as none', async () => {
    expect(await loadKnownDifferences(missingKnownPath)).toEqual([])
  })

  it('fails loudly on an unreadable or unparseable known-differences file', async () => {
    const brokenPath: string = join(rootDir, 'broken-known.json')

    await writeFile(brokenPath, '{ not json', 'utf8')
    await expect(loadKnownDifferences(brokenPath)).rejects.toThrow(/not valid JSON/u)
    await expect(loadKnownDifferences(rootDir)).rejects.toThrow(/cannot read/u)
  })

  it('loads a valid known-differences file', async () => {
    const goodPath: string = join(rootDir, 'good-known.json')

    await writeFile(goodPath, JSON.stringify([
      {
        case: 'storage/x',
        id: 1,
        pointer: '',
        rust_expected: 'null',
        reason: 'r',
        source: 'S1',
      },
    ]), 'utf8')
    expect(await loadKnownDifferences(goodPath)).toEqual([
      {
        caseName: 'storage/x',
        requestId: 1,
        pointer: '',
        rustExpected: 'null',
        reason: 'r',
        source: 'S1',
      },
    ])
  })

  it('lists entries never hit by any report as unused', () => {
    const first: KnownDifference = {
      caseName: 'storage/a',
      requestId: 1,
      pointer: '',
      rustExpected: 'null',
      reason: 'r1',
      source: 'S1',
    }
    const second: KnownDifference = {
      caseName: 'storage/b',
      requestId: 2,
      pointer: '/result/x',
      rustExpected: 'true',
      reason: 'r2',
      source: 'S2',
    }
    const entries: KnownDifference[] = [first, second]
    const report: CaseReport = {
      name: 'storage/a',
      lineCount: 1,
      knownHits: [first],
      failures: [],
    }

    expect(unusedKnownDifferences(entries, [report])).toEqual([second])
    expect(unusedKnownDifferences(entries, [])).toEqual(entries)
  })
})
