import { messageOf } from './errors'
import { deadline } from './timeouts'

export interface Closable {
  close: () => Promise<void>
}

export async function guardCleanup<T>(
  label: string,
  resource: Closable,
  cleanupBudgetMs: number,
  bringUp: () => Promise<T>,
): Promise<T> {
  try {
    return await bringUp()
  } catch (err: unknown) {
    try {
      await deadline(cleanupBudgetMs, resource.close(), `${label}: close after failed bring-up`)
    } catch (closeErr: unknown) {
      process.stderr.write(
        `${label}: close after failed bring-up also failed: ${messageOf(closeErr)}\n`,
      )
    }

    throw err
  }
}
