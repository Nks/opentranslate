import {
  expect,
} from '@playwright/test'
import type {
  Locator, Page,
} from '@playwright/test'
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import {
  resolveTarget, resolveText, withFakeOrigin,
} from './bindings'
import type {
  AppBinding,
} from './bindings'
import type {
  StepTarget, WaitSpec,
} from './loader'
import { stepTimeout } from './timeouts'

type SupportedRole = Parameters<Page['getByRole']>[0]

interface HistoryBridge {
  api: {
    history: {
      list: (input: {
        limit?: number
      }) => Promise<unknown[]>
    }
  }
}

const historyRowsButton: StepTarget = {
  role: 'button',
  name: 'Reopen in editor',
}

function boundText(binding: AppBinding, fakeOrigin: string, text: string): string {
  return withFakeOrigin(resolveText(binding, text), fakeOrigin)
}

export function targetLocator(
  page: Page,
  binding: AppBinding,
  fakeOrigin: string,
  target: StepTarget,
): Locator {
  const mapped: StepTarget = resolveTarget(binding, target)
  const name: string = withFakeOrigin(mapped.name, fakeOrigin)

  if (mapped.role === 'text') {
    return page.getByText(name).or(
      page.getByLabel(name).or(page.getByPlaceholder(name)),
    )
  }

  if (mapped.role === 'textbox') {
    return page.getByRole('textbox', {
      name,
      exact: true,
    }).or(page.getByLabel(name, {
      exact: true,
    }))
  }

  return page.getByRole(mapped.role as SupportedRole, {
    name,
    exact: true,
  })
}

export function pageText(
  page: Page,
  binding: AppBinding,
  fakeOrigin: string,
  text: string,
): Locator {
  const expected: string = boundText(binding, fakeOrigin, text)

  return page.getByText(expected).or(page.getByPlaceholder(expected))
}

export async function waitForSpec(
  page: Page,
  binding: AppBinding,
  fakeOrigin: string,
  wait: WaitSpec,
): Promise<void> {
  const locator: Locator = wait.kind === 'text'
    ? pageText(page, binding, fakeOrigin, wait.text).first()
    : targetLocator(page, binding, fakeOrigin, wait.target).first()

  await expect(locator).toBeVisible({
    timeout: stepTimeout,
  })
}

export async function expectTextAt(
  page: Page,
  binding: AppBinding,
  fakeOrigin: string,
  target: StepTarget | null,
  text: string,
): Promise<void> {
  const expected: string = boundText(binding, fakeOrigin, text)

  if (target === null) {
    await expect(pageText(page, binding, fakeOrigin, text).first()).toBeVisible({
      timeout: stepTimeout,
    })

    return
  }

  await expect(targetLocator(page, binding, fakeOrigin, target).first()).toContainText(expected, {
    timeout: stepTimeout,
  })
}

export async function expectValueOf(
  page: Page,
  binding: AppBinding,
  fakeOrigin: string,
  target: StepTarget,
  value: string,
): Promise<void> {
  const expected: string = boundText(binding, fakeOrigin, value)
  const locator: Locator = targetLocator(page, binding, fakeOrigin, target).first()

  if (target.role === 'combobox') {
    await expect(locator).toHaveText(expected, {
      timeout: stepTimeout,
    })

    return
  }

  if (target.role === 'textbox') {
    await expect.poll(async (): Promise<boolean> => {
      const value: string = await locator.inputValue()

      return value === expected || await locator.getAttribute('placeholder') === expected
    }, {
      timeout: stepTimeout,
    }).toBe(true)

    return
  }

  await expect(locator).toHaveValue(expected, {
    timeout: stepTimeout,
  })
}

export async function expectEnabledState(
  page: Page,
  binding: AppBinding,
  fakeOrigin: string,
  target: StepTarget,
  enabled: boolean,
  reason: string,
): Promise<void> {
  const locator: Locator = targetLocator(page, binding, fakeOrigin, target).first()

  if (enabled) {
    await expect(locator).toBeEnabled({
      timeout: stepTimeout,
    })

    return
  }
  await expect(locator).toBeDisabled({
    timeout: stepTimeout,
  })

  if (reason.length === 0) {
    return
  }
  const expectedReason: string = boundText(binding, fakeOrigin, reason)
  const title: string | null = await locator.getAttribute('title')
  const reasonInText: boolean = await page.getByText(expectedReason).first().isVisible()
  const reasonShown: boolean = title === expectedReason || reasonInText

  expect(reasonShown, `disabled reason "${expectedReason}" shown nowhere`).toBe(true)
}

export async function expectAbsentTarget(
  page: Page,
  binding: AppBinding,
  fakeOrigin: string,
  target: StepTarget,
): Promise<void> {
  await expect(targetLocator(page, binding, fakeOrigin, target)).toHaveCount(0, {
    timeout: stepTimeout,
  })
}

export async function expectHistoryRowCount(
  page: Page,
  binding: AppBinding,
  fakeOrigin: string,
  count: number,
): Promise<void> {
  const historyOpen: boolean = await page.getByRole('heading', {
    name: 'History',
    exact: true,
  }).first().isVisible()

  if (historyOpen) {
    await expect(targetLocator(page, binding, fakeOrigin, historyRowsButton)).toHaveCount(count, {
      timeout: stepTimeout,
    })

    return
  }
  await expect.poll(async (): Promise<number> => page.evaluate(async (): Promise<number> => {
    const bridge: HistoryBridge = globalThis as unknown as HistoryBridge
    const rows: unknown[] = await bridge.api.history.list({
      limit: 1000,
    })

    return rows.length
  }), {
    timeout: stepTimeout,
  }).toBe(count)
}

export async function expectFileAt(directory: string, name: string): Promise<void> {
  await expect.poll(async (): Promise<boolean> => existsSync(join(directory, name)), {
    timeout: stepTimeout,
  }).toBe(true)
}
