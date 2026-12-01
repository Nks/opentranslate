import { messageOf } from './errors'
import { terminateChild } from './process-kill'
import type {
  KillableChild,
} from './process-kill'
import { deadline } from './timeouts'

export interface ClosableElectronApp {
  close: () => Promise<void>
  process: () => KillableChild
}

export async function closeAppBounded(
  app: ClosableElectronApp,
  closeBudgetMs: number,
  termGraceMs: number,
  killGraceMs: number,
): Promise<void> {
  try {
    await deadline(closeBudgetMs, app.close(), 'electron app close')
  } catch (err: unknown) {
    const child: KillableChild = app.process()
    const pid: string = String(child.pid ?? 'unknown')

    process.stderr.write(
      `electron app close failed; killing process ${pid}: ${messageOf(err)}\n`,
    )

    await terminateChild(child, termGraceMs, killGraceMs)
  }
}
