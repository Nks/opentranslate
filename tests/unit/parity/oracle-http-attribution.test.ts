import {
  afterEach, beforeAll, describe, expect, it, vi,
} from 'vitest'
import {
  applyFakeRoutes, stopFake, takeHttpEffectLines,
} from '@tests/parity/oracle/fake-client'
import { directFetch } from '@tests/parity/oracle/network-rewrite'
import {
  handleLine, resetOracle,
} from '@tests/parity/oracle/entry'
import {
  PARITY_CALL_HEADER, UNATTRIBUTED_HTTP_MESSAGE,
} from '@tests/parity/oracle/protocol'
import {
  control, pinClockAt,
} from '@tests/unit/parity/oracle-lines'
import type { JsonLine } from '@tests/unit/parity/oracle-lines'
import {
  fakeRoute, outputLines, PINNED_MS,
} from '@tests/unit/parity/oracle-fake-lines'

vi.mock('electron', async () => await import('@tests/parity/oracle/electron-stub'))

const pingRoute: JsonLine = fakeRoute('GET /ping', {
  ping: true,
})

let fakeOrigin: string = ''

async function startFakeWithPing(): Promise<void> {
  fakeOrigin = await applyFakeRoutes([pingRoute])
}

function pingWithCall(callId: number | null): Promise<Response> {
  return directFetch(`${fakeOrigin}/ping`, callId === null
    ? undefined
    : {
        headers: {
          [PARITY_CALL_HEADER]: String(callId),
        },
      })
}

async function startCall(id: number): Promise<void> {
  const answer: string | null = await handleLine(JSON.stringify({
    t: 'start',
    id,
    channel: 'app:get-version',
    args: null,
  }))

  if (answer !== null) {
    throw new Error(`oracle answered a start line with ${answer}`)
  }
}

function unattributed(method: string, path: string): string {
  return `${UNATTRIBUTED_HTTP_MESSAGE}: ${method} ${path}`
}

describe('oracle http entry attribution', (): void => {
  beforeAll(async (): Promise<void> => {
    await pinClockAt(PINNED_MS)
  })

  afterEach(async (): Promise<void> => {
    stopFake()
    await pinClockAt(PINNED_MS)
  })

  it('fails the drain when a logged entry carries no parity call header', async (): Promise<void> => {
    await startFakeWithPing()
    await pingWithCall(null)

    await expect(takeHttpEffectLines(1)).rejects.toThrow(unattributed('GET', '/ping'))
    await expect(takeHttpEffectLines(2)).rejects.toThrow(unattributed('GET', '/ping'))
  })

  it('fails the next drain when an entry targets an already finished call', async (): Promise<void> => {
    await startFakeWithPing()

    await pingWithCall(9)

    const first: string[] = await takeHttpEffectLines(9)

    expect(first.length).toBe(1)

    await pingWithCall(9)

    await expect(takeHttpEffectLines(2)).rejects.toThrow(unattributed('GET', '/ping'))
  })

  it('delivers entries buffered while their call is still running', async (): Promise<void> => {
    await startFakeWithPing()
    await startCall(8)
    await pingWithCall(8)

    const during: string[] = await takeHttpEffectLines(1)

    expect(during).toEqual([])

    const waited: string | null = await handleLine(JSON.stringify({
      t: 'wait',
      id: 8,
    }))
    const lines: JsonLine[] = outputLines(waited ?? '')
    const httpLine: JsonLine | undefined = lines.find(
      (entry: JsonLine): boolean => entry['t'] === 'http',
    )

    expect(httpLine?.['id']).toBe(8)
    expect(httpLine?.['path']).toBe('/ping')
  })

  it('fails the reset when entries are buffered for a call reset drops', async (): Promise<void> => {
    await control({
      t: 'clock',
      ms: 1700000000000,
    })
    await startFakeWithPing()
    await startCall(7)
    await pingWithCall(7)

    const during: string[] = await takeHttpEffectLines(1)

    expect(during).toEqual([])

    expect((): void => resetOracle()).toThrow(unattributed('GET', '/ping'))

    await pinClockAt(PINNED_MS)
    stopFake()
  })

  it('works cleanly again after the failed drains are stopped and restarted', async (): Promise<void> => {
    await startFakeWithPing()
    await pingWithCall(null)

    await expect(takeHttpEffectLines(1)).rejects.toThrow(unattributed('GET', '/ping'))

    stopFake()
    await startFakeWithPing()
    await pingWithCall(3)

    const lines: string[] = await takeHttpEffectLines(3)

    expect(lines.length).toBe(1)
    expect(lines[0]).toContain('"id":3')
    expect(lines[0]).toContain('"path":"/ping"')
  })
})
