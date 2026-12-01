export interface StubKeyEvent {
  keycode: number
  metaKey: boolean
  ctrlKey: boolean
  altKey: boolean
  shiftKey: boolean
}

type KeydownListener = (event: StubKeyEvent) => void

const keydownListeners: KeydownListener[] = []

let hookStarts: number = 0

export const UiohookKey: Readonly<Record<string, unknown>> = {
  A: 30,
  B: 48,
  C: 46,
  D: 32,
  E: 18,
  F: 33,
  G: 34,
  H: 35,
  I: 23,
  J: 36,
  K: 37,
  L: 38,
  M: 50,
  N: 49,
  O: 24,
  P: 25,
  Q: 16,
  R: 19,
  S: 31,
  T: 20,
  U: 22,
  V: 47,
  W: 17,
  X: 45,
  Y: 21,
  Z: 44,
  F1: 59,
  F2: 60,
  F3: 61,
  F4: 62,
  F5: 63,
  F6: 64,
  F7: 65,
  F8: 66,
  F9: 67,
  F10: 68,
  F11: 87,
  F12: 88,
}

export const uIOhook = {
  on: (event: 'keydown', listener: KeydownListener): void => {
    if (event === 'keydown') {
      keydownListeners.push(listener)
    }
  },
  off: (event: 'keydown', listener: KeydownListener): void => {
    if (event !== 'keydown') {
      return
    }

    const index: number = keydownListeners.indexOf(listener)

    if (index !== -1) {
      keydownListeners.splice(index, 1)
    }
  },
  start: (): void => {
    hookStarts += 1
  },
  stop: (): void => {
    if (hookStarts > 0) {
      hookStarts -= 1
    }
  },
}

export function deliverKeyEvent(event: StubKeyEvent): void {
  for (const listener of keydownListeners.slice()) {
    listener(event)
  }
}

export function attachedKeydownObserverCount(): number {
  return keydownListeners.length
}

export function hookStartCount(): number {
  return hookStarts
}

export function resetUiohookStub(): void {
  keydownListeners.length = 0
  hookStarts = 0
}
