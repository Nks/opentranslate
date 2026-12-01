import { NO_PINNED_CLOCK_MESSAGE } from './protocol'

const RealDate: DateConstructor = Date

let pinnedMs: number | null = null

function hasNoArguments(args: unknown[]): boolean {
  return args.length === 0
}

function pinnedMsOrThrow(): number {
  if (pinnedMs === null) {
    throw new Error(NO_PINNED_CLOCK_MESSAGE)
  }

  return pinnedMs
}

class OraclePinnedDate extends Date {
  constructor(...args: ConstructorParameters<typeof Date>) {
    if (hasNoArguments(args)) {
      super(pinnedMsOrThrow())
    } else {
      super(...args)
    }
  }

  static now(): number {
    return pinnedMsOrThrow()
  }
}

function installDate(clockDate: unknown): void {
  Object.defineProperty(globalThis, 'Date', {
    value: clockDate,
    writable: true,
    configurable: true,
  })
}

export function pinClock(ms: number): void {
  pinnedMs = ms
  installDate(OraclePinnedDate)
}

export function requirePinnedClock(): void {
  pinnedMs = null
  installDate(OraclePinnedDate)
}

export function resetClock(): void {
  pinnedMs = null
  installDate(RealDate)
}
