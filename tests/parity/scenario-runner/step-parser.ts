import { ScenarioLoadError } from './scenario-contract'
import type {
  FakeRoute, ScenarioStep, StepTarget, WaitSpec,
} from './scenario-contract'

const stepFields: Record<string, readonly string[]> = {
  launch: ['do', 'fresh'],
  restart: ['do'],
  'configure-provider': ['do', 'payload'],
  'switch-provider': ['do', 'id'],
  type: ['do', 'into', 'text'],
  press: ['do', 'target'],
  'press-key': ['do', 'key', 'modifiers'],
  select: ['do', 'target', 'option'],
  'clipboard-set': ['do', 'text'],
  'pick-file': ['do', 'fixture'],
  'wait-for': ['do', 'target', 'text'],
  'expect-text': ['do', 'target', 'text'],
  'expect-value': ['do', 'target', 'value'],
  'expect-enabled': ['do', 'target', 'enabled', 'reason'],
  'expect-absent': ['do', 'target'],
  'expect-history-rows': ['do', 'count'],
  'expect-file-exists': ['do', 'name'],
}

const routeFields: readonly string[] = [
  'match', 'status', 'headers', 'body', 'times', 'delay_ms', 'gzip', 'raw',
]

function fail(message: string): never {
  throw new ScenarioLoadError(message)
}

export function recordOf(value: unknown, where: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    fail(`${where} must be an object`)
  }

  return value as Record<string, unknown>
}

export function stringOf(value: unknown, where: string): string {
  if (typeof value !== 'string') {
    fail(`${where} must be a string`)
  }

  return value
}

function booleanOf(value: unknown, where: string): boolean {
  if (typeof value !== 'boolean') {
    fail(`${where} must be a boolean`)
  }

  return value
}

function integerOf(value: unknown, where: string, minimum: number): number {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < minimum) {
    fail(`${where} must be an integer >= ${String(minimum)}`)
  }

  return value
}

export function checkKeys(
  candidate: Record<string, unknown>,
  allowed: readonly string[],
  where: string,
): void {
  for (const key of Object.keys(candidate)) {
    if (!allowed.includes(key)) {
      fail(`${where}: unknown field "${key}"`)
    }
  }
}

function parseTarget(value: unknown, where: string): StepTarget {
  const record = recordOf(value, where)
  checkKeys(record, ['role', 'name'], where)

  if (!('role' in record) || !('name' in record)) {
    fail(`${where}: role and name are required`)
  }

  return {
    role: stringOf(record.role, `${where}.role`),
    name: stringOf(record.name, `${where}.name`),
  }
}

function parseOptionalTarget(value: unknown, where: string): StepTarget | null {
  return value === undefined ? null : parseTarget(value, where)
}

export function stringArrayOf(value: unknown, where: string): string[] {
  if (!Array.isArray(value)) {
    fail(`${where} must be an array`)
  }

  return value.map((entry: unknown, index: number): string => {
    return stringOf(entry, `${where}[${String(index)}]`)
  })
}

function headersOf(value: unknown, where: string): Record<string, string> {
  const record = recordOf(value, where)
  const headers: Record<string, string> = {}

  for (const [key, entry] of Object.entries(record)) {
    headers[key] = stringOf(entry, `${where}.${key}`)
  }

  return headers
}

export function parseRoute(value: unknown, where: string): FakeRoute {
  const record = recordOf(value, where)
  checkKeys(record, routeFields, where)
  const match = stringOf(record.match, `${where}.match`)

  if (!match.includes(' ')) {
    fail(`${where}.match must look like "METHOD /path"`)
  }

  const status = integerOf(record.status, `${where}.status`, 100)

  if (status > 599) {
    fail(`${where}.status must be <= 599`)
  }

  const raw = record.raw === undefined ? false : booleanOf(record.raw, `${where}.raw`)

  if (raw === false && !('body' in record)) {
    fail(`${where}.body is required unless raw is true`)
  }

  return {
    match,
    status,
    headers: headersOf(record.headers, `${where}.headers`),
    body: record.body,
    times: record.times === undefined ? null : integerOf(record.times, `${where}.times`, 1),
    delay_ms: record.delay_ms === undefined
      ? null
      : integerOf(record.delay_ms, `${where}.delay_ms`, 0),
    gzip: record.gzip === undefined ? false : booleanOf(record.gzip, `${where}.gzip`),
    raw,
  }
}

