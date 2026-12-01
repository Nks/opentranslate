import {
  afterEach, describe, expect, it, vi,
} from 'vitest'
import { createHash } from 'node:crypto'
import { resetOracle } from '@tests/parity/oracle/entry'
import {
  field,
  NOT_WIRED_MESSAGE,
} from '@tests/parity/oracle/protocol'
import {
  control,
  dump,
  send,
  stringField,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

function sha256(text: string): string {
  return createHash('sha256').update(text, 'utf8').digest('hex')
}

function fileEntry(path: string, text: string): JsonLine {
  return {
    path,
    kind: 'file',
    size: Buffer.byteLength(text, 'utf8'),
    sha256: sha256(text),
  }
}

async function write(requests: JsonLine[]): Promise<void> {
  for (const request of requests) {
    await control(request)
  }
}

describe('oracle documents dump', (): void => {
  afterEach((): void => {
    resetOracle()
  })

  it('answers an empty list when no docs directory exists', async (): Promise<void> => {
    resetOracle()

    const answer: JsonLine = await dump(1, 'documents')

    expect(stringField(answer, 't')).toBe('dump')
    expect(answer.id).toBe(1)
    expect(answer.documents).toEqual([])
    expect(field(answer, 'data')).toBeUndefined()
    expect(field(answer, 'what')).toBeUndefined()
  })

  it('lists files, dirs and symlinks sorted by data-relative path', async (): Promise<void> => {
    resetOracle()

    await write([
      {
        t: 'file',
        path: 'docs/b.txt',
        text: 'Hello',
      },
      {
        t: 'file',
        path: 'docs/sub/a.txt',
        text: 'AAA',
      },
      {
        t: 'file',
        path: 'docs/empty',
        dir: true,
      },
      {
        t: 'file',
        path: 'docs/z.link',
        symlink: 'docs/b.txt',
      },
    ])

    const answer: JsonLine = await dump(2, 'documents')

    expect(answer.documents).toEqual([
      fileEntry('docs/b.txt', 'Hello'),
      {
        path: 'docs/empty',
        kind: 'dir',
      },
      {
        path: 'docs/sub',
        kind: 'dir',
      },
      fileEntry('docs/sub/a.txt', 'AAA'),
      {
        path: 'docs/z.link',
        kind: 'symlink',
        target: 'docs/b.txt',
      },
    ])
  })

  it('reports a dir at an output path as an unchanged dir entry', async (): Promise<void> => {
    resetOracle()

    await write([
      {
        t: 'file',
        path: 'docs/notes.ru.translated.txt',
        dir: true,
      },
    ])

    const answer: JsonLine = await dump(3, 'documents')

    expect(answer.documents).toEqual([
      {
        path: 'docs/notes.ru.translated.txt',
        kind: 'dir',
      },
    ])
  })

  it('answers not wired for an unknown dump target', async (): Promise<void> => {
    resetOracle()

    const answer: JsonLine = await send({
      t: 'dump',
      id: 4,
      what: 'nope',
    })

    expect(stringField(answer, 'message')).toBe(NOT_WIRED_MESSAGE)
  })
})
