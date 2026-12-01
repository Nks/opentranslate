import { messageOf } from './errors'

export const stepTimeout: number = 15_000
export const actionTimeout: number = 10_000
export const stepDeadlineTimeout: number = 90_000
export const appLaunchTimeout: number = 60_000
export const appStopTimeout: number = 30_000
export const appTermGraceTimeout: number = 2_000
export const appKillGraceTimeout: number = 10_000
export const appRollbackTimeout: number = appStopTimeout +
  appTermGraceTimeout + appKillGraceTimeout
export const debugDumpTimeout: number = 10_000
export const scenarioTimeout: number = 180_000
export const matrixTimeout: number = 60 * 60_000
export const providerHelloTimeout: number = 15_000
export const providerRoutesTimeout: number = 15_000
export const providerTermGraceTimeout: number = 2_000
export const providerKillGraceTimeout: number = 10_000
export const providerStopTimeout: number = providerTermGraceTimeout +
  providerKillGraceTimeout + 3_000

export function deadline<T>(timeoutMs: number, work: Promise<T>, cause: string): Promise<T> {
  let expired: boolean = false
  let timer: ReturnType<typeof setTimeout> | null = null
  const limit: Promise<T> = new Promise<T>(
    (
      _resolve: (value: T) => void,
      reject: (err: Error) => void,
    ): void => {
      timer = setTimeout((): void => {
        expired = true
        reject(new Error(`${cause}: timed out after ${String(timeoutMs)}ms`))
      }, timeoutMs)
    },
  )

  work.catch((err: unknown): void => {
    if (expired) {
      process.stderr.write(`${cause}: late failure after timeout: ${messageOf(err)}\n`)
    }
  })

  return Promise.race([work, limit]).finally((): void => {
    if (timer !== null) {
      clearTimeout(timer)
    }
  })
}
