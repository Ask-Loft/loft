// What a change leaves in place on an open page, in a headless Chromium. It shares the page server
// and the Yard Logs of `page.spec.js`, and writes to a stage of its own.

import { expect, test } from '@playwright/test';

import { address, otherAddress, write, writeOther } from './yard.js';

/** Live changes reach an open page within this many milliseconds. */
const LIVE = 2000;

const CHART = '```mermaid\nsequenceDiagram\n  Reader->>Shelf: asks for a book\n  Shelf-->>Reader: gives it\n```';

/** Opens the page at the block `block`, without the panel of what waits. */
async function openAt(page, block) {
  await page.goto(address(block));
  await expect(page.locator(`.stage-pane #block-${block}`)).toBeVisible();
  const waiting = page.locator('dialog.modal[data-modal="waiting"]');
  if (await waiting.isVisible()) await waiting.getByRole('button', { name: 'Close' }).click();
}

test('a block revised is drawn anew and nothing else on the page: a diagram beside it, the text selected and the focus stay', async ({ page }) => {
  write([
    { id: 'repaint', kind: 'stage', title: 'Draw what changed', status: 'planned' },
    { id: 'quiet', kind: 'note', stage: 'repaint', title: 'Left alone', markdown: `The reader is in the middle of this sentence.\n\n${CHART}` },
    { id: 'moving', kind: 'note', stage: 'repaint', title: 'Written again', markdown: 'First.' },
  ]);
  await openAt(page, 'quiet');
  await expect(page.locator('#block-quiet .diagram svg')).toBeVisible({ timeout: 10_000 });
  await page.locator('#block-quiet .diagram-expand').focus();
  await page.evaluate(() => {
    getSelection()?.selectAllChildren(/** @type {Element} */ (document.querySelector('#block-quiet .prose p')));
    const drawn = /** @type {any} */ (window);
    drawn.focused = document.activeElement;
    drawn.added = [];
    new MutationObserver((records) => {
      for (const { addedNodes } of records) for (const node of addedNodes) drawn.added.push(/** @type {Element} */ (node).id || /** @type {Element} */ (node).className || node.nodeName);
    }).observe(document.body, { childList: true, subtree: true });
  });
  write([{ id: 'moving', kind: 'note', stage: 'repaint', title: 'Written again', markdown: 'Second.' }]);
  await expect(page.locator('#block-moving .prose').first()).toContainText('Second.', { timeout: LIVE });
  const after = await page.evaluate(() => {
    const drawn = /** @type {any} */ (window);
    return { added: drawn.added, focused: document.activeElement === drawn.focused, selected: String(getSelection()) };
  });
  expect(after).toEqual({ added: ['block-moving'], focused: true, selected: 'The reader is in the middle of this sentence.' });
});

test('another Yard Log opened is drawn whole, and nothing of the one left stays on the page', async ({ page }) => {
  writeOther([
    { id: 'repaint', kind: 'stage', title: 'Draw what changed', status: 'planned' },
    { id: 'elsewhere', kind: 'note', stage: 'repaint', title: 'In the other tree', markdown: 'Another Yard Log.' },
  ]);
  await openAt(page, 'quiet');
  await page.evaluate(() => {
    for (const node of document.querySelectorAll('#head *, #log *')) /** @type {any} */ (node).isLeft = true;
  });
  await page.evaluate((hash) => { location.hash = hash; }, `${new URL(otherAddress()).hash}&block=elsewhere`);
  await expect(page.locator('#block-elsewhere')).toBeVisible();
  expect(await page.evaluate(() => [...document.querySelectorAll('#head *, #log *')].filter((node) => /** @type {any} */ (node).isLeft).length)).toBe(0);
});
