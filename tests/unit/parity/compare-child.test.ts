import {
  describe, expect, it,
} from 'vitest'
import { runTranscript } from '@tests/parity/compare/child'
import type {
  ChildResult,
  ChildRunOptions,
} from '@tests/parity/compare/child'

const transcript: string = '{"t":"call","id":1,"channel":"app:get-version","args":null}\n'

function node(source: string): string[] {
  return [
    process.execPath,
    '-e',
    source,
  ]
}

const slowOptions: ChildRunOptions = {
  timeoutMs: 30_000,
}

describe('compare child runner', () => {
  it('resolves with stdout and stderr when the side exits clean', async () => {
    const result: ChildResult = await runTranscript(
      node([
        'process.stderr.write("side note\\n")',
        'process.stdout.write("out one\\n")',
      ].join(';')),
      transcript,
      slowOptions,
    )

    expect(result.problem).toBeNull()
    expect(result.stdout).toBe('out one\n')
    expect(result.stderr).toBe('side note\n')
  })

  it('passes env overrides to the side process', async () => {
    const result: ChildResult = await runTranscript(
      node('process.stdout.write(String(process.env.PARITY_CHILD_ENV) + "\\n")'),
      transcript,
      {
        timeoutMs: 30_000,
        env: {
          PARITY_CHILD_ENV: 'child-env-value',
        },
      },
    )

    expect(result.problem).toBeNull()
    expect(result.stdout).toBe('child-env-value\n')
  })

  it('reports a non-zero exit as a problem without rejecting', async () => {
    const result: ChildResult = await runTranscript(
      node([
        'process.stderr.write("crash trace\\n")',
        'process.exit(3)',
      ].join(';')),
      transcript,
      slowOptions,
    )

    expect(result.stdout).toBe('')
    expect(result.stderr).toBe('crash trace\n')
    expect(result.problem).toContain('exited 3')
    expect(result.problem).toContain('crash trace')
  })

  it('reports a missing program as a problem without rejecting', async () => {
    const result: ChildResult = await runTranscript(
      [
        'translator-rn-cases-no-such-program',
      ],
      transcript,
      slowOptions,
    )

    expect(result.problem).toContain('failed to start')
  })

  it('kills with SIGKILL a timed-out side that ignores SIGTERM and reports the timeout', async () => {
    const startedAt: number = Date.now()
    const result: ChildResult = await runTranscript(
      node([
        'process.on("SIGTERM", () => process.stdout.write("survived-sigterm\\n"))',
        'setInterval(() => undefined, 1000)',
      ].join(';')),
      transcript,
      {
        timeoutMs: 200,
      },
    )
    const elapsedMs: number = Date.now() - startedAt

    expect(result.problem).toContain('timed out after 200ms')
    expect(result.stdout).toContain('survived-sigterm')
    expect(elapsedMs).toBeGreaterThanOrEqual(3000)
  }, 30_000)

  it('ends the stdin stream so a reading side can finish', async () => {
    const result: ChildResult = await runTranscript(
      node([
        'const rl = require("node:readline").createInterface({ input: process.stdin })',
        'rl.on("close", () => process.stdout.write("saw-lines\\n"))',
      ].join(';')),
      transcript,
      slowOptions,
    )

    expect(result.problem).toBeNull()
    expect(result.stdout).toBe('saw-lines\n')
  })
})
