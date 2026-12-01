const RealDate: DateConstructor = Date
const realNow: () => number = Date.now

let pinnedMs: number | null = null

function hasNoArguments(args: unknown[]): boolean {
  return args.length === 0
}

class OraclePinnedDate extends Date {
  constructor(...args: ConstructorParameters<typeof Date>) {
    if (hasNoArguments(args)) {
      super(pinnedMs ?? realNow())
    } else {
      super(...args)
    }
  }

  static now(): number {
    return pinnedMs ?? realNow()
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

export function resetClock(): void {
  pinnedMs = null
  installDate(RealDate)
}
