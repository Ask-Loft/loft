// An Assembly on the Yard page in a headless Chromium, served by `loft yard serve`: the Rust test
// walks it from Order to Specify, its intent rejected once with a reason and agreed at its second
// version and its spec diff sent for approval, with a request counted in each of its cycles. The
// tests share that Assembly and run in order: the first approves its spec diff on the page.

import { expect, test } from '@playwright/test';

import { setup, write } from './yard.js';

/** Live changes reach an open page within this many milliseconds. */
const LIVE = 2000;

/** The Requirement of the Reading List labeled RQ-2, which the tree's specification holds. */
const REQUIREMENT = '00000000-0000-4000-8000-00000000002b';

/** The page's address of the Assembly, at `station` where one is given. */
function at(station) {
  const query = new URLSearchParams({ assembly: setup.assembly });
  if (station) query.set('station', station);
  return `${setup.url}#${query}`;
}

/** The panel of what waits on the person. */
function waitingModal(page) {
  return page.locator('dialog.modal[data-modal="waiting"]');
}

/** Whether the page scrolls sideways. */
function scrollsSideways(page) {
  return page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
}

test('the intent stands agreed above the record with its rejected version, and the spec diff waits whole with the bar that approves it in place, in no panel', async ({ page }) => {
  await page.goto(at());
  const intent = page.locator('.document.intent');
  await expect(intent.locator('.document-state')).toContainText('Agreed ');
  await expect(intent.locator('.document-body > .prose > p').first()).toHaveText('Readers keep a shelf of books.');
  await intent.getByRole('button', { name: 'Show the whole intent' }).click();
  await intent.locator('.earlier-versions > summary').click();
  await expect(intent.locator('.earlier-versions li')).toContainText('Rejected by ');
  await expect(intent.locator('.earlier-versions li q')).toHaveText('Say who shares it.');
  const diff = page.locator('.document.spec-diff');
  await expect(diff.locator('.document-state')).toContainText('Waits on your approval');
  await expect(diff).toHaveClass(/is-whole/);
  const bar = diff.locator('.decision-bar');
  await bar.getByRole('button', { name: 'Reject…' }).click();
  await bar.locator('.rejection textarea').fill('Keep the import apart.');
  await bar.getByRole('button', { name: 'Cancel' }).click();
  await bar.getByRole('button', { name: 'Reject…' }).click();
  await expect(bar.locator('.rejection textarea')).toHaveValue('Keep the import apart.');
  await bar.getByRole('button', { name: 'Cancel' }).click();
  await bar.getByRole('button', { name: 'Approve' }).click();
  await expect(diff.locator('.document-state')).toContainText('Approved ', { timeout: LIVE });
  await expect(page.locator('.station-record-title')).toContainText('Build', { timeout: LIVE });
  await expect(waitingModal(page)).toBeHidden();
});

test("a cycle's head says how it ended, and its tokens open the costs at that cycle, marked in view through a reload", async ({ page }) => {
  await page.goto(at('order'));
  const head = page.locator('.cycle-head');
  await expect(head.locator('.cycle-facts')).toContainText('Ended as intent-agreed passed by ');
  await expect(head.locator('.cycle-tokens')).toContainText('Tokens: 1 input, 1 cache read, 1 cache write, 1 output');
  await head.getByRole('button', { name: 'See the costs' }).click();
  const costs = page.locator('#costs');
  await expect(costs).toBeVisible();
  const picked = costs.locator('tr.is-picked');
  await expect(picked).toHaveCount(1);
  await expect(picked).toBeInViewport();
  await expect(costs.locator('tbody[data-by="station"] tr:not(.group) th').first()).toHaveText('Order');
  await page.reload();
  await expect(page.locator('#costs tr.is-picked')).toBeInViewport();
});

test("an Assembly's address shows its record through a reload while the list of Yard Logs comes a second late, as from a page server of many trees", async ({ page }) => {
  // Each read of the list takes a second, so that the read the page server's greeting begins
  // overtakes the one the page began as it opened.
  await page.route('**/api/trees', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 1000));
    await route.continue();
  });
  for (const opened of [() => page.goto(at()), () => page.reload()]) {
    await opened();
    await expect(page.locator('.station-record-title')).toBeVisible({ timeout: 5000 });
    await expect(page.locator('.unreadable')).toHaveCount(0);
  }
});