function parseWait(candidate: Record<string, unknown>, where: string): WaitSpec {
  const hasTarget = candidate.target !== undefined
  const hasText = candidate.text !== undefined

  if (hasTarget === hasText) {
    fail(`${where}: exactly one of target or text is required`)
  }

  if (hasTarget) {
    return {
      kind: 'target',
      target: parseTarget(candidate.target, `${where}.target`),
    }
  }

  return {
    kind: 'text',
    text: stringOf(candidate.text, `${where}.text`),
  }
}

export function parseStep(value: unknown, index: number): ScenarioStep {
  const where = `step ${String(index)}`
  const record = recordOf(value, where)
  const verb = stringOf(record.do, `${where}.do`)

  if (!(verb in stepFields)) {
    fail(`${where}: unknown verb "${verb}"`)
  }

  checkKeys(record, stepFields[verb] ?? [], where)

  switch (verb) {
    case 'launch':
      return {
        do: 'launch',
        fresh: booleanOf(record.fresh, 'launch.fresh'),
      }
    case 'restart':
      return {
        do: 'restart',
      }
    case 'configure-provider':
      return {
        do: 'configure-provider',
        payload: recordOf(record.payload, 'configure-provider.payload'),
      }
    case 'switch-provider':
      return {
        do: 'switch-provider',
        id: stringOf(record.id, 'switch-provider.id'),
      }
    case 'type':
      return {
        do: 'type',
        into: parseTarget(record.into, 'type.into'),
        text: stringOf(record.text, 'type.text'),
      }
    case 'press':
      return {
        do: 'press',
        target: parseTarget(record.target, 'press.target'),
      }
    case 'press-key':
      return {
        do: 'press-key',
        key: stringOf(record.key, 'press-key.key'),
        modifiers: stringArrayOf(record.modifiers, 'press-key.modifiers'),
      }
    case 'select':
      return {
        do: 'select',
        target: parseTarget(record.target, 'select.target'),
        option: stringOf(record.option, 'select.option'),
      }
    case 'clipboard-set':
      return {
        do: 'clipboard-set',
        text: stringOf(record.text, 'clipboard-set.text'),
      }
    case 'pick-file':
      return {
        do: 'pick-file',
        fixture: stringOf(record.fixture, 'pick-file.fixture'),
      }
    case 'wait-for':
      return {
        do: 'wait-for',
        wait: parseWait(record, where),
      }
    case 'expect-text':
      return {
        do: 'expect-text',
        target: parseOptionalTarget(record.target, 'expect-text.target'),
        text: stringOf(record.text, 'expect-text.text'),
      }
    case 'expect-value':
      return {
        do: 'expect-value',
        target: parseTarget(record.target, 'expect-value.target'),
        value: stringOf(record.value, 'expect-value.value'),
      }
    case 'expect-enabled':
      return {
        do: 'expect-enabled',
        target: parseTarget(record.target, 'expect-enabled.target'),
        enabled: booleanOf(record.enabled, 'expect-enabled.enabled'),
        reason: record.reason === undefined ? '' : stringOf(record.reason, 'expect-enabled.reason'),
      }
    case 'expect-absent':
      return {
        do: 'expect-absent',
        target: parseTarget(record.target, 'expect-absent.target'),
      }
    case 'expect-history-rows':
      return {
        do: 'expect-history-rows',
        count: integerOf(record.count, 'expect-history-rows.count', 0),
      }
    default:
      return {
        do: 'expect-file-exists',
        name: stringOf(record.name, 'expect-file-exists.name'),
      }
  }
}
