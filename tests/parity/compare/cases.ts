import { readdir } from 'node:fs/promises'
import type { Dirent } from 'node:fs'
import { join } from 'node:path'

export interface CaseFile {
  name: string
  path: string
}

const caseExtension: string = '.jsonl'

async function walk(directory: string, prefix: string, found: CaseFile[]): Promise<void> {
  const entries: Dirent[] = await readdir(directory, {
    withFileTypes: true,
  })

  for (const entry of entries) {
    const absolute: string = join(directory, entry.name)

    if (entry.isDirectory()) {
      await walk(absolute, `${prefix}${entry.name}/`, found)
    } else if ((entry.isFile() || entry.isSymbolicLink()) && entry.name.endsWith(caseExtension)) {
      found.push({
        name: `${prefix}${entry.name.slice(0, -caseExtension.length)}`,
        path: absolute,
      })
    }
  }
}

export async function discoverCaseFiles(root: string): Promise<CaseFile[]> {
  const found: CaseFile[] = []

  await walk(root, '', found)

  return found.sort(
    (left: CaseFile, right: CaseFile): number => left.name.localeCompare(right.name),
  )
}
