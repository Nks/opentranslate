import {
  field,
  isRecord,
  readString,
} from '@tests/parity/oracle/protocol'

export interface SideChannelInfo {
  dataDir: string | null
  fakeOrigin: string
}

const dataDirType: string = 'data_dir'
const fakeOriginType: string = 'fake_origin'

function parseSideLine(line: string): Record<string, unknown> | null {
  let parsed: unknown

  try {
    parsed = JSON.parse(line)
  } catch (_err: unknown) {
    return null
  }

  return isRecord(parsed) ? parsed : null
}

export function parseSideChannel(stderr: string): SideChannelInfo {
  let dataDir: string | null = null
  let fakeOrigin: string = ''

  for (const rawLine of stderr.split('\n')) {
    const parsed: Record<string, unknown> | null = parseSideLine(rawLine)

    if (parsed === null) {
      continue
    }

    const type: string | null = readString(field(parsed, 't'))

    if (type === dataDirType && dataDir === null) {
      dataDir = readString(field(parsed, 'path'))
    } else if (type === fakeOriginType && fakeOrigin === '') {
      fakeOrigin = readString(field(parsed, 'origin')) ?? ''
    }
  }

  return {
    dataDir,
    fakeOrigin,
  }
}
