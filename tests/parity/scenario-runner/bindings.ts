import type {
  StepTarget,
} from './loader'

export interface AppBinding {
  targets: Record<string, StepTarget>
  texts: Record<string, string>
}

export const FAKE_ORIGIN_TOKEN: string = '<fake>'

const emptyBinding: AppBinding = {
  targets: {},
  texts: {},
}

function stringRecordOf(value: unknown, where: string): Record<string, string> {
  const record: Record<string, string> = {}

  if (value === undefined || value === null) {
    return record
  }

  if (typeof value !== 'object' || Array.isArray(value)) {
    throw new Error(`binding: ${where} must be an object`)
  }

  for (const [key, entry] of Object.entries(value as Record<string, unknown>)) {
    if (typeof entry !== 'string') {
      throw new Error(`binding: ${where}.${key} must be a string`)
    }

    record[key] = entry
  }

  return record
}

function targetRecordOf(value: unknown): Record<string, StepTarget> {
  const record: Record<string, StepTarget> = {}

  if (value === undefined || value === null) {
    return record
  }

  if (typeof value !== 'object' || Array.isArray(value)) {
    throw new Error('binding: targets must be an object')
  }

  for (const [key, entry] of Object.entries(value as Record<string, unknown>)) {
    if (typeof entry !== 'object' || entry === null) {
      throw new Error(`binding: targets.${key} must be an object`)
    }

    const candidate = entry as Record<string, unknown>

    if (typeof candidate.role !== 'string' || typeof candidate.name !== 'string') {
      throw new Error(`binding: targets.${key} needs string role and name`)
    }

    record[key] = {
      role: candidate.role,
      name: candidate.name,
    }
  }

  return record
}

export function parseBinding(jsonText: string): AppBinding {
  const parsed: unknown = JSON.parse(jsonText)

  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    throw new Error('binding: root must be an object')
  }

  const record = parsed as Record<string, unknown>

  for (const key of Object.keys(record)) {
    if (key !== 'targets' && key !== 'texts') {
      throw new Error(`binding: unknown section "${key}"`)
    }
  }

  return {
    targets: targetRecordOf(record.targets),
    texts: stringRecordOf(record.texts, 'texts'),
  }
}

export function loadBinding(jsonText: string | null): AppBinding {
  return jsonText === null ? emptyBinding : parseBinding(jsonText)
}

export function resolveTarget(binding: AppBinding, target: StepTarget): StepTarget {
  const mapped: StepTarget | undefined = binding.targets[`${target.role}|${target.name}`]

  return mapped ?? target
}

export function resolveText(binding: AppBinding, text: string): string {
  return binding.texts[text] ?? text
}

export function withFakeOrigin(text: string, fakeOrigin: string): string {
  return text.split(FAKE_ORIGIN_TOKEN).join(fakeOrigin)
}

export function rewriteProviderPayload(
  payload: Record<string, unknown>,
  fakeOrigin: string,
): Record<string, unknown> {
  const patched: Record<string, unknown> = JSON.parse(withFakeOrigin(
    JSON.stringify(payload),
    fakeOrigin,
  )) as Record<string, unknown>
  const providers: unknown = patched.providers

  if (typeof providers === 'object' && providers !== null && !Array.isArray(providers)) {
    const libreEntry: unknown = (providers as Record<string, unknown>).libretranslate

    if (typeof libreEntry === 'object' && libreEntry !== null && !Array.isArray(libreEntry)) {
      (libreEntry as Record<string, unknown>).endpoint = fakeOrigin
    }
  }

  return patched
}
