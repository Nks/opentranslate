import { expect } from 'vitest'
import { isRecord } from '@tests/parity/oracle/protocol'

const seedableFileNames: Set<string> = new Set([
  'settings.json',
  'secrets.json',
])

const protocolLineTypes: Set<string> = new Set([
  'clock',
  'uuid',
  'endpoint_override',
  'dialog',
  'vault_encrypt_available',
  'seed',
  'file',
  'service_account',
  'call',
  'dump',
  'key',
  'close_response',
  'fake',
  'start',
  'wait',
  'platform',
  'shortcut',
  'clipboard',
  'tray_quick_translate',
  'settle',
])

const wiredChannels: Set<string> = new Set([
  'app:get-version',
  'app:get-platform',
  'providers:list',
  'provider:switch',
  'settings:get',
  'settings:update',
  'settings:reset',
  'settings:pick-file',
  'secrets:set',
  'secrets:test',
  'translation:translate',
  'translation:cancel',
  'translation:detect',
  'language:list',
  'history:add',
  'history:list',
  'history:search',
  'history:delete',
  'history:clear',
  'history:toggle',
  'document:status',
  'document:pick',
  'document:drop',
  'document:translate',
  'document:reveal',
])

function assertCallShape(caseName: string, index: number, request: Record<string, unknown>): void {
  const id: unknown = request['id']

  expect(
    typeof id === 'number' && Number.isFinite(id),
    `${caseName} line ${String(index + 1)}: call needs a finite numeric id`,
  ).toBe(true)

  const channel: unknown = request['channel']

  expect(
    typeof channel === 'string' && wiredChannels.has(channel),
    `${caseName} line ${String(index + 1)}: unknown channel ${String(channel)}`,
  ).toBe(true)

  const args: unknown = request['args']

  expect(
    args === null || isRecord(args) || Array.isArray(args) || typeof args === 'string',
    `${caseName} line ${String(index + 1)}: call args must be an object, null, sequence array or string`,
  ).toBe(true)
}

function assertFileShape(caseName: string, index: number, request: Record<string, unknown>): void {
  const path: unknown = request['path']

  expect(
    typeof path === 'string' && path.startsWith('docs/') && !path.split('/').includes('..'),
    `${caseName} line ${String(index + 1)}: file path ${String(path)}`,
  ).toBe(true)

  const givenShapes: number = ['text', 'size', 'dir', 'symlink'].filter(
    (shape: string): boolean => request[shape] !== undefined,
  ).length

  expect(
    givenShapes,
    `${caseName} line ${String(index + 1)}: file must give exactly one of text, size, dir, symlink`,
  ).toBe(1)
}

function assertSeedShape(caseName: string, index: number, request: Record<string, unknown>): void {
  const name: unknown = request['name']

  expect(
    typeof name === 'string' && seedableFileNames.has(name),
    `${caseName} line ${String(index + 1)}: seed name ${String(name)}`,
  ).toBe(true)

  const text: unknown = request['text']

  expect(
    typeof text === 'string',
    `${caseName} line ${String(index + 1)}: seed text must be a string`,
  ).toBe(true)
}

function assertServiceAccountShape(
  caseName: string,
  index: number,
  parsed: Record<string, unknown>,
): void {
  const name: unknown = parsed['name']
  const nameUsable: boolean = typeof name === 'string' && name.endsWith('.json') &&
    !name.includes('/') && !name.includes('\\')
  const clientEmail: unknown = parsed['client_email']

  expect(
    nameUsable,
    `${caseName} line ${String(index + 1)}: service_account name ${String(name)}`,
  ).toBe(true)
  expect(
    typeof clientEmail === 'string' && clientEmail !== '',
    `${caseName} line ${String(index + 1)}: service_account client_email ${String(clientEmail)}`,
  ).toBe(true)
}

function assertShortcutShape(
  caseName: string,
  index: number,
  request: Record<string, unknown>,
): void {
  const accelerator: unknown = request['accelerator']

  expect(
    typeof accelerator === 'string' && accelerator.trim() !== '',
    `${caseName} line ${String(index + 1)}: shortcut accelerator ${String(accelerator)}`,
  ).toBe(true)

  expect(
    typeof request['enabled'] === 'boolean',
    `${caseName} line ${String(index + 1)}: shortcut enabled must be a boolean`,
  ).toBe(true)
}

function assertClipboardShape(
  caseName: string,
  index: number,
  request: Record<string, unknown>,
): void {
  const givenShapes: number = ['text', 'fail'].filter(
    (shape: string): boolean => request[shape] !== undefined,
  ).length

  expect(
    givenShapes,
    `${caseName} line ${String(index + 1)}: clipboard must give exactly one of text or fail`,
  ).toBe(1)
}

function assertKeyShape(caseName: string, index: number, request: Record<string, unknown>): void {
  expect(
    typeof request['key'] === 'string' && request['key'] !== '',
    `${caseName} line ${String(index + 1)}: key line needs a key name`,
  ).toBe(true)
}

export function assertRequestLine(caseName: string, index: number, parsed: unknown): void {
  if (!isRecord(parsed)) {
    throw new Error(`${caseName} line ${String(index + 1)}: not a JSON object`)
  }

  const type: unknown = parsed['t']

  expect(
    typeof type === 'string' && protocolLineTypes.has(type),
    `${caseName} line ${String(index + 1)}: unknown request type ${String(type)}`,
  ).toBe(true)

  if (type === 'call' || type === 'start') {
    assertCallShape(caseName, index, parsed)
  }

  if (type === 'file') {
    assertFileShape(caseName, index, parsed)
  }

  if (type === 'seed') {
    assertSeedShape(caseName, index, parsed)
  }

  if (type === 'service_account') {
    assertServiceAccountShape(caseName, index, parsed)
  }

  if (type === 'shortcut') {
    assertShortcutShape(caseName, index, parsed)
  }

  if (type === 'clipboard') {
    assertClipboardShape(caseName, index, parsed)
  }

  if (type === 'key') {
    assertKeyShape(caseName, index, parsed)
  }
}
