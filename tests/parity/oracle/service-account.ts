import { generateKeyPairSync } from 'node:crypto'
import type { KeyPairSyncResult } from 'node:crypto'
import { writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { app } from './electron-stub'
import { registerFakeJwtPublicKey } from './fake-client'

const serviceAccountCredentialType: string = 'service_account'
const credentialsFileSuffix: string = '.json'

export function isServiceAccountFileName(name: string): boolean {
  return name.endsWith(credentialsFileSuffix) &&
    !name.includes('/') &&
    !name.includes('\\')
}

function generateServiceAccountKeyPair(): KeyPairSyncResult<string, string> {
  const generated = generateKeyPairSync('rsa', {
    modulusLength: 2048,
  })

  return {
    privateKey: generated.privateKey.export({
      type: 'pkcs8',
      format: 'pem',
    }).toString(),
    publicKey: generated.publicKey.export({
      type: 'spki',
      format: 'pem',
    }).toString(),
  }
}

export async function writeServiceAccountCredentials(
  name: string,
  clientEmail: string,
): Promise<void> {
  const keyPair: KeyPairSyncResult<string, string> = generateServiceAccountKeyPair()

  await writeFile(join(app.getPath('userData'), name), JSON.stringify({
    type: serviceAccountCredentialType,
    client_email: clientEmail,
    private_key: keyPair.privateKey,
  }), 'utf8')

  await registerFakeJwtPublicKey(keyPair.publicKey)
}
