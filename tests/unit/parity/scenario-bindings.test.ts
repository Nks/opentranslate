import {
  describe, expect, it,
} from 'vitest'
import {
  loadBinding, parseBinding, resolveTarget, resolveText, withFakeOrigin,
} from '@tests/parity/scenario-runner/bindings.ts'
import type {
  AppBinding,
} from '@tests/parity/scenario-runner/bindings.ts'
import type {
  StepTarget,
} from '@tests/parity/scenario-runner/loader.ts'

const original: StepTarget = {
  role: 'button',
  name: 'Hide window to tray',
}

describe('app bindings', () => {
  it('loads an empty binding file unchanged', () => {
    const binding: AppBinding = parseBinding('{"targets":{},"texts":{}}')

    expect(Object.keys(binding.targets)).toHaveLength(0)
    expect(resolveTarget(binding, original)).toEqual(original)
    expect(resolveText(binding, 'Saved')).toBe('Saved')
  })

  it('falls back to the empty binding when no file exists', () => {
    expect(loadBinding(null).targets).toEqual({})
  })

  it('maps targets and texts when the app words differ', () => {
    const binding: AppBinding = parseBinding(JSON.stringify({
      targets: {
        'button|Hide window to tray': {
          role: 'button',
          name: 'Hide to Menu Bar',
        },
      },
      texts: {
        'Hide to tray or quit?': 'Hide to menu bar or quit?',
      },
    }))

    expect(resolveTarget(binding, original)).toEqual({
      role: 'button',
      name: 'Hide to Menu Bar',
    })
    expect(resolveText(binding, 'Hide to tray or quit?')).toBe('Hide to menu bar or quit?')
    expect(resolveTarget(binding, {
      role: 'button',
      name: 'Other',
    })).toEqual({
      role: 'button',
      name: 'Other',
    })
  })

  it('rejects malformed binding shapes', () => {
    expect(() => parseBinding('[]')).toThrow(/root must be an object/)
    expect(() => parseBinding('{"selectors":{}}')).toThrow(/unknown section/)
    expect(() => parseBinding('{"texts":{"a":1}}')).toThrow(/must be a string/)
    expect(() => parseBinding('{"targets":{"a":{"role":"button"}}}')).toThrow(/role and name/)
  })

  it('replaces every fake origin token', () => {
    expect(withFakeOrigin(
      'url <fake> and <fake> again',
      'http://127.0.0.1:9',
    )).toBe('url http://127.0.0.1:9 and http://127.0.0.1:9 again')
    expect(withFakeOrigin('no token', 'http://x')).toBe('no token')
  })
})
