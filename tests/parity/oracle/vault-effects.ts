import { AsyncLocalStorage } from 'node:async_hooks'
import { createSecretsVault as createRealSecretsVault } from '@electron/services/secrets/vault'
import type {
  SecretsVault, SecretsVaultInput,
} from '@electron/services/secrets/vault'

export { SECRETS_FILE } from '@electron/services/secrets/vault'

export const VAULT_READ_FIELD: string = 'apiKey'

export interface VaultReadEffectLine {
  t: 'vault_read'
  id: number | null
  provider_id: string
  field: string
}

export type VaultReadReporter = (providerId: string) => void

export interface CallEffects {
  id: number | null
  lines: string[]
}

const callEffects = new AsyncLocalStorage<CallEffects>()

export function runWithCallEffects<T>(
  effects: CallEffects,
  task: () => Promise<T>,
): Promise<T> {
  return callEffects.run(effects, task)
}

export function vaultReadEffectLine(id: number | null, providerId: string): string {
  const effect: VaultReadEffectLine = {
    t: 'vault_read',
    id,
    provider_id: providerId,
    field: VAULT_READ_FIELD,
  }

  return JSON.stringify(effect)
}

export function instrumentVaultSecretReads(
  vault: SecretsVault,
  report: VaultReadReporter,
): SecretsVault {
  return {
    set: vault.set,
    test: vault.test,
    delete: vault.delete,
    getMainOnly: async (providerId: string): Promise<string | null> => {
      report(providerId)

      return vault.getMainOnly(providerId)
    },
  }
}

function reportVaultRead(providerId: string): void {
  const effects: CallEffects | undefined = callEffects.getStore()
  const line: string = vaultReadEffectLine(effects?.id ?? null, providerId)

  if (effects === undefined) {
    process.stdout.write(`${line}\n`)

    return
  }

  effects.lines.push(line)
}

export function createSecretsVault(input: SecretsVaultInput): SecretsVault {
  return instrumentVaultSecretReads(createRealSecretsVault(input), reportVaultRead)
}
