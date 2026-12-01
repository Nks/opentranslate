import { spawn } from 'node:child_process'
import type { ChildProcessWithoutNullStreams } from 'node:child_process'

export interface ChildRunOptions {
  timeoutMs: number
  env?: Record<string, string>
}

function childEnv(overrides: Record<string, string> | undefined): NodeJS.ProcessEnv {
  if (overrides === undefined) {
    return process.env
  }

  return {
    ...process.env,
    ...overrides,
  }
}

export function runTranscript(
  command: string[],
  transcript: string,
  options: ChildRunOptions,
): Promise<string> {
  const program: string = command[0] ?? ''
  const args: string[] = command.slice(1)

  return new Promise<string>(
    (resolveRun: (stdout: string) => void, rejectRun: (err: Error) => void): void => {
      const child: ChildProcessWithoutNullStreams = spawn(program, args, {
        env: childEnv(options.env),
      })
      let settled: boolean = false
      const chunks: Buffer[] = []
      const problems: Buffer[] = []
      let timedOut: boolean = false

      child.stdout.on('data', (chunk: Buffer): void => {
        chunks.push(chunk)
      })
      child.stderr.on('data', (chunk: Buffer): void => {
        problems.push(chunk)
      })

      const watchdog: NodeJS.Timeout = setTimeout((): void => {
        timedOut = true
        child.kill('SIGTERM')
      }, options.timeoutMs)

      function settle(): void {
        settled = true
        clearTimeout(watchdog)
        child.kill('SIGTERM')
      }

      child.on('error', (err: Error): void => {
        if (settled) {
          return
        }

        settle()
        rejectRun(err)
      })
      child.on('close', (code: number | null): void => {
        if (settled) {
          return
        }

        settle()

        if (timedOut) {
          rejectRun(new Error(`${program} timed out after ${String(options.timeoutMs)}ms`))

          return
        }

        if (code !== 0) {
          const stderr: string = Buffer.concat(problems).toString('utf8')

          rejectRun(new Error(`${program} exited ${String(code)}: ${stderr}`))

          return
        }

        resolveRun(Buffer.concat(chunks).toString('utf8'))
      })

      child.stdin.on('error', (err: Error): void => {
        if (settled) {
          return
        }

        settle()
        rejectRun(err)
      })

      child.stdin.write(transcript)
      child.stdin.end()
    },
  )
}
