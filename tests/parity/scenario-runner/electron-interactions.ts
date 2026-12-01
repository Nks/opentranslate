import {
  expect,
} from '@playwright/test'
import type {
  Locator, Page,
} from '@playwright/test'
import {
  actionTimeout, stepTimeout,
} from './timeouts'

export async function openAndPick(
  page: Page,
  control: Locator,
  optionName: string,
): Promise<void> {
  const optionLocator: Locator = page.getByRole('option', {
    name: optionName,
    exact: true,
  }).first()

  if (await control.getAttribute('aria-expanded') !== 'true') {
    await control.click({
      timeout: actionTimeout,
    })
  }

  await expect(optionLocator).toBeVisible({
    timeout: stepTimeout,
  })
  await optionLocator.click({
    timeout: actionTimeout,
  })
}

export function keyCombination(key: string, modifiers: string[]): string {
  const parts: string[] = modifiers
    .map((modifier: string): string => modifier === 'CommandOrControl'
      ? 'Control'
      : modifier)

  parts.push(key)

  return parts.join('+')
}

export async function clickFilePicker(page: Page): Promise<void> {
  const documentButton: Locator = page.getByRole('button', {
    name: 'Choose',
  })

  if (await documentButton.first().isVisible()) {
    await documentButton.first().click({
      timeout: actionTimeout,
    })

    return
  }

  await page.getByRole('button', {
    name: 'Browse',
  }).first().click({
    timeout: actionTimeout,
  })
}
