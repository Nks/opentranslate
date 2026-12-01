import { emitEffectLine } from './call-effects'

export interface RevealEffectLine {
  t: 'reveal'
  id: number | null
  path: string
}

export function revealEffectLine(id: number | null, revealedPath: string): string {
  const line: RevealEffectLine = {
    t: 'reveal',
    id,
    path: revealedPath,
  }

  return JSON.stringify(line)
}

export function reportRevealedPath(revealedPath: string): void {
  emitEffectLine(
    (id: number | null): string => revealEffectLine(id, revealedPath),
  )
}
