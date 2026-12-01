import {
  describe, expect, it,
} from 'vitest'
import {
  mkdtemp, readFile, rm, symlink, writeFile,
} from 'node:fs/promises'
import { tmpdir } from 'node:os'
import {
  dirname, join,
} from 'node:path'
import { fileURLToPath } from 'node:url'
import { discoverCaseFiles } from '@tests/parity/compare/cases'
import type { CaseFile } from '@tests/parity/compare/cases'
import { parseKnownDifferences } from '@tests/parity/compare/known'
import type { KnownDifference } from '@tests/parity/compare/known'
import { isRecord } from '@tests/parity/oracle/protocol'
import { assertRequestLine } from './compare-cases-request-line'

const casesRoot: string = join(
  dirname(fileURLToPath(import.meta.url)),
  '../../../rust/app-cases',
)

const invalidLinesAllowedCase: string = 'storage/oracle-errors-invalid-request-lines'

interface CaseGroup {
  prefix: string
  minCases: number
  maxCases: number
}

const caseGroups: readonly CaseGroup[] = [
  {
    prefix: 'storage/',
    minCases: 20,
    maxCases: 60,
  },
  {
    prefix: 'translation/',
    minCases: 20,
    maxCases: 60,
  },
  {
    prefix: 'documents/',
    minCases: 25,
    maxCases: 60,
  },
  {
    prefix: 'quick-translate/',
    minCases: 20,
    maxCases: 60,
  },
]

function caseLines(text: string): string[] {
  return text.split('\n').filter((line: string): boolean => line.trim() !== '')
}

function parseLine(line: string): unknown {
  try {
    return JSON.parse(line)
  } catch (_err: unknown) {
    return line
  }
}

describe('app cases corpus', () => {
  it('holds between twenty and sixty cases per group with unique sorted names', async () => {
    const caseFiles: CaseFile[] = await discoverCaseFiles(casesRoot)
    const names: string[] = caseFiles.map((entry: CaseFile): string => entry.name)

    expect(names.every((name: string): boolean => caseGroups.some(
      (group: CaseGroup): boolean => name.startsWith(group.prefix),
    ))).toBe(true)

    for (const group of caseGroups) {
      const groupNames: string[] = names.filter(
        (name: string): boolean => name.startsWith(group.prefix),
      )
      expect(groupNames.length, group.prefix).toBeGreaterThanOrEqual(group.minCases)
      expect(groupNames.length, group.prefix).toBeLessThanOrEqual(group.maxCases)
      expect(groupNames, group.prefix).toEqual([...groupNames].sort())
      expect(new Set(groupNames).size, group.prefix).toBe(groupNames.length)
    }
  })

  it('gives every request line a protocol type and wired channel', async () => {
    const caseFiles: CaseFile[] = await discoverCaseFiles(casesRoot)

    for (const caseFile of caseFiles) {
      const text: string = await readFile(caseFile.path, 'utf8')

      expect(
        text.endsWith('\n'),
        `${caseFile.name}: transcript must end with a newline`,
      ).toBe(true)

      const lines: string[] = caseLines(text)

      for (let index = 0; index < lines.length; index += 1) {
        const position: number = index
        const parsed: unknown = parseLine(lines[position] ?? '')

        if (caseFile.name === invalidLinesAllowedCase && typeof parsed === 'string') {
          continue
        }

        assertRequestLine(caseFile.name, position, parsed)
      }
    }
  })

  it('keeps one deliberately unparseable line in the invalid-lines case', async () => {
    const text: string = await readFile(
      join(casesRoot, 'storage', 'oracle-errors-invalid-request-lines.jsonl'),
      'utf8',
    )
    const unparsed: string[] = caseLines(text).filter(
      (line: string): boolean => typeof parseLine(line) === 'string',
    )

    expect(unparsed.length).toBe(1)
  })

  it('assigns unique request ids inside each case', async () => {
    const caseFiles: CaseFile[] = await discoverCaseFiles(casesRoot)

    for (const caseFile of caseFiles) {
      const text: string = await readFile(caseFile.path, 'utf8')
      const ids: (number | null)[] = caseLines(text)
        .map(parseLine)
        .filter(isRecord)
        .filter((request: Record<string, unknown>): boolean => request['t'] !== 'wait')
        .map((request: Record<string, unknown>): number | null => (
          typeof request['id'] === 'number' ? request['id'] : null
        ))
        .filter((id: number | null): id is number => id !== null)

      expect(new Set(ids).size, caseFile.name).toBe(ids.length)
    }
  })

  it('follows symlinked case files', async () => {
    const root: string = await mkdtemp(join(tmpdir(), 'translator-rn-cases-discover-'))

    try {
      const target: string = join(root, 'real.jsonl')

      await writeFile(target, '{"t":"clock","ms":1}\n', 'utf8')
      await symlink(target, join(root, 'storage-linked.jsonl'))
      await writeFile(join(root, 'plain.txt'), 'ignored\n', 'utf8')

      const found: CaseFile[] = await discoverCaseFiles(root)
      const names: string[] = found.map((entry: CaseFile): string => entry.name)

      expect(names).toEqual([
        'real',
        'storage-linked',
      ])

      const linkedText: string = await readFile(found[1]?.path ?? '', 'utf8')

      expect(linkedText).toBe('{"t":"clock","ms":1}\n')
    } finally {
      await rm(root, {
        recursive: true,
        force: true,
      })
    }
  })

  it('lists known differences that all point at real cases', async () => {
    const caseFiles: CaseFile[] = await discoverCaseFiles(casesRoot)
    const caseNames: Set<string> = new Set(
      caseFiles.map((entry: CaseFile): string => entry.name),
    )
    const text: string = await readFile(join(casesRoot, 'known-differences.json'), 'utf8')
    const entries: KnownDifference[] = parseKnownDifferences(parseLine(text))

    expect(entries.length).toBeGreaterThan(0)

    for (const entry of entries) {
      expect(caseNames.has(entry.caseName), entry.caseName).toBe(true)
      expect(entry.source.length).toBeGreaterThan(0)
      expect(entry.reason.length).toBeGreaterThan(0)
    }
  })
})
