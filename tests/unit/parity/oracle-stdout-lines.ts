export interface StdoutLineWaiter {
  resolveLine: (line: string) => void
  rejectLine: (err: Error) => void
}

export interface StdoutLines {
  noteChunk: (chunk: Buffer) => void
  text: () => string
  failPending: (err: Error) => void
  firstLine: () => Promise<string>
}

export function createStdoutLines(): StdoutLines {
  const chunks: Buffer[] = []
  const waiters: StdoutLineWaiter[] = []
  let settledLine: string | null = null
  let failure: Error | null = null

  function settle(line: string | null, err: Error | null): void {
    settledLine = line
    failure = err

    for (const waiter of waiters.splice(0)) {
      if (line !== null) {
        waiter.resolveLine(line)
      } else {
        waiter.rejectLine(err ?? new Error('oracle bundle wrote no stdout line'))
      }
    }
  }

  function text(): string {
    return Buffer.concat(chunks).toString('utf8')
  }

  function noteChunk(chunk: Buffer): void {
    chunks.push(chunk)

    if (settledLine !== null || failure !== null) {
      return
    }

    const received: string = text()
    const newlineIndex: number = received.indexOf('\n')

    if (newlineIndex !== -1) {
      settle(received.slice(0, newlineIndex), null)
    }
  }

  function failPending(err: Error): void {
    if (settledLine === null && failure === null) {
      settle(null, err)
    }
  }

  function firstLine(): Promise<string> {
    if (settledLine !== null) {
      return Promise.resolve(settledLine)
    }

    if (failure !== null) {
      return Promise.reject(failure)
    }

    return new Promise<string>((resolveLine, rejectLine): void => {
      waiters.push({
        resolveLine,
        rejectLine,
      })
    })
  }

  return {
    noteChunk,
    text,
    failPending,
    firstLine,
  }
}
