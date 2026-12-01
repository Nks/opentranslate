import {
  afterEach, describe, expect, it, vi,
} from 'vitest'
import {
  readFile, readlink, stat,
} from 'node:fs/promises'
import { join } from 'node:path'
import { resetOracle } from '@tests/parity/oracle/entry'
import { app } from '@tests/parity/oracle/electron-stub'
import {
  INVALID_REQUEST_LINE_MESSAGE,
} from '@tests/parity/oracle/protocol'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  control,
  send,
  stringField,
} from '@tests/unit/parity/oracle-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const WRITE_FAILED_PREFIX: string = 'oracle: file write failed'

function dataPath(relative: string): string {
  return join(app.getPath('userData'), relative)
}

async function expectInvalid(request: JsonLine): Promise<void> {
  const answer: JsonLine = await send(request)

  expect(stringField(answer, 't')).toBe('error')
  expect(stringField(answer, 'message')).toBe(INVALID_REQUEST_LINE_MESSAGE)
  expect(stringField(answer, 'app_text')).toBe(INVALID_REQUEST_LINE_MESSAGE)
  expect(answer.detail).toBeNull()
}

describe('oracle file line', (): void => {
  afterEach((): void => {
    resetOracle()
  })

  it('writes a utf-8 text file and answers nothing', async (): Promise<void> => {
    resetOracle()

    await control({
      t: 'file',
      path: 'docs/notes.txt',
      text: 'Hello',
    })

    expect(await readFile(dataPath('docs/notes.txt'), 'utf8')).toBe('Hello')
  })

  it('writes an empty file for empty text', async (): Promise<void> => {
    resetOracle()

    await control({
      t: 'file',
      path: 'docs/empty.txt',
      text: '',
    })

    expect((await stat(dataPath('docs/empty.txt'))).size).toBe(0)
  })

  it('creates parent directories', async (): Promise<void> => {
    resetOracle()

    await control({
      t: 'file',
      path: 'docs/inbox/deep/nested.txt',
      text: 'deep',
    })

    expect(await readFile(dataPath('docs/inbox/deep/nested.txt'), 'utf8')).toBe('deep')
  })

  it('creates a sparse file of zero bytes for a size', async (): Promise<void> => {
    resetOracle()

    await control({
      t: 'file',
      path: 'docs/big.txt',
      size: 52428801,
    })

    const stats: Awaited<ReturnType<typeof stat>> = await stat(dataPath('docs/big.txt'))

    expect(stats.size).toBe(52428801)
    expect((await readFile(dataPath('docs/big.txt'))).subarray(0, 8).toString('hex'))
      .toBe('0000000000000000')
  })

  it('creates a directory for dir true', async (): Promise<void> => {
    resetOracle()

    await control({
      t: 'file',
      path: 'docs/folder',
      dir: true,
    })

    expect((await stat(dataPath('docs/folder'))).isDirectory()).toBe(true)
  })

  it('creates a symlink from a data-relative target', async (): Promise<void> => {
    resetOracle()

    await control({
      t: 'file',
      path: 'docs/notes',
      text: 'target bytes',
    })
    await control({
      t: 'file',
      path: 'docs/notes.pdf',
      symlink: 'docs/notes',
    })

    expect(await readlink(dataPath('docs/notes.pdf'))).toBe(dataPath('docs/notes'))
    expect(await readFile(dataPath('docs/notes.pdf'), 'utf8')).toBe('target bytes')
  })

  it('rejects a path that does not start with docs/', async (): Promise<void> => {
    resetOracle()

    await expectInvalid({
      t: 'file',
      path: 'notes.txt',
      text: 'x',
    })
    await expectInvalid({
      t: 'file',
      path: 'etc/passwd',
      text: 'x',
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/',
      text: 'x',
    })
    await expectInvalid({
      t: 'file',
      text: 'x',
    })
  })

  it('rejects a path with a parent escape segment', async (): Promise<void> => {
    resetOracle()

    await expectInvalid({
      t: 'file',
      path: 'docs/../escape.txt',
      text: 'x',
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/deep/../deeper.txt',
      text: 'x',
    })
  })

  it('rejects shapes that give no field or more than one field', async (): Promise<void> => {
    resetOracle()

    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      text: 'x',
      dir: true,
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      text: 'x',
      size: 4,
    })
  })

  it('rejects malformed field values', async (): Promise<void> => {
    resetOracle()

    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      size: -5,
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      size: 1.5,
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      size: '4',
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      dir: false,
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      dir: 'true',
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      symlink: 'notes.txt',
    })
    await expectInvalid({
      t: 'file',
      path: 'docs/a.txt',
      symlink: 'docs/../elsewhere',
    })
    await expectInvalid({
      t: 'file',
      path: 42,
      text: 'x',
    })
  })

  it('answers an oracle write-failed text when the write fails', async (): Promise<void> => {
    resetOracle()

    await control({
      t: 'file',
      path: 'docs/block',
      dir: true,
    })

    const answer: JsonLine = await send({
      t: 'file',
      path: 'docs/block',
      text: 'cannot be a file',
    })

    expect(stringField(answer, 't')).toBe('error')
    expect(stringField(answer, 'message')?.startsWith(WRITE_FAILED_PREFIX)).toBe(true)
    expect(stringField(answer, 'app_text')?.startsWith(WRITE_FAILED_PREFIX)).toBe(true)
  })
})
