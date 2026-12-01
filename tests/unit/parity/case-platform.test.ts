import {
  describe, expect, it,
} from 'vitest'
import {
  handlePlatformLine,
  noteCaseLine,
  pinPlatform,
  resetCasePlatform,
} from '@tests/parity/oracle/case-platform'

const INVALID_TEXT: string = 'oracle: invalid request line'

describe('case platform pinning', () => {
  it('a reset after another platform pins linux again', (): void => {
    resetCasePlatform()
    pinPlatform('darwin')

    expect(process.platform).toBe('darwin')

    resetCasePlatform()

    expect(process.platform).toBe('linux')
  })

  it('a reset with nothing pinned pins linux', (): void => {
    resetCasePlatform()

    expect(process.platform).toBe('linux')
  })

  it('a first case line pins the requested platform', (): void => {
    resetCasePlatform()

    expect(noteCaseLine()).toBe(true)
    expect(handlePlatformLine(
      {
        t: 'platform',
        platform: 'darwin',
      },
      null,
      true,
    )).toBeNull()

    expect(process.platform).toBe('darwin')

    resetCasePlatform()

    expect(process.platform).toBe('linux')
  })

  it('a missing platform field answers the invalid error', (): void => {
    resetCasePlatform()
    noteCaseLine()

    const line: string | null = handlePlatformLine(
      {
        t: 'platform',
      },
      6,
      true,
    )

    expect(line).toContain(INVALID_TEXT)

    expect(process.platform).toBe('linux')
  })

  it('a platform line that is not the first case line answers the invalid error', (): void => {
    resetCasePlatform()
    noteCaseLine()

    const line: string | null = handlePlatformLine(
      {
        t: 'platform',
        platform: 'darwin',
      },
      7,
      false,
    )

    expect(line).toContain(INVALID_TEXT)

    expect(process.platform).toBe('linux')
  })

  it('a platform outside darwin and linux answers the invalid error', (): void => {
    resetCasePlatform()

    const line: string | null = handlePlatformLine(
      {
        t: 'platform',
        platform: 'win32',
      },
      8,
      true,
    )

    expect(line).toContain(INVALID_TEXT)

    expect(process.platform).toBe('linux')
  })
})
