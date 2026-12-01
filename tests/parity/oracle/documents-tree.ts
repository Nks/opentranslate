import { app } from './electron-stub'
import { isEnoent } from './protocol'
import { createHash } from 'node:crypto'
import type { Dirent } from 'node:fs'
import {
  readlink, readdir, readFile,
} from 'node:fs/promises'
import {
  dirname, isAbsolute, join, relative, resolve, sep,
} from 'node:path'

const DOCS_DIRECTORY: string = 'docs'

export type DocumentDumpEntry =
  | {
    path: string
    kind: 'file'
    size: number
    sha256: string
  }
  | {
    path: string
    kind: 'dir'
  }
  | {
    path: string
    kind: 'symlink'
    target: string
  }

function comparePaths(left: string, right: string): number {
  if (left < right) {
    return -1
  }

  return left > right ? 1 : 0
}

function dataRelativeTarget(dataDirectory: string, linkPath: string, storedTarget: string): string {
  const absolute: string = isAbsolute(storedTarget)
    ? storedTarget
    : resolve(dirname(linkPath), storedTarget)

  return relative(dataDirectory, absolute).split(sep).join('/')
}

async function fileEntry(path: string, absolutePath: string): Promise<DocumentDumpEntry> {
  const bytes: Buffer = await readFile(absolutePath)

  return {
    path,
    kind: 'file',
    size: bytes.byteLength,
    sha256: createHash('sha256').update(bytes).digest('hex'),
  }
}

async function collectEntries(
  dataDirectory: string,
  absoluteDirectory: string,
  pathPrefix: string,
  entries: DocumentDumpEntry[],
): Promise<void> {
  const children: Dirent[] = await readdir(absoluteDirectory, {
    withFileTypes: true,
  })

  for (const child of children) {
    const absolutePath: string = join(absoluteDirectory, child.name)
    const path: string = `${pathPrefix}${child.name}`

    if (child.isSymbolicLink()) {
      entries.push({
        path,
        kind: 'symlink',
        target: dataRelativeTarget(dataDirectory, absolutePath, await readlink(absolutePath)),
      })

      continue
    }

    if (child.isDirectory()) {
      entries.push({
        path,
        kind: 'dir',
      })
      await collectEntries(dataDirectory, absolutePath, `${path}/`, entries)

      continue
    }

    if (child.isFile()) {
      entries.push(await fileEntry(path, absolutePath))
    }
  }
}

export async function collectDocumentEntries(): Promise<DocumentDumpEntry[]> {
  const dataDirectory: string = app.getPath('userData')
  const entries: DocumentDumpEntry[] = []

  try {
    await collectEntries(
      dataDirectory,
      join(dataDirectory, DOCS_DIRECTORY),
      `${DOCS_DIRECTORY}/`,
      entries,
    )
  } catch (err: unknown) {
    if (!isEnoent(err)) {
      throw err
    }
  }

  return entries.sort(
    (left: DocumentDumpEntry, right: DocumentDumpEntry): number => comparePaths(
      left.path,
      right.path,
    ),
  )
}
