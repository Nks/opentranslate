import {
  describe, expect, it,
} from 'vitest'
import { parseSideChannel } from '@tests/parity/compare/side-channel'
import type { SideChannelInfo } from '@tests/parity/compare/side-channel'

function stderrOf(...lines: string[]): string {
  return `${lines.join('\n')}\n`
}

describe('compare side channel parsing', () => {
  it('reads the data dir and fake origin lines from stderr', () => {
    const stderr: string = stderrOf(
      JSON.stringify({
        t: 'data_dir',
        path: '/tmp/oracle-userdata-abc',
      }),
      'oracle: fake provider stream error: boom',
      JSON.stringify({
        t: 'fake_origin',
        origin: 'http://127.0.0.1:4321',
      }),
    )

    expect(parseSideChannel(stderr)).toEqual({
      dataDir: '/tmp/oracle-userdata-abc',
      fakeOrigin: 'http://127.0.0.1:4321',
    })
  })

  it('reports a missing data dir and keeps the fake origin empty', () => {
    const info: SideChannelInfo = parseSideChannel(
      stderrOf(JSON.stringify({
        t: 'fake_origin',
        origin: 'http://127.0.0.1:1',
      })),
    )

    expect(info.dataDir).toBeNull()
    expect(info.fakeOrigin).toBe('http://127.0.0.1:1')
  })

  it('reports empty side channel data for noise-only stderr', () => {
    expect(parseSideChannel(stderrOf('not json', '[1,2]', '"str"', '42'))).toEqual({
      dataDir: null,
      fakeOrigin: '',
    })
    expect(parseSideChannel('')).toEqual({
      dataDir: null,
      fakeOrigin: '',
    })
  })

  it('keeps the first data dir line and ignores malformed payloads', () => {
    const stderr: string = stderrOf(
      JSON.stringify({
        t: 'data_dir',
        path: '/tmp/first',
      }),
      JSON.stringify({
        t: 'data_dir',
        path: '/tmp/second',
      }),
      JSON.stringify({
        t: 'data_dir',
      }),
    )

    expect(parseSideChannel(stderr).dataDir).toBe('/tmp/first')
  })

  it('ignores side channel objects that are not line JSON', () => {
    expect(parseSideChannel('{"t":"data_dir","path":')?.dataDir).toBeNull()
    expect(parseSideChannel('[{"t":"data_dir","path":"/x"}]').dataDir).toBeNull()
  })
})
