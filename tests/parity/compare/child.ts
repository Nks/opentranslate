import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'

export interface ChildRunOptions {
  timeoutMs: number
  env?: Record<string, string>
}

export interface ChildResult {
  stdout: string
  stderr: string
  problem: string | null
}

export const sigkillGraceMs: number = 3000
const stderrProblemLimit: number = 2000

function childEnv(overrides: Record<string, string> | undefined): NodeJS.ProcessEnv {
  if (overrides === undefined) {
    return process.env
  }

  return {
    ...process.env,
    ...overrides,
  }
}

function stderrSuffix(stderr: string): string {
  if (stderr === '') {
    return ''
  }

  return `: ${stderr.slice(0, stderrProblemLimit)}`
}

export function runTranscript(
  command: string[],
  transcript: string,
  options: ChildRunOptions,
): Promise<ChildResult> {
  const program: string = command[0] ?? ''
  const args: string[] = command.slice(1)

  return new Promise<ChildResult>(
    (resolveRun: (result: ChildResult) => void): void => {
      const child: ChildProcessWithoutNullStreams = spawn(program, args, {
        env: childEnv(options.env),
      })
      let settled: boolean = false
      const chunks: Buffer[] = []
      const problems: Buffer[] = []
      let timedOut: boolean = false
      let killTimer: NodeJS.Timeout | null = null
      let stdinProblem: string | null = null

      child.stdout.on('data', (chunk: Buffer): void => {
        chunks.push(chunk)
      })
      child.stderr.on('data', (chunk: Buffer): void => {
        problems.push(chunk)
      })

      const watchdog: NodeJS.Timeout = setTimeout((): void => {
        timedOut = true
        child.kill('SIGTERM')
        killTimer = setTimeout((): void => {
          child.kill('SIGKILL')
        }, sigkillGraceMs)
      }, options.timeoutMs)

      function finish(problem: string | null, killChild: boolean): void {
        if (settled) {
          return
        }

        settled = true
        clearTimeout(watchdog)

        if (killTimer !== null) {
          clearTimeout(killTimer)
        }

        if (killChild) {
          child.kill('SIGTERM')
        }

        resolveRun({
          stdout: Buffer.concat(chunks).toString('utf8'),
          stderr: Buffer.concat(problems).toString('utf8'),
          problem,
        })
      }

      child.on('error', (err: Error): void => {
        finish(`${program} failed to start: ${err.message}`, true)
      })
      child.on('close', (code: number | null): void => {
        if (timedOut) {
          finish(`${program} timed out after ${String(options.timeoutMs)}ms`, false)

          return
        }

        const stderr: string = Buffer.concat(problems).toString('utf8')

        if (code !== 0) {
          finish(`${program} exited ${String(code)}${stderrSuffix(stderr)}`, false)

          return
        }

        finish(stdinProblem, false)
      })
      child.stdin.on('error', (err: Error): void => {
        stdinProblem = `${program} stdin failed: ${err.message}`
      })

      child.stdin.write(transcript)
      child.stdin.end()
    },
  )
}