test('picking a station folds the intent and the spec diff to their openings, and picking it again folds the one the person showed whole', async ({ page }) => {
  await page.goto(at());
  const intent = page.locator('.document.intent');
  const diff = page.locator('.document.spec-diff');
  await expect(intent).not.toHaveClass(/is-whole/);
  await expect(diff).not.toHaveClass(/is-whole/);
  await diff.getByRole('button', { name: 'Show the whole spec diff' }).click();
  await expect(diff).toHaveClass(/is-whole/);
  await expect(diff.getByRole('button', { name: 'Show only its opening' })).toBeVisible();
  const order = page.locator('.station-pick', { hasText: 'Order' });
  await order.click();
  await expect(diff).not.toHaveClass(/is-whole/);
  await intent.getByRole('button', { name: 'Show the whole intent' }).click();
  await expect(intent).toHaveClass(/is-whole/);
  await order.click();
  await expect(intent).not.toHaveClass(/is-whole/);
});

/** The box of the dialog that `control` opens to pause or to send back, once canceled again. */
async function holdBox(page, control) {
  await page.locator(control).click();
  const dialog = page.locator('dialog.modal[data-modal="assembly-hold"]');
  await expect(dialog).toBeVisible();
  const box = await dialog.boundingBox();
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toBeHidden();
  return box;
}

test("pausing and sending back ask in a dialog centered over the page, from 40 to 60 percent of the window wide and at most 60 percent high, and across a phone's width within a margin", async ({ page }) => {
  for (const [width, height] of [[1024, 768], [1440, 900], [1920, 1080]]) {
    await page.setViewportSize({ width, height });
    await page.goto(at());
    for (const control of ['#assembly-pause', '#assembly-back']) {
      const box = await holdBox(page, control);
      const where = `${control} in a window of ${width} by ${height}`;
      expect(box.width, where).toBeGreaterThanOrEqual(width * 0.4 - 1);
      expect(box.width, where).toBeLessThanOrEqual(width * 0.6 + 1);
      expect(box.height, where).toBeLessThanOrEqual(height * 0.6 + 1);
      expect(Math.abs(box.x - (width - box.x - box.width)), where).toBeLessThanOrEqual(2);
      expect(Math.abs(box.y - (height - box.y - box.height)), where).toBeLessThanOrEqual(2);
    }
  }
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(at());
  await page.getByRole('button', { name: 'Fold the sidebar' }).click();
  const box = await holdBox(page, '#assembly-back');
  expect(box.x).toBeGreaterThan(0);
  expect(box.x).toBeLessThanOrEqual(24);
  expect(Math.abs(box.x + box.width - (390 - box.x))).toBeLessThanOrEqual(1);
});

test("a label in the plan leads to the node's row of the spec diff and a criterion there to its task in Build's record, each in view and marked, and the browser's back control returns", async ({ page }) => {
  const plan = { id: 'plan', kind: 'plan', stage: 'build', title: 'Build the shelf', gate: 'plan-approved', markdown: 'First RQ-2.' };
  const task = { id: 'store', kind: 'task', stage: 'build', title: 'Store the shelf', state: 'open', detail: 'One table.', serves: [REQUIREMENT] };
  write([plan, task]);
  await page.goto(at('build'));
  const row = page.locator('.task-item', { hasText: 'Store the shelf' });
  await page.locator('.plan-item > details > summary').click();
  await page.locator('.plan-words .node-link').click();
  const marked = page.locator('.criteria-list .is-marked');
  await expect(marked.locator('h4')).toBeInViewport();
  await expect(marked).toHaveAttribute('id', `node-${REQUIREMENT}`);
  await expect(page).toHaveURL(new RegExp(`node=${REQUIREMENT}`));
  await marked.locator('.criterion-link').first().click();
  await expect(page.locator('.task-item.is-picked')).toHaveCount(1);
  await expect(row).toHaveClass(/is-picked/);
  await expect(row.locator('summary').first()).toBeInViewport();
  await page.goBack();
  await expect(marked.locator('h4')).toBeInViewport();
  await page.reload();
  await expect(marked.locator('h4')).toBeInViewport();
});

test('at the width of a phone, the record and the costs fit the window and the page never scrolls sideways', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(at('order'));
  // In a narrow window the open sidebar lies over the page; the person folds it to read.
  await page.getByRole('button', { name: 'Fold the sidebar' }).click();
  await expect(page.locator('.cycle-head')).toBeVisible();
  expect(await scrollsSideways(page)).toBe(false);
  await page.locator('.cycle-head').getByRole('button', { name: 'See the costs' }).click();
  await expect(page.locator('#costs')).toBeVisible();
  expect(await scrollsSideways(page)).toBe(false);
});
