import { writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { app } from './electron-stub'
import { SETTINGS_FILE } from '@electron/services/settings/store'
import { SECRETS_FILE } from '@electron/services/secrets/vault'

const seedableNames: readonly string[] = [SETTINGS_FILE, SECRETS_FILE]

export function isSeedableName(name: string): boolean {
  return seedableNames.includes(name)
}

export async function seedDataFile(name: string, text: string): Promise<void> {
  await writeFile(join(app.getPath('userData'), name), text, 'utf8')
}
