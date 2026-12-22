// The sidebar's list of repositories and their Yard Logs in a headless Chromium. It shares the page
// server and the Yard Logs of `page.spec.js` and writes nothing to them. Each test starts at the
// page's own address, which shows no Yard Log and so no panel of what waits over the list.

import { expect, test } from '@playwright/test';

import { repositoryOf, setup } from './yard.js';

test('choosing a listed branch opens its Yard Log at its own address', async ({ page }) => {
  await page.goto(setup.url);
  const repository = repositoryOf(page, setup.tree);
  await repository.locator('> summary').click();
  await repository.locator('.log-item a', { hasText: setup.branch }).click();
  await expect(page.locator('#log-title')).toBeVisible();
  expect(new URLSearchParams(new URL(page.url()).hash.slice(1)).get('tree')).toBe(setup.tree);
});

test('a repository shows its Yard Logs once the person opens it, each with its total time, and is open again after a reload', async ({ page }) => {
  await page.goto(setup.url);
  const repository = repositoryOf(page, setup.tree);
  const item = repository.locator('> .logs > .log-item');
  // The browser keeps a fold just after it is drawn: a test reloads faster than a person can.
  const kept = () => page.evaluate(() => localStorage.getItem('yard.repositories'));
  await expect(repository).toBeVisible();
  await expect(item).toBeHidden();
  await repository.locator('> summary').click();
  await expect(item.locator('.total')).toBeVisible();
  await expect.poll(kept).toContain(setup.tree);
  await page.reload();
  await expect(item).toBeVisible();
  await repository.locator('> summary').click();
  await expect(item).toBeHidden();
  await expect.poll(kept).toBeNull();
  await page.reload();
  await expect(repository).toBeVisible();
  await expect(item).toBeHidden();
});

test('the inherited Yard Logs are folded beneath their count under the repository, listed when opened, filtered, and kept open', async ({ page }) => {
  await page.goto(setup.url);
  await repositoryOf(page, setup.tree).locator('> summary').click();
  const fold = page.locator('#side details.inherited');
  await expect(fold.locator('summary')).toHaveText('Inherited (2)');
  await expect(fold).not.toHaveAttribute('open', '');
  await expect(page.locator('#side .log-item.is-inherited')).toHaveCount(0);
  await fold.locator('summary').click();
  const items = fold.locator('.log-item.is-inherited');
  await expect(items).toHaveCount(2);
  await fold.locator('.inherited-filter').fill('LAMP');
  await expect(items).toHaveCount(1);
  await expect(items.locator('.branch')).toHaveText('old/lamp');
  await page.reload();
  await expect(fold).toHaveAttribute('open', '');
  await expect(items).toHaveCount(2);
  await items.locator('a', { hasText: 'old/desk' }).click();
  await expect(page.locator('#log-title')).toHaveText('old/desk');
  await page.evaluate(() => localStorage.removeItem('yard.inherited'));
});
