import { app } from './electron-stub'
import {
  field,
  INVALID_REQUEST_LINE_MESSAGE,
  plainError,
  readBoolean,
  readNumber,
  readString,
  thrownText,
} from './protocol'
import {
  mkdir, symlink, truncate, writeFile,
} from 'node:fs/promises'
import {
  dirname, join,
} from 'node:path'

const DOCS_PATH_PREFIX: string = 'docs/'
const FILE_WRITE_FAILED_PREFIX: string = 'oracle: file write failed'
const NUL_BYTE: string = String.fromCharCode(0)

export type FileLineShape =
  | {
    kind: 'text'
    text: string
  }
  | {
    kind: 'sparse'
    size: number
  }
  | {
    kind: 'directory'
  }
  | {
    kind: 'symlink'
    target: string
  }

function isDocsRelativePath(candidate: string): boolean {
  if (!candidate.startsWith(DOCS_PATH_PREFIX) || candidate.length === DOCS_PATH_PREFIX.length) {
    return false
  }

  if (candidate.includes(NUL_BYTE)) {
    return false
  }

  return !candidate.split('/').includes('..')
}

function readFileLineShape(request: unknown): FileLineShape | null {
  const textField: unknown = field(request, 'text')
  const sizeField: unknown = field(request, 'size')
  const dirField: unknown = field(request, 'dir')
  const symlinkField: unknown = field(request, 'symlink')
  const givenFields: unknown[] = [textField, sizeField, dirField, symlinkField].filter(
    (value: unknown): boolean => value !== undefined,
  )

  if (givenFields.length !== 1) {
    return null
  }

  const text: string | null = readString(textField)

  if (text !== null) {
    return {
      kind: 'text',
      text,
    }
  }

  if (sizeField !== undefined) {
    const size: number | null = readNumber(sizeField)

    return size !== null && Number.isInteger(size) && size >= 0
      ? {
          kind: 'sparse',
          size,
        }
      : null
  }

  if (dirField !== undefined) {
    return readBoolean(dirField) === true
      ? {
          kind: 'directory',
        }
      : null
  }

  if (symlinkField !== undefined) {
    const target: string | null = readString(symlinkField)

    return target !== null && isDocsRelativePath(target)
      ? {
          kind: 'symlink',
          target,
        }
      : null
  }

  return null
}

async function writeDocumentFile(
  dataDirectory: string,
  targetPath: string,
  shape: FileLineShape,
): Promise<void> {
  if (shape.kind === 'directory') {
    await mkdir(targetPath, {
      recursive: true,
    })

    return
  }

  await mkdir(dirname(targetPath), {
    recursive: true,
  })

  if (shape.kind === 'text') {
    await writeFile(targetPath, shape.text, 'utf8')

    return
  }

  if (shape.kind === 'sparse') {
    await writeFile(targetPath, '', 'utf8')
    await truncate(targetPath, shape.size)

    return
  }

  await symlink(join(dataDirectory, shape.target), targetPath)
}

export async function handleDocumentFileLine(
  request: unknown,
  id: number | null,
): Promise<string | null> {
  const path: string | null = readString(field(request, 'path'))

  if (path === null || !isDocsRelativePath(path)) {
    return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
  }

  const shape: FileLineShape | null = readFileLineShape(request)

  if (shape === null) {
    return plainError(id, INVALID_REQUEST_LINE_MESSAGE)
  }

  const dataDirectory: string = app.getPath('userData')

  try {
    await writeDocumentFile(dataDirectory, join(dataDirectory, path), shape)
  } catch (err: unknown) {
    return plainError(id, `${FILE_WRITE_FAILED_PREFIX}: ${thrownText(err)}`)
  }

  return null
}
