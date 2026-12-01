import { emitEffectLine } from './call-effects'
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
  emitEffectLine(
    (id: number | null): string => vaultReadEffectLine(id, providerId),
  )
}

export function createSecretsVault(input: SecretsVaultInput): SecretsVault {
  return instrumentVaultSecretReads(createRealSecretsVault(input), reportVaultRead)
}
