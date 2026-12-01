import {
  defineConfig,
} from '@playwright/test'
import { fileURLToPath } from 'node:url'
import {
  dirname, resolve,
} from 'node:path'
import {
  actionTimeout, matrixTimeout, stepTimeout,
} from './timeouts'

const runnerDir: string = dirname(fileURLToPath(import.meta.url))

export default defineConfig({
  testDir: runnerDir,
  testMatch: ['scenarios.e2e.ts'],
  timeout: matrixTimeout,
  fullyParallel: false,
  workers: 1,
  reporter: 'list',
  use: {
    trace: 'off',
    video: 'off',
    screenshot: 'off',
    actionTimeout,
    navigationTimeout: stepTimeout,
  },
  outputDir: resolve(runnerDir, '.scenario-artifacts'),
})
