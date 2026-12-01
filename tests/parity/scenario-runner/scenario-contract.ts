export interface StepTarget {
  role: string
  name: string
}

export interface FakeRoute {
  match: string
  status: number
  headers: Record<string, string>
  body: unknown
  times: number | null
  delay_ms: number | null
  gzip: boolean
  raw: boolean
}

export type WaitSpec =
  | {
    kind: 'text'
    text: string
  }
  | {
    kind: 'target'
    target: StepTarget
  }

export type ScenarioStep =
  | {
    do: 'launch'
    fresh: boolean
  }
  | {
    do: 'restart'
  }
  | {
    do: 'configure-provider'
    payload: Record<string, unknown>
  }
  | {
    do: 'switch-provider'
    id: string
  }
  | {
    do: 'type'
    into: StepTarget
    text: string
  }
  | {
    do: 'press'
    target: StepTarget
  }
  | {
    do: 'press-key'
    key: string
    modifiers: string[]
  }
  | {
    do: 'select'
    target: StepTarget
    option: string
  }
  | {
    do: 'clipboard-set'
    text: string
  }
  | {
    do: 'pick-file'
    fixture: string
  }
  | {
    do: 'wait-for'
    wait: WaitSpec
  }
  | {
    do: 'expect-text'
    target: StepTarget | null
    text: string
  }
  | {
    do: 'expect-value'
    target: StepTarget
    value: string
  }
  | {
    do: 'expect-enabled'
    target: StepTarget
    enabled: boolean
    reason: string
  }
  | {
    do: 'expect-absent'
    target: StepTarget
  }
  | {
    do: 'expect-history-rows'
    count: number
  }
  | {
    do: 'expect-file-exists'
    name: string
  }

export interface Scenario {
  id: string
  title: string
  spec: string
  sources: string[]
  tags: string[]
  routes: FakeRoute[]
  steps: ScenarioStep[]
}

export class ScenarioLoadError extends Error {
  constructor(message: string) {
    super(`scenario load: ${message}`)
  }
}
