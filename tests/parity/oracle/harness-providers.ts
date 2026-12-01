import {
  registerProvider, resetProviderRegistryForTest,
} from '@electron/providers'
import {
  googleProviderDescriptor,
} from '@electron/providers/google/descriptor'
import {
  createGoogleAdapter,
} from '@electron/providers/google/adapter'
import {
  libreTranslateProviderDescriptor,
} from '@electron/providers/libretranslate/descriptor'
import {
  createLibreTranslateAdapter,
} from '@electron/providers/libretranslate/adapter'
import {
  googleProviderSettingsSchema,
  libreTranslateProviderSettingsSchema,
} from '@shared/schemas/provider-settings'
import type {
  ProviderAdapterDeps, ProviderDescriptor,
} from '@shared/providers/descriptor'
import type {
  TranslationProvider,
} from '@shared/providers/contract'
import {
  rewrittenFetch,
} from './network-rewrite'

export const harnessGoogleProviderDescriptor: ProviderDescriptor = {
  ...googleProviderDescriptor,
  createAdapter: (deps: ProviderAdapterDeps<unknown>): TranslationProvider => createGoogleAdapter({
    settings: googleProviderSettingsSchema.parse(deps.settings),
    getSecret: deps.getSecret,
    fetchImpl: rewrittenFetch,
  }),
}

export const harnessLibreTranslateProviderDescriptor: ProviderDescriptor = {
  ...libreTranslateProviderDescriptor,
  createAdapter: (deps: ProviderAdapterDeps<unknown>): TranslationProvider =>
    createLibreTranslateAdapter({
      settings: libreTranslateProviderSettingsSchema.parse(deps.settings),
      getSecret: deps.getSecret,
      fetchImpl: rewrittenFetch,
    }),
}

export function registerHarnessProviders(): void {
  resetProviderRegistryForTest()
  registerProvider(harnessGoogleProviderDescriptor)
  registerProvider(harnessLibreTranslateProviderDescriptor)
}
