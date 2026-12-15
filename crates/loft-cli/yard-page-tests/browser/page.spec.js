// The Yard page in a headless Chromium, served by `loft yard serve`, while an agent writes to
// Yard Log and the person answers in the terminal through the same `loft`. The tests share one
// Yard Log and run in order: each adds what it needs to what the ones before it left.

import { expect, test } from '@playwright/test';

import { atEpoch, address, answerInTerminal, unmeasuredCodexTotals, postAsMod, read, sendAs, setup, since, withdraw, write, unservedAddress, otherAddress, writeOther, writeUnserved } from './yard.js';

/** Live changes reach an open page within this many milliseconds. */
const LIVE = 2000;

/** A question `id` sent to the person, under the stage `shape`. */
function ask(id, prompt) {
  write(
    [{ id, kind: 'question', stage: 'shape', prompt, header: id, options: [{ label: 'Red', recommended: true }, { label: 'Blue' }] }],
    ['--send'],
  );
}

/** An approval `id` sent to the person, under the stage `shape`; gives the submission's key. */
function approval(id, title) {
  return write([{ id, kind: 'approval', stage: 'shape', title, markdown: `May I ${title.toLowerCase()}?` }], ['--send']).submission;
}

/** The panel of what waits on the person. */
function waitingModal(page) {
  return page.locator('dialog.modal[data-modal="waiting"]');
}

/** Closes the panel of what waits, as the person does to see the whole page. */
async function closeWaiting(page) {
  await waitingModal(page).getByRole('button', { name: 'Close' }).click();
  await expect(waitingModal(page)).toBeHidden();
}

/** Selects all of the element `selector` finds, found and selected at once, and gives the text a copy of the selection holds. */
function copiedText(page, selector) {
  return page.evaluate((at) => {
    const element = document.querySelector(at);
    if (!element) return null;
    getSelection()?.selectAllChildren(element);
    return getSelection()?.toString() ?? null;
  }, selector);
}

/** Keeps the page from hearing of changes, so that it shows what it loaded until it loads again. */
async function deaf(page) {
  await page.route('**/api/stream', (route) => route.abort());
}

/** The button that folds the stage `id` in the list, and opens it. */
function foldOf(page, id) {
  return page.locator(`#row-${id} .fold-button`);
}

/** Chooses the stage `id` in the list, so that the pane shows it. */
async function chooseStage(page, id) {
  await page.locator(`#row-${id} .stage-choose`).click();
  await expect(page.locator(`.stage-pane #block-${id}`)).toBeVisible();
}

test('in the list, the active stage is open to its blocks and the planned one folded, and the person folds and opens each', async ({ page }) => {
  await page.goto(address());
  await closeWaiting(page);
  const shape = foldOf(page, 'shape');
  const build = foldOf(page, 'build');
  await expect(shape).toHaveAttribute('aria-expanded', 'true');
  await expect(build).toHaveAttribute('aria-expanded', 'false');
  await expect(page.locator('#row-build .block-rows')).toBeHidden();
  await build.click();
  await expect(build).toHaveAttribute('aria-expanded', 'true');
  await shape.click();
  await expect(shape).toHaveAttribute('aria-expanded', 'false');
  await expect(page.locator('#row-shape .block-rows')).toBeHidden();
  await expect(page.locator('#row-shape .stage-choose')).toBeVisible();
});

test('choosing a stage shows it in the pane, choosing a block brings it into view marked, and the address keeps both through a reload', async ({ page }) => {
  await page.goto(address());
  await closeWaiting(page);
  await expect(page.locator('.stage-pane #block-shape')).toBeVisible();
  await page.locator('#row-build .stage-choose').click();
  await expect(page.locator('.stage-pane #stage-title')).toHaveText(await page.locator('#row-build .stage-title').innerText());
  expect(new URLSearchParams(new URL(page.url()).hash.slice(1)).get('stage')).toBe('build');
  await page.locator('#row-shape .block-row[data-block="q1"]').click();
  const card = page.locator('.stage-pane #block-q1');
  await expect(card).toHaveClass(/is-picked/);
  await expect(card).toBeInViewport();
  const hash = new URLSearchParams(new URL(page.url()).hash.slice(1));
  expect([hash.get('stage'), hash.get('block')]).toEqual(['shape', 'q1']);
  await page.reload();
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await expect(page.locator('.stage-pane #block-q1')).toHaveClass(/is-picked/);
});

test('the list and the pane each scroll on their own beneath the head, and the page itself never scrolls', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 500 });
  await page.goto(address());
  await closeWaiting(page);
  const pane = page.locator('.stage-pane');
  const list = page.locator('.stage-list');
  const head = await box(page.locator('#head'));
  await pane.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  await expect.poll(() => pane.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  expect(await list.evaluate((element) => element.scrollTop)).toBe(0);
  expect((await box(page.locator('#head'))).y).toBe(head.y);
  await page.mouse.move(640, 300);
  await page.mouse.wheel(0, 400);
  expect(await page.evaluate(() => [window.scrollY, document.documentElement.scrollHeight <= window.innerHeight])).toEqual([0, true]);
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('a change drawn leaves the list and the pane scrolled where they were, and brings the chosen block back into view only when it is chosen', async ({ page }) => {
  write([{ id: 'scroll-tall', kind: 'note', stage: 'shape', title: 'A tall note', markdown: Array.from({ length: 60 }, (_, line) => `Line ${line + 1}.`).join('\n\n') }]);
  await page.setViewportSize({ width: 1280, height: 360 });
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="q1"]').click();
  const pane = page.locator('.stage-pane');
  const list = page.locator('.stage-list');
  await expect(page.locator('.stage-pane #block-q1')).toBeInViewport();
  // The person scrolls the pane away from the block chosen, and the list to its end.
  await pane.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  await list.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  const was = { pane: await pane.evaluate((element) => element.scrollTop), list: await list.evaluate((element) => element.scrollTop) };
  expect(was.pane).toBeGreaterThan(0);
  expect(was.list).toBeGreaterThan(0);
  await expect(page.locator('.stage-pane #block-q1')).not.toBeInViewport();
  // An agent writes; the page draws the change.
  write([{ id: 'scroll-tick', kind: 'note', stage: 'build', title: 'A change elsewhere', markdown: 'x' }]);
  await expect(page.locator('#row-build .block-row[data-block="scroll-tick"]')).toHaveCount(1, { timeout: LIVE });
  expect(await pane.evaluate((element) => element.scrollTop)).toBe(was.pane);
  expect(await list.evaluate((element) => element.scrollTop)).toBe(was.list);
  await expect(page.locator('.stage-pane #block-q1')).toHaveClass(/is-picked/);
  // Choosing a block anew still brings it into view.
  await page.locator('#row-shape .block-row[data-block="scroll-tall"]').click();
  await expect(page.locator('.stage-pane #block-scroll-tall')).toBeInViewport();
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('on a wide window the pane holds its stage within 900 pixels, and a note’s text spans its block', async ({ page }) => {
  write([{ id: 'wide-note', kind: 'note', stage: 'shape', title: 'A wide note', markdown: 'A sentence long enough to run past seventy-five characters on one line, and on, and on, and on, so that its measure shows.' }]);
  await page.setViewportSize({ width: 2000, height: 900 });
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="wide-note"]').click();
  await expect(page.locator('#block-wide-note')).toBeVisible();
  // The page draws itself again as the note arrives, so each box is read once it can be measured.
  const stage = await steadyBox(page.locator('.stage-pane > .stage'));
  expect(stage.width).toBeLessThanOrEqual(900);
  const text = await steadyBox(page.locator('#block-wide-note .prose > p').first());
  const block = await steadyBox(page.locator('#block-wide-note'));
  expect(text.width).toBeGreaterThan(700);
  expect(block.x + block.width - (text.x + text.width)).toBeLessThan(40);
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('following a link to a web address in a note opens it in a new tab and leaves the Yard page as it was', async ({ page }) => {
  write([{ id: 'linked-note', kind: 'note', stage: 'shape', title: 'A linked note', markdown: 'See https://example.com/plan for it.' }]);
  // The address is answered here, so that the test reaches no network.
  await page.context().route('https://example.com/**', (route) => route.fulfill({ contentType: 'text/plain', body: 'plan' }));
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="linked-note"]').click();
  const link = page.locator('#block-linked-note .prose a');
  await expect(link).toHaveAttribute('href', 'https://example.com/plan');
  const before = page.url();
  const [opened] = await Promise.all([page.waitForEvent('popup'), link.click()]);
  await opened.waitForLoadState();
  expect(opened.url()).toBe('https://example.com/plan');
  expect(page.url()).toBe(before);
  await expect(page.locator('#block-linked-note')).toBeVisible();
  await opened.close();
});

test('following a footnote’s reference in a note brings its footnote into view and keeps the Yard Log shown', async ({ page }) => {
  write([{ id: 'footnoted-note', kind: 'note', stage: 'shape', title: 'A footnoted note', markdown: 'A claim.[^1]\n\n[^1]: Its source.' }]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="footnoted-note"]').click();
  const before = page.url();
  await page.locator('#block-footnoted-note a[href="#fn-1"]').click();
  await expect(page.locator('#block-footnoted-note li#fn-1')).toBeInViewport();
  expect(page.url()).toBe(before);
  await expect(page.locator('#block-footnoted-note')).toBeVisible();
});

test('a column of a table that the Markdown aligns to the right or to the center is drawn so aligned', async ({ page }) => {
  write([{ id: 'aligned-note', kind: 'note', stage: 'shape', title: 'An aligned table', markdown: '| Name | Kind | Tokens |\n|---|:-:|---:|\n| a | b | 1200 |' }]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="aligned-note"]').click();
  const cells = page.locator('#block-aligned-note .prose td');
  await expect(cells).toHaveCount(3);
  await expect(cells.nth(0)).toHaveCSS('text-align', 'left');
  await expect(cells.nth(1)).toHaveCSS('text-align', 'center');
  await expect(cells.nth(2)).toHaveCSS('text-align', 'right');
});

test('text copied from a block holds the words of a link that opens in a new tab and none of what a screen reader hears of it', async ({ page }) => {
  write([{ id: 'copied-note', kind: 'note', stage: 'shape', title: 'A copied note', markdown: 'See https://example.com/plan for it.' }]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="copied-note"]').click();
  await expect(page.locator('#block-copied-note .prose > p a')).toHaveAttribute('aria-describedby', 'new-tab-note');
  // The page draws its pane anew at each change, so the paragraph is found and selected in one
  // step: one found before a redraw would be selected after it, out of the page, as nothing.
  await expect.poll(() => copiedText(page, '#block-copied-note .prose > p')).toBe('See https://example.com/plan for it.');
});

test('a wide table with a link in its last column scrolls within its block and leaves the pane unscrolled sideways', async ({ page }) => {
  const cells = Array.from({ length: 11 }, () => 'one long cell of words');
  write([{ id: 'wide-table-note', kind: 'note', stage: 'shape', title: 'A wide table', markdown: `| ${'x | '.repeat(12)}\n|${'---|'.repeat(12)}\n| ${cells.join(' | ')} | https://example.com/x |` }]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="wide-table-note"]').click();
  await expect(page.locator('#block-wide-table-note .table-wrap a')).toBeVisible();
  const [wrap, pane] = await page.evaluate(() => [document.querySelector('#block-wide-table-note .table-wrap'), document.querySelector('.stage-pane')].map((at) => [at?.scrollWidth ?? 0, at?.clientWidth ?? 0]));
  expect(wrap[0]).toBeGreaterThan(wrap[1]);
  expect(pane[0]).toBe(pane[1]);
});

test('following a link in a note to the address of a block of a Yard Log shows that block', async ({ page }) => {
  write([{ id: 'route-note', kind: 'note', stage: 'shape', title: 'A route', markdown: `See [the wide note](${new URL(address('wide-note')).hash}).` }]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="route-note"]').click();
  await page.locator('#block-route-note .prose a').click();
  await expect(page).toHaveURL(/block=wide-note/);
  await expect(page.locator('#block-wide-note')).toBeInViewport();
});

test('opening a footnote’s reference in a new tab opens the Yard page on the Yard Log it shows', async ({ page }) => {
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="footnoted-note"]').click();
  const shownLog = new URL(page.url()).hash;
  const [opened] = await Promise.all([page.context().waitForEvent('page'), page.locator('#block-footnoted-note sup a').click({ button: 'middle' })]);
  await opened.waitForLoadState();
  expect(new URL(opened.url()).hash).toBe(shownLog);
  await opened.close();
});

test('a footnote’s reference followed with the key for a new tab opens the Yard page on the Yard Log it shows', async ({ page }) => {
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="footnoted-note"]').click();
  const shownLog = new URL(page.url()).hash;
  const [opened] = await Promise.all([page.context().waitForEvent('page'), page.locator('#block-footnoted-note sup a').click({ modifiers: ['ControlOrMeta'] })]);
  await opened.waitForLoadState();
  expect(new URL(opened.url()).hash).toBe(shownLog);
  expect(page.url()).toContain(shownLog);
  await opened.close();
});

test('a link drawn from Markdown to the address of a Yard Log on this page opens no new tab and shows that Yard Log', async ({ page }) => {
  write([{ id: 'own-address-note', kind: 'note', stage: 'shape', title: 'An own address', markdown: `Its page: ${address('wide-note')}` }]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="own-address-note"]').click();
  const link = page.locator('#block-own-address-note .prose a');
  await expect(link).not.toHaveAttribute('target', '_blank');
  let opened = false;
  page.context().once('page', () => { opened = true; });
  await link.click();
  await expect(page).toHaveURL(/block=wide-note/);
  await expect(page.locator('#block-wide-note')).toBeInViewport();
  expect(opened).toBe(false);
});

test('a decision’s consequence reads as a paragraph at the width of its block, not in a narrow column', async ({ page }) => {
  write([
    { id: 'wide-q', kind: 'question', stage: 'shape', prompt: 'Which way?', header: 'Way', options: [{ label: 'Left', recommended: true }, { label: 'Right' }] },
    { id: 'wide-d', kind: 'decision', stage: 'shape', question: 'wide-q', title: 'Left it is', consequence: 'The option grid ends with a card lettered after the options that holds the text field, and choosing it chooses it as one choice among the others.' },
  ]);
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#row-shape .block-row[data-block="wide-q"]').click();
  const consequence = page.locator('#block-wide-q .consequence > *').first();
  await expect(consequence).toBeVisible();
  expect((await steadyBox(consequence)).width).toBeGreaterThan(400);
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('the splitter narrows and widens the list by the keyboard and by a drag, and the next visit keeps the width', async ({ page }) => {
  await page.goto(address());
  await closeWaiting(page);
  const list = page.locator('.stage-list');
  const handle = page.getByRole('separator', { name: 'Width of the list of stages' });
  const start = (await box(list)).width;
  await handle.focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await box(list)).width).toBe(start + 16);
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await expect.poll(async () => (await box(list)).width).toBe(start - 16);
  const grip = await box(handle);
  await page.mouse.move(grip.x + 1, grip.y + 200);
  await page.mouse.down();
  await page.mouse.move(grip.x + 61, grip.y + 200, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => (await box(list)).width).toBe(start + 44);
  await page.reload();
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  expect((await box(list)).width).toBe(start + 44);
  await page.evaluate(() => localStorage.removeItem('yard.split'));
});

test('choosing a listed branch opens its Yard Log at its own address', async ({ page }) => {
  await page.goto(setup.url);
  await page.locator('.log-item a', { hasText: setup.branch }).first().click();
  await expect(page.locator('#log-title')).toBeVisible();
  expect(new URLSearchParams(new URL(page.url()).hash.slice(1)).get('tree')).toBe(setup.tree);
});

test('a diagram is drawn from the vendored Mermaid, and one that does not parse shows its source', async ({ page }) => {
  write([
    { id: 'drawn', kind: 'note', stage: 'shape', title: 'A diagram', markdown: '```mermaid\nflowchart LR\n  shelf --> reader\n```' },
    { id: 'broken', kind: 'note', stage: 'shape', title: 'A broken diagram', markdown: '```mermaid\nflowchart LR\n  shelf --> --> ((\n```' },
  ]);
  await page.goto(address());
  await expect(page.locator('#block-drawn svg')).toBeVisible({ timeout: 10_000 });
  const broken = page.locator('#block-broken');
  await expect(broken.locator('.diagram-error')).toHaveText(/could not be drawn/, { timeout: 10_000 });
  await expect(broken).toContainText('shelf --> --> ((');
});

/** The computed color of `property` on the first element `locator` finds. */
function color(locator, property) {
  return locator.first().evaluate((element, name) => getComputedStyle(element).getPropertyValue(name), property);
}

/** A box of the diagram drawn in the block `drawn`. */
function diagramBox(page) {
  return page.locator('#block-drawn svg.flow .flow-node').first().locator('rect, polygon, circle');
}

test('in a browser that asks for a dark scheme, the page, its Gantt chart and its diagrams are drawn in their dark colors', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto(address());
  await closeWaiting(page);
  expect(await color(page.locator('body'), 'background-color')).toBe('rgb(12, 17, 23)');
  await expect(diagramBox(page).first()).toBeVisible({ timeout: 10_000 });
  expect(await color(diagramBox(page), 'fill')).toBe('rgb(16, 22, 29)');
  expect(await color(diagramBox(page), 'stroke')).toBe('rgb(74, 85, 97)');
  expect(await color(diagramBox(page), 'stroke-width')).toBe('1px');
  await page.getByRole('button', { name: 'Gantt chart' }).click();
  expect(await color(page.locator('.gantt .lane-label'), 'color')).toBe('rgb(232, 238, 244)');
});

/** Loft's wordmark and the tab of the view shown in `scheme`, whose ink and action blue are given. */
async function wordmarkColors(page, scheme, ink, signal) {
  await page.emulateMedia({ colorScheme: scheme });
  await page.goto(address());
  await closeWaiting(page);
  expect(await color(page.locator('.wordmark-initial'), 'color')).toBe(signal);
  expect(await color(page.locator('.wordmark'), 'color')).toBe(ink);
  const shown = page.locator('#head .view-tab[aria-current="page"]');
  await expect(shown).toHaveText('Timeline');
  expect(await color(shown, 'color')).toBe(ink);
  expect(await color(shown, 'border-bottom-color')).toBe(signal);
  const other = page.locator('#head .view-tab:not([aria-current])').first();
  expect(await color(other, 'border-bottom-color')).toBe('rgba(0, 0, 0, 0)');
}

test('in a light scheme, the wordmark’s L is action blue and the rest ink, and the tab of the view shown is ink underlined in action blue', async ({ page }) => {
  await wordmarkColors(page, 'light', 'rgb(14, 20, 29)', 'rgb(20, 72, 143)');
});

test('in a dark scheme, the wordmark’s L is action blue and the rest ink, and the tab of the view shown is ink underlined in action blue', async ({ page }) => {
  await wordmarkColors(page, 'dark', 'rgb(232, 238, 244)', 'rgb(142, 197, 242)');
});

test('the wordmark’s L meets the rest of its name with no gap between them, and Yard stands on its baseline, muted', async ({ page }) => {
  await page.goto(address());
  const gap = await page.locator('.wordmark-initial').evaluate((initial) => {
    const rest = document.createRange();
    rest.selectNodeContents(/** @type {Node} */ (initial.nextSibling));
    return rest.getBoundingClientRect().left - initial.getBoundingClientRect().right;
  });
  expect(Math.abs(gap)).toBeLessThan(1);
  const baseline = (locator) =>
    locator.evaluate((element) => {
      const probe = document.createElement('span');
      probe.style.cssText = 'display:inline-block;width:0;height:0;vertical-align:baseline';
      element.append(probe);
      const y = probe.getBoundingClientRect().top;
      probe.remove();
      return y;
    });
  expect(Math.abs((await baseline(page.locator('.wordmark'))) - (await baseline(page.locator('.app-name'))))).toBeLessThan(1);
  expect(await color(page.locator('.app-name'), 'color')).toBe(await color(page.locator('.connection'), 'color'));
});

test('in a browser that asks for a light scheme, the page, its Gantt chart and its diagrams are drawn in their light colors', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(address());
  await closeWaiting(page);
  expect(await color(page.locator('body'), 'background-color')).toBe('rgb(255, 255, 255)');
  await expect(diagramBox(page).first()).toBeVisible({ timeout: 10_000 });
  expect(await color(diagramBox(page), 'fill')).toBe('rgb(246, 249, 251)');
  expect(await color(diagramBox(page), 'stroke')).toBe('rgb(170, 178, 186)');
  const label = page.locator('#block-drawn svg.flow .flow-label').first();
  expect(await color(label, 'font-size')).toBe('13px');
  expect(await color(label, 'fill')).toBe('rgb(14, 20, 29)');
  expect(await color(diagramBox(page), 'stroke-width')).toBe('1px');
  await page.getByRole('button', { name: 'Gantt chart' }).click();
  expect(await color(page.locator('.gantt .lane-label'), 'color')).toBe('rgb(14, 20, 29)');
});

test('when the browser changes its scheme, the open page and each diagram it drew turn to it without a reload', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(address());
  await expect(diagramBox(page).first()).toBeVisible({ timeout: 10_000 });
  await page.evaluate(() => {
    /** @type {any} */ (window).unreloaded = true;
  });
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect.poll(() => color(page.locator('body'), 'background-color')).toBe('rgb(12, 17, 23)');
  await expect.poll(() => color(diagramBox(page), 'fill'), { timeout: 10_000 }).toBe('rgb(16, 22, 29)');
  expect(await page.evaluate(() => /** @type {any} */ (window).unreloaded)).toBe(true);
});

/** The modal of an expanded diagram. */
function diagramModal(page) {
  return page.locator('dialog.modal[data-modal="diagram"]');
}

/** Expands the diagram of the block `drawn`, and gives the stage it zooms and pans on. */
async function expandDiagram(page) {
  await page.goto(address());
  await closeWaiting(page);
  const drawn = page.locator('#block-drawn');
  await expect(drawn.locator('.diagram svg')).toBeVisible({ timeout: 10_000 });
  await drawn.getByRole('button', { name: 'Expand the diagram' }).click();
  const stage = diagramModal(page).locator('.zoom-stage');
  await expect(stage).toHaveClass(/is-fitted/);
  await expect(stage.locator('svg')).toBeVisible();
  return stage;
}

/** The box of the expanded diagram on the screen. */
async function diagramOnScreen(page) {
  return /** @type {{ x: number, y: number, width: number, height: number }} */ (await diagramModal(page).locator('.zoom-content svg').boundingBox());
}

/** The zoom the modal shows, as a number of percent. */
async function zoomShown(page) {
  return Number((await diagramModal(page).locator('.zoom-percent').textContent())?.replace('%', ''));
}

test('expanding a diagram opens it in a modal, named by its block, over the viewport within its margin and the page darkened behind it, and fitted whole', async ({ page }) => {
  const stage = await expandDiagram(page);
  const modal = diagramModal(page);
  await expect(modal.locator('.modal-head h2')).toHaveText('A diagram');
  const box = /** @type {{ x: number, y: number, width: number, height: number }} */ (await modal.boundingBox());
  const viewport = /** @type {{ width: number, height: number }} */ (page.viewportSize());
  expect(Math.round(box.x)).toBe(24);
  expect(Math.round(box.y)).toBe(24);
  expect(Math.round(viewport.width - box.x - box.width)).toBe(24);
  expect(Math.round(viewport.height - box.y - box.height)).toBe(24);
  const scrim = await modal.evaluate((dialog) => getComputedStyle(dialog, '::backdrop').backgroundColor);
  expect(scrim).toMatch(/^rgba\(\d+, \d+, \d+, 0\.\d+\)$/);
  // A point in the margin, over the menu, reaches the dialog and not the page.
  expect(await page.evaluate(() => Boolean(document.elementFromPoint(8, 300)?.closest('dialog')))).toBe(true);
  await expect(stage).toBeFocused();
  await expect
    .poll(async () => {
      const room = /** @type {{ x: number, y: number, width: number, height: number }} */ (await stage.boundingBox());
      const diagram = await diagramOnScreen(page);
      const inside = diagram.x >= room.x - 0.5 && diagram.y >= room.y - 0.5;
      const within = diagram.x + diagram.width <= room.x + room.width + 0.5 && diagram.y + diagram.height <= room.y + room.height + 0.5;
      const centered = Math.abs(diagram.x - room.x - (room.x + room.width - diagram.x - diagram.width)) < 1;
      return inside && within && centered;
    })
    .toBe(true);
});

test('a pinch or the wheel with Ctrl held zooms about the pointer, the wheel and a drag pan, and neither the modal nor the page scrolls', async ({ page }) => {
  const stage = await expandDiagram(page);
  await expect.poll(() => zoomShown(page)).toBeGreaterThan(0);
  const before = await diagramOnScreen(page);
  const pointer = { x: before.x + before.width * 0.3, y: before.y + before.height * 0.6 };
  const scrolled = await page.locator('.stage-pane').evaluate((element) => element.scrollTop);
  const fitted = await zoomShown(page);
  await page.mouse.move(pointer.x, pointer.y);
  // A pinch on a trackpad reaches Chromium as the wheel with Ctrl held.
  await page.keyboard.down('Control');
  await page.mouse.wheel(0, -100);
  await page.keyboard.up('Control');
  await expect.poll(() => zoomShown(page)).toBeGreaterThan(fitted);
  const zoomed = await diagramOnScreen(page);
  expect(zoomed.width).toBeGreaterThan(before.width);
  expect((pointer.x - zoomed.x) / zoomed.width).toBeCloseTo((pointer.x - before.x) / before.width, 2);
  expect((pointer.y - zoomed.y) / zoomed.height).toBeCloseTo((pointer.y - before.y) / before.height, 2);

  await page.mouse.wheel(40, 60);
  await expect.poll(async () => (await diagramOnScreen(page)).x).toBeCloseTo(zoomed.x - 40, 0);
  const wheeled = await diagramOnScreen(page);
  expect(wheeled.y).toBeCloseTo(zoomed.y - 60, 0);
  expect(wheeled.width).toBeCloseTo(zoomed.width, 3);

  await page.mouse.move(pointer.x, pointer.y);
  await page.mouse.down();
  await page.mouse.move(pointer.x + 50, pointer.y + 30, { steps: 5 });
  await page.mouse.up();
  const dragged = await diagramOnScreen(page);
  expect(dragged.x).toBeCloseTo(wheeled.x + 50, 0);
  expect(dragged.y).toBeCloseTo(wheeled.y + 30, 0);

  expect(await page.locator('.stage-pane').evaluate((element) => element.scrollTop)).toBe(scrolled);
  expect(await diagramModal(page).locator('.modal-body').evaluate((body) => body.scrollTop)).toBe(0);
  await expect(stage).toBeVisible();
});

test('the keys and the buttons zoom, fit and pan the expanded diagram, and closing it gives the focus back to its button', async ({ page }) => {
  const stage = await expandDiagram(page);
  await expect.poll(() => zoomShown(page)).toBeGreaterThan(0);
  const fitted = await zoomShown(page);
  await stage.press('+');
  await expect.poll(() => zoomShown(page)).toBeGreaterThan(fitted);
  await stage.press('0');
  await expect.poll(() => zoomShown(page)).toBe(fitted);
  await stage.press('-');
  await expect.poll(() => zoomShown(page)).toBeLessThan(fitted);
  const before = await diagramOnScreen(page);
  await stage.press('ArrowLeft');
  await expect.poll(async () => (await diagramOnScreen(page)).x).toBeGreaterThan(before.x);
  await stage.press('ArrowUp');
  await expect.poll(async () => (await diagramOnScreen(page)).y).toBeGreaterThan(before.y);

  const modal = diagramModal(page);
  await modal.getByRole('button', { name: 'Fit the whole diagram' }).click();
  await expect.poll(() => zoomShown(page)).toBe(fitted);
  await modal.getByRole('button', { name: 'Zoom in' }).click();
  await expect.poll(() => zoomShown(page)).toBeGreaterThan(fitted);
  await modal.getByRole('button', { name: 'Zoom out' }).click();
  await modal.getByRole('button', { name: 'Zoom out' }).click();
  await expect.poll(() => zoomShown(page)).toBeLessThan(fitted);

  await stage.press('Escape');
  await expect(modal).toBeHidden();
  await expect(page.locator('#block-drawn').getByRole('button', { name: 'Expand the diagram' })).toBeFocused();
});

test('a block that an agent writes shows within 2 seconds of the write', async ({ page }) => {
  await page.goto(address());
  await expect(page.locator('#log-title')).toBeVisible();
  write([{ id: 'live', kind: 'note', stage: 'shape', title: 'Written while open', markdown: 'Fresh' }]);
  await expect(page.locator('#block-live')).toBeVisible({ timeout: LIVE });
});

test('a choice the person has made and not sent is kept through a change', async ({ page }) => {
  await page.goto(address());
  const bottom = page.locator('input[name="answer-q1"][value="Bottom"]');
  await bottom.check();
  write([{ id: 'meanwhile', kind: 'note', stage: 'shape', title: 'Meanwhile', markdown: 'x' }]);
  await expect(page.locator('#block-meanwhile')).toBeVisible({ timeout: LIVE });
  await expect(page.locator('input[name="answer-q1"][value="Bottom"]')).toBeChecked();
});

test('the open submissions wait in a panel over a live page: not darkened, the page above it scrolls and takes clicks, and its views switch while the panel stays open', async ({ page }) => {
  await page.goto(address());
  const panel = waitingModal(page);
  await expect(panel).toBeVisible();
  await expect(panel.locator('.submission .prompt', { hasText: 'Which shelf?' })).toBeVisible();
  await expect(page.locator('#log .submission')).toHaveCount(0);
  expect(await panel.evaluate((dialog) => dialog.matches(':modal'))).toBe(false);
  // A stage's fold above the panel takes the click, and the pane scrolls under the wheel.
  const shape = foldOf(page, 'shape');
  const fold = await box(shape);
  expect(fold.y).toBeLessThan((await box(panel)).y);
  await page.mouse.click(fold.x + 5, fold.y + 5);
  await expect(shape).toHaveAttribute('aria-expanded', 'false');
  await page.mouse.click(fold.x + 5, fold.y + 5);
  await expect(shape).toHaveAttribute('aria-expanded', 'true');
  const pane = page.locator('.stage-pane');
  await page.mouse.move((await box(pane)).x + 200, (await box(pane)).y + 60);
  await page.mouse.wheel(0, 200);
  await expect.poll(() => pane.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  await page.getByRole('button', { name: 'Gantt chart' }).click();
  await expect(page.locator('.gantt-frame')).toBeVisible();
  await expect(panel).toBeVisible();
  await page.getByRole('button', { name: 'Timeline' }).click();
  await expect(panel).toBeVisible();
});

test('the panel lies along the bottom of the viewport within its margin, half the viewport high, and follows the viewport as it changes', async ({ page }) => {
  await page.goto(address());
  const panel = waitingModal(page);
  await expect(panel).toBeVisible();
  expect(await panel.boundingBox()).toEqual({ x: 24, y: 900 - 24 - 450, width: 1280 - 48, height: 450 });
  // Opening it leaves the focus on what a person answers with, not on the edge that sizes it.
  await expect(panel.locator('.dock-edge')).not.toBeFocused();
  await page.setViewportSize({ width: 600, height: 700 });
  await expect.poll(() => panel.boundingBox()).toEqual({ x: 16, y: 700 - 16 - 350, width: 600 - 32, height: 350 });
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('dragging the panel’s top edge makes it taller by the length dragged, and the next visit opens it at that height', async ({ page }) => {
  await page.goto(address());
  const panel = waitingModal(page);
  await expect(panel).toBeVisible();
  const edge = await box(panel.locator('.dock-edge'));
  const x = edge.x + edge.width / 3;
  const y = edge.y + edge.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 100, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => (await box(panel)).height).toBe(550);
  expect((await box(panel)).y + 550).toBe(900 - 24);
  await page.reload();
  await expect(panel).toBeVisible();
  await expect.poll(async () => (await box(panel)).height).toBe(550);
});

test('the Markdown, the prompt and the options of each block in the panel span the panel’s width, held to no narrower measure', async ({ page }) => {
  const words = 'The plan reads across the whole panel rather than down a narrow column of it. '.repeat(12);
  const sent = write(
    [
      { id: 'wide-plan', kind: 'plan', stage: 'shape', title: 'A wide plan', markdown: words },
      { id: 'wide-q', kind: 'question', stage: 'shape', header: 'Wide', prompt: words, context: words, options: [{ label: 'Wide', detail: words, recommended: true }, { label: 'Narrow', detail: words }] },
    ],
    ['--send'],
  ).submission;
  try {
    await page.goto(address());
    const panel = waitingModal(page);
    await expect(panel.locator('.prose p', { hasText: 'The plan reads' }).first()).toBeVisible();
    const room = (await box(panel.locator('.modal-body'))).width;
    // Each text fills the box it lies in, and the box is most of the panel's width: far more than
    // a measure of 75 characters, about 700 pixels here. The plan, the question's prompt and
    // context, and each option's detail.
    const texts = await panel.locator('.prose > p, .prompt', { hasText: 'The plan reads' }).filter({ hasNot: page.locator('xpath=ancestor::*[contains(@class, "option-card")]') }).all();
    const spanning = [];
    for (const text of texts) if (!(await text.evaluate((element) => Boolean(element.closest('.option-card'))))) spanning.push(text);
    expect(spanning.length).toBeGreaterThanOrEqual(3);
    for (const text of spanning) {
      expect(await text.evaluate((element) => getComputedStyle(element).maxWidth)).toBe('none');
      expect((await box(text)).width).toBeGreaterThan(room * 0.8);
    }
    // The options stand as cards across the panel, each detail filling its card.
    const grid = panel.locator('.question-card', { has: page.locator('.prompt', { hasText: 'The plan reads' }) }).locator('.option-grid');
    expect((await box(grid)).width).toBeGreaterThan(room * 0.8);
    for (const card of await grid.locator('.option-card').all()) {
      const detail = card.locator('.choice-detail p').first();
      if (!(await detail.count())) continue;
      expect(await detail.evaluate((element) => getComputedStyle(element).maxWidth)).toBe('none');
      expect((await box(detail)).width).toBeGreaterThan((await box(card)).width * 0.8);
    }
    // The timeline keeps its measure.
    await closeWaiting(page);
    const note = page.locator('#block-wide-plan .prose p').first();
    expect(await note.evaluate((element) => getComputedStyle(element).maxWidth)).not.toBe('none');
  } finally {
    withdraw(sent);
  }
});

test('while the panel is open, the page’s end scrolls above the panel, so no part of the Yard Log stays hidden beneath it', async ({ page }) => {
  await page.goto(address());
  const panel = waitingModal(page);
  await expect(panel).toBeVisible();
  const pane = page.locator('.stage-pane');
  await pane.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  const last = page.locator('.stage-pane .stage > :last-child');
  await expect.poll(async () => (await box(last)).y + (await box(last)).height).toBeLessThanOrEqual((await box(panel)).y);
  const list = page.locator('.stage-list');
  await list.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  const end = page.locator('.stage-list .stages > :last-child');
  await expect.poll(async () => (await box(end)).y + (await box(end)).height).toBeLessThanOrEqual((await box(panel)).y);
});

test('the person closes the panel by its button or Escape and it stays closed through a change, until they open it again or a new submission is sent', async ({ page }) => {
  await page.goto(address());
  const modal = waitingModal(page);
  await expect(modal).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(modal).toBeHidden();
  write([{ id: 'while-closed', kind: 'note', stage: 'shape', title: 'Written while it is closed', markdown: 'x' }]);
  await expect(page.locator('#block-while-closed')).toBeVisible({ timeout: LIVE });
  await expect(modal).toBeHidden();
  const button = page.locator('#head #open-waiting');
  await expect(button).toHaveText('1 waits on you');
  await button.click();
  await expect(modal).toBeVisible();
  await closeWaiting(page);
  await expect(button).toBeFocused();
  await page.locator('#block-q1').getByRole('button', { name: 'Answer it' }).click();
  await expect(modal).toBeVisible();
  await expect(modal.locator(`input[name="answer-q1"]`).first()).toBeFocused();
  await closeWaiting(page);
  ask('q-again', 'Which again?');
  await expect(modal).toBeVisible({ timeout: LIVE });
  await expect(modal.locator('.submission')).toHaveCount(2);
  answerInTerminal([{ block: 'q-again', labels: ['Red'] }]);
  await expect(modal.locator('.submission')).toHaveCount(1, { timeout: LIVE });
});

test('the button that opens what waits lies in the page’s head, and stays in view while the Yard Log scrolls', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 400 });
  await page.goto(address());
  await closeWaiting(page);
  const button = page.locator('#head #open-waiting');
  await expect(button).toHaveText('1 waits on you');
  const pane = page.locator('.stage-pane');
  await pane.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  await expect.poll(() => pane.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  await expect(button).toBeInViewport();
  await button.click();
  await expect(waitingModal(page)).toBeVisible();
  await closeWaiting(page);
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('content taller than the panel scrolls within it under its heading, and a change drawn into it keeps its scroll and focus', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 360 });
  await page.goto(address());
  const modal = waitingModal(page);
  await expect(modal).toBeVisible();
  const body = modal.locator('.modal-body');
  const head = modal.locator('.modal-head');
  expect(await body.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(true);
  const top = (await head.boundingBox()).y;
  await body.evaluate((element) => {
    element.scrollTop = 120;
  });
  expect((await head.boundingBox()).y).toBe(top);
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
  const bottom = modal.locator('input[name="answer-q1"][value="Bottom"]');
  await bottom.focus();
  const scrolled = await body.evaluate((element) => element.scrollTop);
  ask('q-tall', 'Which tall?');
  await expect(modal.locator('.submission')).toHaveCount(2, { timeout: LIVE });
  await expect(bottom).toBeFocused();
  expect(await body.evaluate((element) => element.scrollTop)).toBe(scrolled);
  answerInTerminal([{ block: 'q-tall', labels: ['Red'] }]);
  await expect(modal.locator('.submission')).toHaveCount(1, { timeout: LIVE });
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('a fold the person toggled stays so through a change and after a reload, and a stage they opened stays open once its status changes', async ({ page }) => {
  write([
    { id: 'kept-fold', kind: 'note', stage: 'shape', title: 'Folded at first', markdown: 'Held open.', folded: true },
    { id: 'kept-stage', kind: 'stage', title: 'A stage for later', status: 'planned' },
  ]);
  await page.goto(address());
  await closeWaiting(page);
  await chooseStage(page, 'shape');
  const note = page.locator('#block-kept-fold details');
  const shape = foldOf(page, 'shape');
  const later = foldOf(page, 'kept-stage');
  await note.locator('summary').click();
  await shape.click();
  await later.click();
  const held = async () => {
    await expect(note).toHaveAttribute('open', '');
    await expect(shape).toHaveAttribute('aria-expanded', 'false');
    await expect(later).toHaveAttribute('aria-expanded', 'true');
  };
  await held();
  write([{ id: 'kept-meanwhile', kind: 'stage', title: 'Written meanwhile', status: 'planned' }]);
  await expect(page.locator('#row-kept-meanwhile')).toBeVisible({ timeout: LIVE });
  await held();
  await page.reload();
  await expect(page.locator('#log-title')).toBeVisible();
  await closeWaiting(page);
  await held();
  write([{ id: 'kept-stage', kind: 'stage', title: 'A stage for later', status: 'done' }]);
  await expect(page.locator('#row-kept-stage .status')).toHaveText('Done', { timeout: LIVE });
  await expect(later).toHaveAttribute('aria-expanded', 'true');
});

test('an answer given in Claude Code shows within 2 seconds, and the count of what waits changes with it', async ({ page }) => {
  await page.goto(address());
  await expect(page).toHaveTitle('(1) Yard');
  answerInTerminal([{ block: 'q1', labels: ['Top'] }]);
  const card = page.locator('#block-q1');
  await expect(card.locator('.answer-text')).toHaveText('Top', { timeout: LIVE });
  await expect(card.locator('.answer .byline')).toContainText('in the terminal');
  await expect(page).toHaveTitle('Yard', { timeout: LIVE });
  ask('q2', 'Which color?');
  await expect(page).toHaveTitle('(1) Yard', { timeout: LIVE });
});

test('the page sends every answer of a submission at once, and shows them given on the page', async ({ page }) => {
  await page.goto(address());
  const panel = page.locator('.submission', { has: page.locator('.prompt', { hasText: 'Which color?' }) });
  const send = panel.getByRole('button', { name: 'Send answers' });
  await expect(send).toBeDisabled();
  await panel.locator('input[value="Blue"]').check();
  await expect(send).toBeEnabled();
  const before = (await read()).revision;
  await send.click();
  await expect(waitingModal(page)).toBeHidden({ timeout: LIVE });
  await expect(page.locator('#notice')).toHaveText('Sent.');
  const card = page.locator('#block-q2');
  await expect(card.locator('.answer-text')).toHaveText('Blue', { timeout: LIVE });
  await expect(card.locator('.answer .byline')).toContainText('on the page');
  expect((await read()).revision).toBe(before + 1);
});

test('the page shows the first answer with the channel it came from', async ({ page }) => {
  ask('q3', 'Which size?');
  await deaf(page);
  await page.goto(address());
  const panel = page.locator('.submission', { has: page.locator('.prompt', { hasText: 'Which size?' }) });
  await expect(panel).toBeVisible();
  await panel.locator('input[value="Blue"]').check();
  answerInTerminal([{ block: 'q3', labels: ['Red'] }]);
  await panel.getByRole('button', { name: 'Send answers' }).click();
  await expect(page.locator('#notice')).toContainText('Answered elsewhere first');
  await expect(page.locator('#notice')).toContainText('q3 in the terminal');
  const card = page.locator('#block-q3');
  await expect(card.locator('.answer-text')).toHaveText('Red');
  await expect(card.locator('.answer .byline')).toContainText('in the terminal');
});

test('the page shows a block approved once the person approves it, and the count of what waits changes', async ({ page }) => {
  approval('ship', 'Ship it');
  await page.goto(address());
  await expect(page).toHaveTitle('(1) Yard');
  await page.locator('#approve-ship').click();
  await expect(page.locator('#block-ship .verdict-word')).toHaveText('Approved', { timeout: LIVE });
  await expect(page.locator('#block-ship .outcome')).toContainText('on the page');
  await expect(page).toHaveTitle('Yard', { timeout: LIVE });
});

test('the count of what waits changes within 2 seconds of a submission being withdrawn', async ({ page }) => {
  const key = approval('varnish', 'Varnish it');
  await page.goto(address());
  await expect(page).toHaveTitle('(1) Yard');
  withdraw(key);
  await expect(page).toHaveTitle('Yard', { timeout: LIVE });
});

test('a choice the person made and did not send is kept through a reload of the page', async ({ page }) => {
  ask('q5', 'Which wood?');
  await page.goto(address());
  await page.locator('input[name="answer-q5"][value="Blue"]').check();
  await page.reload();
  await expect(page.locator('input[name="answer-q5"][value="Blue"]')).toBeChecked();
  answerInTerminal([{ block: 'q5', labels: ['Blue'] }]);
});

test('a rejection without a reason records nothing and asks for the reason; with one, the page shows it rejected', async ({ page }) => {
  approval('paint', 'Paint it');
  await page.goto(address());
  const before = (await read()).revision;
  await page.locator('#reject-paint').click();
  await expect(page.locator('.decision-form').filter({ has: page.locator('#reject-paint') }).locator('.send-message')).toContainText('Give the reason');
  expect((await read()).revision).toBe(before);
  await page.locator('#reason-paint').fill('Not this color');
  write([{ id: 'typing', kind: 'note', stage: 'shape', title: 'Written while the person types', markdown: 'x' }]);
  await expect(page.locator('#block-typing')).toBeVisible({ timeout: LIVE });
  await expect(page.locator('#reason-paint')).toHaveValue('Not this color');
  await page.locator('#reject-paint').click();
  await expect(page.locator('#block-paint .verdict-word')).toHaveText('Rejected', { timeout: LIVE });
  await expect(page.locator('#block-paint .outcome')).toContainText('Not this color');
});

test('the page shows the first outcome with the channel it came from', async ({ page }) => {
  approval('sand', 'Sand it');
  await deaf(page);
  await page.goto(address());
  await expect(page.locator('#reason-sand')).toBeVisible();
  answerInTerminal([{ block: 'sand', verdict: 'approved' }]);
  await page.locator('#reason-sand').fill('Too rough');
  await page.locator('#reject-sand').click();
  await expect(page.locator('#notice')).toContainText('decided elsewhere first');
  await expect(page.locator('#block-sand .verdict-word')).toHaveText('Approved');
  await expect(page.locator('#block-sand .outcome')).toContainText('in the terminal');
});

test('a Yard Log opened in another tree the page server serves shows in the list within 2 seconds', async ({ page }) => {
  const registered = await postAsMod('/api/register', { tree: setup.other.cwd });
  expect(registered.status).toBe(200);
  await page.goto(address());
  await expect(page.locator('.trees > .repository')).toHaveCount(2, { timeout: LIVE });
  // The other tree is its repository's main worktree, named once, by the repository's heading.
  const other = page.locator(`.repository:has(> h2[title="${setup.other.cwd}"]) .log-item`);
  await expect(other).toHaveCount(0);
  writeOther([{ id: 'docs', kind: 'stage', title: 'Write the docs', status: 'active' }]);
  await expect(other).toHaveCount(1, { timeout: LIVE });
});

test('after a rejection on the page, a rejection in another tree’s Yard Log and one back in the first are each recorded', async ({ page }) => {
  write([
    { id: 'stain', kind: 'approval', stage: 'shape', title: 'Stain it', markdown: 'May I stain it?' },
    { id: 'stain-plan', kind: 'plan', stage: 'shape', title: 'Stain plan', markdown: 'Stain, then dry.' },
  ], ['--send']);
  writeOther([{ id: 'oil', kind: 'approval', stage: 'docs', title: 'Oil it', markdown: 'May I oil it?' }], ['--send']);
  await page.goto(address());
  await page.locator('#reason-stain').fill('Too dark');
  await page.locator('#reject-stain').click();
  await expect(page.locator('#block-stain .verdict-word')).toHaveText('Rejected', { timeout: LIVE });
  await page.evaluate((hash) => { location.hash = hash; }, new URL(otherAddress()).hash);
  await page.locator('#reason-oil').fill('Too greasy');
  await page.locator('#reject-oil').click();
  await expect(page.locator('#block-oil .verdict-word')).toHaveText('Rejected', { timeout: LIVE });
  await page.evaluate((hash) => { location.hash = hash; }, new URL(address()).hash);
  await page.locator('#reason-stain-plan').fill('Dry first');
  await page.locator('#reject-stain-plan').click();
  await expect(page.locator('#block-stain-plan .verdict-word')).toHaveText('Rejected', { timeout: LIVE });
});

test('an address whose tree the page server does not serve says so, and an agent\'s command there brings its Yard Log without a reload', async ({ page }) => {
  await page.goto(unservedAddress());
  const alert = page.locator('#log [role="alert"]');
  await expect(alert.locator('h2')).toHaveText('The page server does not serve this tree');
  await expect(alert.locator('code.tree')).toHaveText(setup.unserved.cwd);
  await expect(alert.locator('code.command')).toHaveText(`loft yard serve --join --tree ${setup.unserved.cwd}`);
  await expect(alert).not.toContainText('cannot be read');
  const loaded = await page.evaluate(() => performance.timeOrigin);
  writeUnserved([{ id: 'lamp', kind: 'stage', title: 'Fit the lamp', status: 'active' }]);
  await expect(page.locator('#log-title')).toBeVisible({ timeout: LIVE });
  await expect(page.locator('#log')).toContainText('Fit the lamp');
  expect(await page.evaluate(() => performance.timeOrigin)).toBe(loaded);
});

test('the revision of the last visit is kept in the browser, and what changed since is marked and counted', async ({ page }) => {
  await page.goto(address());
  await expect(page.locator('#log-title')).toBeVisible();
  await expect(page.locator('.changed-count')).toHaveCount(0);
  const key = (await read()).yardLog.key;
  const kept = await page.evaluate(() => JSON.parse(localStorage.getItem('yard.visits') ?? '{}'));
  expect(kept[key]).toBe((await read()).revision);
  await page.goto('about:blank');
  write([{ id: 'away', kind: 'note', stage: 'shape', title: 'Written while away', markdown: 'x' }]);
  await page.goto(address());
  await expect(page.locator('.changed-count')).toHaveText('1 block changed since your last visit');
  await expect(page.locator('#block-away')).toHaveClass(/is-new/);
});

test('the Gantt chart is chosen, kept for the next visit, follows changes, and fits the page as the window narrows', async ({ page }) => {
  await page.goto(address());
  await page.getByRole('button', { name: 'Gantt chart' }).click();
  const chart = page.locator('.gantt');
  await expect(chart).toBeVisible();
  await page.reload();
  await expect(chart).toBeVisible();
  write([
    { id: 'shape', kind: 'stage', title: 'Shape the shelf', status: 'done' },
    { id: 'build', kind: 'stage', title: 'Build the shelf', status: 'active' },
  ]);
  await expect(chart.locator('.stage-name', { hasText: 'Build the shelf' })).toBeVisible({ timeout: LIVE });
  const width = async (locator) => (await locator.boundingBox())?.width ?? 0;
  const main = page.locator('#log');
  expect(await width(chart)).toBeLessThanOrEqual((await width(main)) + 1);
  await page.setViewportSize({ width: 1000, height: 900 });
  await expect.poll(async () => (await width(chart)) - (await width(main)), { timeout: LIVE }).toBeLessThanOrEqual(1);
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('the page begins at the sidebar’s edge and reaches the right edge of the window, whatever its width', async ({ page }) => {
  const side = page.locator('#side');
  const shown = page.locator('.page');
  await page.goto(address());
  for (const window of [1280, 2200, 3000]) {
    await page.setViewportSize({ width: window, height: 900 });
    await expect.poll(async () => (await box(shown)).x + (await box(shown)).width).toBe(window);
    const edge = await box(side);
    expect((await box(shown)).x).toBe(edge.x + edge.width);
  }
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('the page keeps its width, the tabs of the views stay in place whichever view is shown, and the stage chosen stays chosen', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(address());
  const main = page.locator('#log');
  const timeline = page.locator('#head .view-tab', { hasText: 'Timeline' });
  await timeline.click();
  await expect(page.locator('.timeline .stage-list')).toBeVisible();
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await chooseStage(page, 'build');
  await expect(page.locator('#side [data-view]')).toHaveCount(0);
  // The head is drawn again at each change, so each box is read once it can be measured.
  const before = { main: await steadyBox(main), entry: await steadyBox(timeline) };
  const drawn = { 'Gantt chart': '.gantt', Tokens: '.tokens', Consultation: '.consultation' };
  for (const [view, selector] of Object.entries(drawn)) {
    await page.locator('#head .view-tab', { hasText: view }).click();
    await expect(page.locator(selector)).toBeVisible();
    const after = { main: await steadyBox(main), entry: await steadyBox(timeline) };
    expect(after.main.width).toBe(before.main.width);
    expect(after.entry.x).toBe(before.entry.x);
    expect(after.entry.y).toBe(before.entry.y);
  }
  await timeline.click();
  await expect(page.locator('.stage-pane #block-build')).toBeVisible();
  expect(new URLSearchParams(new URL(page.url()).hash.slice(1)).get('stage')).toBe('build');
  await page.setViewportSize({ width: 1280, height: 900 });
});

/** The box of what `locator` finds, read again while it is being drawn anew and has none. */
async function steadyBox(locator) {
  let found = null;
  await expect.poll(async () => (found = await locator.boundingBox())).not.toBeNull();
  return /** @type {{ x: number, y: number, width: number, height: number }} */ (found);
}

/** The box of what `locator` finds, which must be drawn. */
async function box(locator) {
  const found = await locator.boundingBox();
  if (!found) throw new Error('nothing drawn');
  return found;
}

test('the inherited Yard Logs are folded beneath their count under the repository, listed when opened, filtered, and kept open', async ({ page }) => {
  await page.goto(address());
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

test('the sidebar runs down the window’s left from top to bottom, on a ground of its own, and stays while the Yard Log scrolls', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 400 });
  await page.goto(address());
  const side = page.locator('#side');
  await expect(side.locator('.wordmark-link')).toBeVisible();
  const menu = await box(side);
  expect([menu.x, menu.y, menu.height]).toEqual([0, 0, 400]);
  expect(await color(side, 'background-color')).not.toBe(await color(page.locator('body'), 'background-color'));
  expect((await box(page.locator('.page'))).x).toBe(menu.x + menu.width);
  await expect(side.locator('.connection')).toHaveText('Live');
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await chooseStage(page, 'shape');
  const pane = page.locator('.stage-pane');
  await pane.evaluate((element) => element.scrollTo(0, element.scrollHeight));
  await expect.poll(() => pane.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  expect(Math.abs((await box(side)).y)).toBeLessThan(1);
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('folding the sidebar leaves a rail of its button, gives its room to the page, and the next visit keeps it folded', async ({ page }) => {
  await page.goto(address());
  const side = page.locator('#side');
  const main = page.locator('#log');
  const shown = page.locator('.page');
  const open = await box(side);
  const gap = (await box(main)).x - (open.x + open.width);
  const fold = page.getByRole('button', { name: 'Fold the sidebar' });
  await expect(fold).toHaveAttribute('aria-expanded', 'true');
  await fold.click();
  await expect(page.locator('#side-lists')).toBeHidden();
  await expect(side.locator('.wordmark-link')).toHaveCount(0);
  await expect(side.locator('.side-head button')).toHaveCount(1);
  await expect.poll(async () => (await box(side)).width).toBe(68);
  const rail = await box(side);
  expect(rail.height).toBe(900);
  expect((await box(shown)).x).toBe(rail.x + rail.width);
  expect((await box(main)).x).toBe(rail.x + rail.width + gap);
  await page.reload();
  const opener = page.getByRole('button', { name: /^Open the sidebar/ });
  await expect(opener).toHaveAttribute('aria-expanded', 'false');
  expect((await box(side)).width).toBe(68);
  await opener.click();
  await expect(page.locator('#side-lists')).toBeVisible();
  await expect.poll(async () => (await box(main)).x).toBe(open.x + open.width + gap);
  await page.evaluate(() => localStorage.removeItem('yard.list'));
});

test('in a window narrower than 860 pixels the open sidebar lies over the page, which keeps only the rail’s room', async ({ page }) => {
  await page.setViewportSize({ width: 700, height: 900 });
  await page.goto(address());
  const side = page.locator('#side');
  const menu = await box(side);
  const shown = await box(page.locator('.page'));
  expect(menu.x).toBe(0);
  expect(shown.x).toBe(68);
  expect(menu.x + menu.width).toBeGreaterThan(shown.x + 120);
  await page.getByRole('button', { name: 'Fold the sidebar' }).click();
  await expect.poll(async () => (await box(side)).width).toBe(68);
  expect((await box(page.locator('.page'))).x).toBe(68);
  await page.evaluate(() => localStorage.removeItem('yard.list'));
  await page.setViewportSize({ width: 1280, height: 900 });
});

/** A branch's name with nowhere to break, and a prompt of several sentences. */
const LONG_BRANCH = 'feature/XYZ-0000_some_very_long_branch_name_without_spaces';
const LONG_PROMPT =
  'Which of the two shelves should take the oak books once the move is done? The lower one holds more of them, but it stands by the door, where the draft dries the wood. The upper one is drier, but it is out of reach for the younger readers, who borrow most of them. Choose before the movers come on Monday, since they will not come back for a second trip.';

/** Routes the listing so that, besides what the page server gives, a submission on `LONG_BRANCH`, in a worktree whose folder has nowhere to break either, waits with `LONG_PROMPT`. */
async function longWait(page) {
  await page.route('**/api/trees', async (route) => {
    const response = await route.fetch();
    const listing = await response.json();
    const wait = {
      repository: setup.tree,
      tree: '/work/oss_loft_worktree_whose_folder_has_nowhere_at_all_to_break',
      main: false,
      branch: LONG_BRANCH,
      submission: 'long',
      sent: { at: since(-60) },
      agent: { host: 'claude-code', session: 's-long' },
      blocks: ['long-q', 'long-a'],
      asked: [
        { id: 'long-q', kind: 'question', text: LONG_PROMPT },
        { id: 'long-a', kind: 'approval', text: 'Approve the move' },
      ],
    };
    await route.fulfill({ response, json: { ...listing, waiting: [...(listing.waiting ?? []), wait] } });
  });
}

/** The sidebar's right edge. */
function sideEdge(page) {
  return page.getByRole('separator', { name: 'Width of the sidebar' });
}

/** Drags the sidebar's right edge `by` pixels to the right. */
async function dragSide(page, by) {
  const grip = await box(sideEdge(page));
  await page.mouse.move(grip.x + grip.width / 2, grip.y + 200);
  await page.mouse.down();
  await page.mouse.move(grip.x + grip.width / 2 + by, grip.y + 200, { steps: 4 });
  await page.mouse.up();
}

/** Every line of the open submissions above the list, measured: how far each runs past the sidebar's right edge, the sideways scroll of the sidebar, and the lines of the long prompt. */
async function measureWaits(page) {
  await expect(page.locator('#side .everywhere .wait-link .branch', { hasText: LONG_BRANCH })).toBeVisible();
  return page.evaluate((prompt) => {
    const side = /** @type {HTMLElement} */ (document.getElementById('side')).getBoundingClientRect();
    const content = /** @type {HTMLElement} */ (document.getElementById('side-content'));
    const section = /** @type {HTMLElement} */ (document.querySelector('#side .everywhere'));
    let past = 0;
    const walker = document.createTreeWalker(section, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const range = document.createRange();
      range.selectNodeContents(node);
      for (const rect of range.getClientRects()) past = Math.max(past, rect.right - side.right);
    }
    const line = /** @type {HTMLElement} */ ([...section.querySelectorAll('.asked > li')].find((item) => item.getAttribute('title') === prompt)?.querySelector('.asked-line'));
    const style = getComputedStyle(line);
    return {
      section: section.getBoundingClientRect().right - side.right,
      past,
      sideways: content.scrollWidth - content.clientWidth,
      lines: line.getBoundingClientRect().height / Number.parseFloat(style.lineHeight),
      cut: line.scrollHeight > line.clientHeight,
    };
  }, LONG_PROMPT);
}

test('with a branch whose name has nowhere to break and a prompt of several sentences, the open submissions stay within the sidebar, the prompt held to three lines', async ({ page }) => {
  await longWait(page);
  await page.goto(address());
  const measured = await measureWaits(page);
  await expect(page.locator('#side .wait-link .branch').last()).toHaveText('feature/XYZ-0000_some_very_long_branch_name_without_spaces');
  expect(measured.section).toBeLessThanOrEqual(0);
  expect(measured.past).toBeLessThanOrEqual(0.5);
  expect(measured.sideways).toBe(0);
  // Three lines, give or take the fraction of a pixel the box rounds to; a fourth would be 4.
  expect(measured.lines).toBeLessThan(3.5);
  expect(measured.cut).toBe(true);
  const item = page.locator('#side .asked > li', { hasText: 'Which of the two shelves' });
  await expect(item).toHaveAttribute('title', LONG_PROMPT);
  expect(await item.locator('.asked-line').evaluate((line) => getComputedStyle(line).webkitLineClamp)).toBe('3');
});

test('dragging the sidebar’s right edge, or moving it by the keyboard, widens it by as much as the page beside it narrows, and the next visit keeps the width', async ({ page }) => {
  await page.goto(address());
  const side = page.locator('#side');
  const shown = page.locator('.page');
  const opened = await box(shown);
  expect((await box(side)).width).toBe(248);
  const handle = sideEdge(page);
  await handle.focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await box(side)).width).toBe(264);
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await expect.poll(async () => (await box(side)).width).toBe(232);
  await dragSide(page, 60);
  await expect.poll(async () => (await box(side)).width).toBe(292);
  const moved = await box(shown);
  expect(moved.x).toBe(292);
  expect(moved.width).toBe(opened.width - 44);
  await dragSide(page, 1000);
  await expect.poll(async () => (await box(side)).width).toBe(480);
  await dragSide(page, -1000);
  await expect.poll(async () => (await box(side)).width).toBe(200);
  await dragSide(page, 92);
  await expect.poll(async () => (await box(side)).width).toBe(292);
  await page.reload();
  await expect.poll(async () => (await box(side)).width).toBe(292);
  // Folded, the sidebar is the rail, with no edge to drag; opened again, it takes the width chosen.
  await page.getByRole('button', { name: 'Fold the sidebar' }).click();
  await expect.poll(async () => (await box(side)).width).toBe(68);
  await expect(handle).toBeHidden();
  await page.getByRole('button', { name: /^Open the sidebar/ }).click();
  await expect.poll(async () => (await box(side)).width).toBe(292);
  await page.evaluate(() => {
    localStorage.removeItem('yard.side-width');
    localStorage.removeItem('yard.list');
  });
});

test('in a window narrower than 860 pixels, the sidebar laid over the page drags wider or narrower, leaves 120 pixels beside it, and holds the open submissions within it', async ({ page }) => {
  await page.setViewportSize({ width: 560, height: 900 });
  await longWait(page);
  await page.goto(address());
  const side = page.locator('#side');
  expect((await box(side)).width).toBe(248);
  await dragSide(page, 40);
  await expect.poll(async () => (await box(side)).width).toBe(288);
  expect((await box(page.locator('.page'))).x).toBe(68);
  await dragSide(page, 1000);
  await expect.poll(async () => (await box(side)).width).toBe(560 - 120);
  const measured = await measureWaits(page);
  expect(measured.section).toBeLessThanOrEqual(0);
  expect(measured.past).toBeLessThanOrEqual(0.5);
  expect(measured.sideways).toBe(0);
  await page.setViewportSize({ width: 400, height: 900 });
  await expect.poll(async () => (await box(side)).width).toBe(400 - 120);
  expect((await measureWaits(page)).past).toBeLessThanOrEqual(0.5);
  await page.evaluate(() => localStorage.removeItem('yard.side-width'));
  await page.setViewportSize({ width: 1280, height: 900 });
});

/**
 * A long day of work, as the page server would give it: twelve stages of fifteen minutes with
 * three tasks each, the last stage's title far too long for the column, in two turns with a
 * folded idle stretch of ten minutes between them.
 */
function longDay() {
  const start = Date.now() - 4 * 3600_000;
  const iso = (minutes) => new Date(start + minutes * 60_000).toISOString().replace(/\.\d+Z$/, 'Z');
  const by = { host: 'claude-code', session: 's1' };
  let keys = 0;
  const key = () => `00000000-0000-7000-9000-${String((keys += 1)).padStart(12, '0')}`;
  const version = (body, minutes) => ({ key: key(), number: 1, act: { at: iso(minutes), revision: 1, by }, body });
  const stages = Array.from({ length: 12 }, (_, index) => {
    const from = index * 15 + (index >= 6 ? 10 : 0);
    const title = index === 11 ? 'The last stage, whose title runs on far longer than any column of names could ever hold' : `Stage ${index + 1}`;
    const tasks = [0, 1, 2].map((each) => ({
      key: key(),
      id: `long-${index}-task-${each}`,
      kind: 'task',
      version: version({ title: `Task ${each + 1} of stage ${index + 1}`, state: 'done' }, from + 5 * each + 5),
      times: { listed: iso(from), started: iso(from + 5 * each), ended: iso(from + 5 * each + 5) },
    }));
    return {
      key: key(),
      id: `long-${index}`,
      kind: 'stage',
      owner: by,
      times: { listed: iso(from), started: iso(from), ended: iso(from + 15) },
      version: version({ title, status: 'done', goal: title }, from + 15),
      blocks: tasks,
    };
  });
  const turns = [
    { started: iso(0), ended: iso(90) },
    { started: iso(100), ended: iso(190) },
  ];
  return { stages, sent: [], activity: [{ session: 's1', turns, plan: [], spec: [], loft: [] }] };
}

/** Opens the page on the long day, in the Gantt chart, deaf to changes; gives the chart's frame. */
async function openLongDay(page) {
  await deaf(page);
  await page.route('**/api/log?*', async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), ...longDay() } });
  });
  await page.goto(address());
  await page.getByRole('button', { name: 'Gantt chart' }).click();
  const frame = page.locator('.gantt-frame');
  await expect(frame).toBeVisible();
  return frame;
}

test('a chart whose time needs more room than the page scrolls sideways within its frame, opening at its latest time, and the page does not', async ({ page }) => {
  const frame = await openLongDay(page);
  const sizes = await frame.evaluate((element) => ({ left: element.scrollLeft, width: element.scrollWidth, shown: element.clientWidth }));
  expect(sizes.width).toBeGreaterThan(sizes.shown);
  expect(sizes.left + sizes.shown).toBeGreaterThanOrEqual(sizes.width - 1);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  const fifteen = await page.locator('.stage-bar').first().boundingBox();
  expect(fifteen?.width ?? 0).toBeGreaterThanOrEqual(15 * 8 - 1);
});

test('a chart the person scrolled opens again where they left it, after the page draws it again and after a reload', async ({ page }) => {
  const frame = await openLongDay(page);
  const left = () => frame.evaluate((element) => element.scrollLeft);
  expect(await left()).toBeGreaterThan(100);
  await frame.evaluate((element) => element.scrollTo({ left: 40 }));
  await expect.poll(left).toBe(40);
  await page.getByRole('button', { name: 'Timeline' }).click();
  await page.getByRole('button', { name: 'Gantt chart' }).click();
  await expect.poll(left).toBe(40);
  await page.reload();
  await frame.waitFor();
  await expect.poll(left).toBe(40);
});

test('while the chart scrolls sideways its names stay in view, and while it scrolls down its axis does, in a frame no taller than the window', async ({ page }) => {
  const frame = await openLongDay(page);
  const name = page.locator('.stage-name').first();
  await frame.evaluate((element) => (element.scrollLeft = 0));
  const before = await name.boundingBox();
  await frame.evaluate((element) => (element.scrollLeft = 400));
  expect((await name.boundingBox())?.x).toBe(before?.x);
  const head = page.locator('.gantt-head');
  const top = await head.boundingBox();
  await frame.evaluate((element) => (element.scrollTop = 300));
  expect(await frame.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  expect((await head.boundingBox())?.y).toBe(top?.y);
  expect((await frame.boundingBox())?.height ?? 0).toBeLessThanOrEqual(900);
});

test('the chart’s frame does not rebound at its edges, and a scroll down it can take no further scrolls the pane that holds it', async ({ page }) => {
  const frame = await openLongDay(page);
  const behavior = await frame.evaluate((element) => {
    const style = getComputedStyle(element);
    return [style.overscrollBehaviorX, style.overscrollBehaviorY];
  });
  expect(behavior).toEqual(['none', 'auto']);
  await frame.evaluate((element) => (element.scrollTop = element.scrollHeight));
  const main = page.locator('#log');
  await main.evaluate((element) => element.scrollTo(0, 0));
  const box = await frame.boundingBox();
  if (!box) throw new Error('the chart has no frame');
  await page.mouse.move(box.x + box.width / 2, box.y + Math.min(box.height, 900 - box.y) / 2);
  await page.mouse.wheel(0, 400);
  await expect.poll(() => main.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
});

test('every name stays inside the column, a long one cut short with an ellipsis', async ({ page }) => {
  await openLongDay(page);
  const crossing = await page.evaluate(() =>
    [...document.querySelectorAll('.name-cell')].filter((cell) => {
      const name = /** @type {HTMLElement | null} */ (cell.querySelector('.lane-label, .stage-name, .task-name'));
      return name && name.getBoundingClientRect().right > cell.getBoundingClientRect().right + 0.5;
    }).length,
  );
  expect(crossing).toBe(0);
  const long = page.locator('.stage-name', { hasText: 'The last stage' });
  expect(await long.evaluate((element) => getComputedStyle(element).textOverflow)).toBe('ellipsis');
  expect(await long.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true);
});

test('dragging the column’s edge widens it within its bounds, and the next visit keeps the width', async ({ page }) => {
  await openLongDay(page);
  const cell = page.locator('.stage-row .name-cell').first();
  const width = async () => (await cell.boundingBox())?.width ?? 0;
  const first = await width();
  const edge = await page.locator('.names-edge').boundingBox();
  if (!edge) throw new Error('the column has no edge');
  const x = edge.x + edge.width / 2;
  const y = edge.y + edge.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y, { steps: 4 });
  await page.mouse.up();
  await expect.poll(width).toBeGreaterThan(first + 55);
  const dragged = await width();
  const again = await page.locator('.names-edge').boundingBox();
  if (!again) throw new Error('the column has no edge');
  await page.mouse.move(again.x + again.width / 2, y);
  await page.mouse.down();
  await page.mouse.move(again.x + 1000, y, { steps: 4 });
  await page.mouse.up();
  await expect.poll(width).toBeLessThanOrEqual(481);
  await page.reload();
  await page.locator('.gantt-frame').waitFor();
  expect(await width()).toBeGreaterThan(dragged);
  await page.evaluate(() => localStorage.removeItem('yard.gantt-names'));
});

test('folding the sidebar widens the Gantt chart into the room the sidebar left, and opening it narrows the chart again', async ({ page }) => {
  const frame = await openLongDay(page);
  const width = () => frame.evaluate((element) => element.clientWidth);
  const before = await width();
  const menu = (await page.locator('#side').boundingBox())?.width ?? 0;
  await page.getByRole('button', { name: 'Fold the sidebar' }).click();
  await expect.poll(width).toBe(before + menu - 68);
  await page.getByRole('button', { name: /^Open the sidebar/ }).click();
  await expect.poll(width).toBe(before);
  await page.evaluate(() => localStorage.removeItem('yard.list'));
});

test('a faint grid lies behind the bars, its lines unbroken by folded idle stretches, which are unhatched', async ({ page }) => {
  await openLongDay(page);
  expect(await page.locator('.stage-row').first().evaluate((element) => getComputedStyle(element).borderTopWidth)).toBe('1px');
  const alpha = (color) => {
    const found = /\/\s*([\d.]+)\)$/.exec(color) ?? /rgba\([^)]*,\s*([\d.]+)\)$/.exec(color);
    return found ? Number(found[1]) : color === 'transparent' ? 0 : 1;
  };
  const gaps = await page.locator('.idle-gap').evaluateAll((elements) => elements.map((element) => getComputedStyle(element).backgroundColor));
  expect(gaps.length).toBeGreaterThan(0);
  for (const color of gaps) expect(alpha(color), `a gap of ${color} lets the line beneath it through`).toBeLessThan(0.2);
  const lines = page.locator('.gantt-lane .grid-line');
  expect(await lines.count()).toBe(await page.locator('.gantt-axis .tick').count());
  expect(await lines.first().evaluate((element) => getComputedStyle(element).borderLeftWidth)).toBe('1px');
  expect(await page.locator('.idle-gap').first().evaluate((element) => getComputedStyle(element).backgroundImage)).toBe('none');
});

test('choosing a stage in the Gantt chart opens the timeline at it', async ({ page }) => {
  await page.goto(address());
  await page.getByRole('button', { name: 'Gantt chart' }).click();
  await page.locator('.stage-name', { hasText: 'Shape the shelf' }).click();
  await expect(page.locator('.timeline .stage-list')).toBeVisible();
  expect(new URLSearchParams(new URL(page.url()).hash.slice(1)).get('stage')).toBe('shape');
  await expect(page.locator('.stage-pane #block-shape')).toBeVisible();
  await expect(page.locator('#row-shape .stage-choose')).toHaveAttribute('aria-current', 'true');
});

test('an open page shows a counted request’s tokens within 2 seconds of the request’s end', async ({ page }) => {
  await page.goto(address());
  await page.locator('#head .view-tab', { hasText: 'Tokens' }).click();
  await expect(page.locator('#tokens')).toBeVisible();
  const events = [
    { session: 's1', dir: setup.tree, at: since(-30), kind: 'turn.start' },
    {
      session: 's1',
      dir: setup.tree,
      at: since(-1),
      kind: 'request',
      model: 'claude-opus-5-5',
      tokens: { input: 4321, cacheRead: 0, cacheWrite: 0, output: 99 },
    },
  ];
  const posted = await postAsMod('/api/events', events);
  expect(posted.status).toBe(200);
  await expect(page.locator('.token-totals dd').first()).toHaveAttribute('title', '4321', { timeout: LIVE });
});

test('an open page shows a counted call within 2 seconds of its start', async ({ page }) => {
  await page.goto(address());
  await page.locator('#head .view-tab', { hasText: 'Consultation' }).click();
  await expect(page.locator('.consultation')).toBeVisible();
  const adapter = {
    format: 'yard-adapter/1',
    version: '1.0.0',
    capabilities: { events: ['turn.start', 'tool.start'], usage: [], nativeQuestions: false, nativePlans: false, taskMirroring: true, consults: true },
  };
  const events = [
    { session: 'consulting', dir: setup.tree, at: since(-30), kind: 'turn.start', adapter },
    { session: 'consulting', dir: setup.tree, at: since(-2), kind: 'tool.start', call: 'c1', tool: 'Read', reads: ['spec'] },
    { session: 'consulting', dir: setup.tree, at: since(-1), kind: 'tool.start', call: 'c2', tool: 'Edit', edits: ['code'] },
  ];
  const posted = await postAsMod('/api/events', events);
  expect(posted.status).toBe(200);
  await expect(page.locator('.consult-mark.consult--specReads').first()).toBeVisible({ timeout: LIVE });
  await page.screenshot({ path: test.info().outputPath('consultation.png'), fullPage: true });
});

test('the page draws the sidebar again only when the list, the Yard Log chosen, the view shown or the sidebar’s fold changes', async ({ page }) => {
  await page.goto(address());
  await page.locator('#head .view-tab', { hasText: 'Tokens' }).click();
  const totals = page.locator('.token-totals dd').first();
  await expect(page.locator('#tokens')).toBeVisible();
  const before = await totals.getAttribute('title');
  // A mark on the sidebar as drawn, which a sidebar drawn again does not carry.
  await page.evaluate(() => document.querySelector('#side .side-head')?.setAttribute('data-mark', 'drawn'));
  const marked = page.locator('#side .side-head[data-mark="drawn"]');
  const request = { session: 's1', dir: setup.tree, at: since(-1), kind: 'request', model: 'claude-opus-5-5', tokens: { input: 1111, cacheRead: 0, cacheWrite: 0, output: 1 } };
  expect((await postAsMod('/api/events', [request])).status).toBe(200);
  await expect.poll(() => totals.getAttribute('title'), { timeout: LIVE }).not.toBe(before);
  await expect(marked).toHaveCount(1);
  await page.getByRole('button', { name: 'Fold the sidebar' }).click();
  await expect(marked).toHaveCount(0);
  await page.evaluate(() => localStorage.removeItem('yard.list'));
});

test('Claude and Codex plans use the same Plan mode bands and approval explanation', async ({ page }) => {
  for (const [host, id, title] of [['claude-code', 'claude', 'Claude shared plan'], ['codex', 'codex', 'Codex shared plan']]) {
    write([
      { id: `shared-${id}`, kind: 'stage', title, status: 'planned' },
      { id: `shared-plan-${id}`, kind: 'plan', stage: `shared-${id}`, title, markdown: 'Build the shelf.', ...(host === 'claude-code' ? { planMode: true } : {}) },
    ], ['--host', host, '--send']);
  }
  await page.goto(address());
  const waiting = waitingModal(page);
  const copy = "Approving authorizes the planned work, subject to the agent's mode and permissions.";
  for (const id of ['claude', 'codex']) {
    const form = waiting.locator('.decision-form').filter({ has: page.locator(`#approve-shared-plan-${id}`) });
    await expect(form.locator('.plan-mode')).toHaveText(copy);
    await form.getByRole('button', { name: 'Approve', exact: true }).click();
    await chooseStage(page, `shared-${id}`);
    await expect(page.locator(`#block-shared-plan-${id} .verdict-word`)).toHaveText('Approved', { timeout: LIVE });
  }
  if (await waiting.isVisible()) await closeWaiting(page);
  for (const id of ['claude', 'codex']) {
    await chooseStage(page, `shared-${id}`);
    const band = page.locator('.mode-band--plan').filter({ has: page.locator(`#block-shared-plan-${id}`) });
    await expect(band).toHaveCount(1);
    await expect(band.locator('.mode-head')).toContainText('Plan mode');
    await expect(band.locator('.plan-mode')).toHaveText(copy);
    await expect(band.locator('.verdict-word')).toHaveText('Approved');
  }
});


test('a Codex session whose cache writes were not measured shows them as unavailable, and its totals file stays as written', async ({ page }) => {
  const source = unmeasuredCodexTotals();
  await page.goto(address());
  await page.locator('#head .view-tab', { hasText: 'Tokens' }).click();
  const row = page.locator('tbody[data-by="session"] tr').filter({ has: page.locator('code[title="unmeasured-cache-write"]') });
  await expect(row).toHaveCount(1);
  await expect(row.locator('td').nth(2)).toHaveText('Unavailable');
  await expect(row.locator('td').nth(2).locator('.share')).toHaveCount(0);
  expect(source.read()).toBe(source.text);
  await page.reload();
  await expect(row.locator('td').nth(2)).toHaveText('Unavailable');
  expect(source.read()).toBe(source.text);
});

test('editing a card keeps its position and creation time while showing its update', async ({ page }) => {
  write([
    { id: 'order-first', kind: 'note', stage: 'shape', title: 'First captured', markdown: 'Before' },
    { id: 'order-second', kind: 'note', stage: 'shape', title: 'Second captured', markdown: 'After' },
  ]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await chooseStage(page, 'shape');
  const first = page.locator('#block-order-first');
  const meta = first.locator('.block-meta');
  await expect(meta).toContainText('Created');
  const created = await meta.locator('time').first().getAttribute('datetime');
  await expect(meta).not.toContainText('Updated');
  write([{ id: 'order-first', kind: 'note', stage: 'shape', title: 'First captured', markdown: 'Edited' }]);
  await expect(meta).toContainText('Updated', { timeout: LIVE });
  await expect(meta.locator('time').first()).toHaveAttribute('datetime', created);
  const cards = page.locator('[id="block-order-first"], [id="block-order-second"]');
  expect(await cards.evaluateAll(elements => elements.map(element => element.id))).toEqual(['block-order-first', 'block-order-second']);
});

test('mixed waiting forms retain submission order through decisions and sending all question answers', async ({ page }) => {
  const question = id => ({ id, kind: 'question', stage: 'shape', prompt: id, header: id, options: [{ label: 'Red' }, { label: 'Blue' }] });
  const sent = write([
    { id: 'mixed-plan', kind: 'plan', stage: 'shape', title: 'Mixed plan', markdown: 'A plan first' },
    question('mixed-first'),
    { id: 'mixed-approval', kind: 'approval', stage: 'shape', title: 'Mixed approval', markdown: 'Approve this' },
    question('mixed-second'),
  ], ['--send']);
  const shown = await read();
  const blocks = shown.stages.flatMap(stage => stage.blocks);
  const key = id => blocks.find(block => block.id === id).key;
  await page.goto(address());
  const panel = page.locator(`#submission-${sent.submission}`);
  const forms = panel.locator('.question-form, .decision-form');
  await expect(forms).toHaveCount(4);
  expect(await forms.evaluateAll(elements => elements.map(element => element.dataset.key))).toEqual(
    ['mixed-plan', 'mixed-first', 'mixed-approval', 'mixed-second'].map(key));
  await panel.locator(`[data-key="${key('mixed-first')}"]`).getByLabel('Red').check();
  await panel.locator('#approve-mixed-plan').click();
  await expect(forms).toHaveCount(3, { timeout: LIVE });
  expect(await forms.evaluateAll(elements => elements.map(element => element.dataset.key))).toEqual(
    ['mixed-first', 'mixed-approval', 'mixed-second'].map(key));
  await expect(panel.locator(`[data-key="${key('mixed-first')}"]`).getByLabel('Red')).toBeChecked();
  await panel.locator(`[data-key="${key('mixed-second')}"]`).getByLabel('Blue').check();
  await expect(panel.getByRole('button', { name: 'Send answers', exact: true })).toHaveCount(1);
  await panel.getByRole('button', { name: 'Send answers', exact: true }).click();
  await expect(forms).toHaveCount(1, { timeout: LIVE });
  await panel.locator('#approve-mixed-approval').click();
  await expect(panel).toBeHidden({ timeout: LIVE });
});

test('same second submissions from different callers retain arrival order in the panel and sidebar', async ({ page }) => {
  const epoch = Math.floor(Date.now() / 1000);
  const approval = id => [{ id, kind: 'approval', stage: 'shape', title: id, markdown: 'Ready' }];
  const earlier = sendAs('z-order', approval('arrival-earlier'), epoch).submission;
  const later = sendAs('a-order', approval('arrival-later'), epoch).submission;
  await page.goto(address());
  const modal = waitingModal(page);
  const selector = `#submission-${earlier}, #submission-${later}`;
  await expect(modal.locator(selector)).toHaveCount(2);
  expect(await modal.locator(selector).evaluateAll(elements => elements.map(element => element.id)))
    .toEqual([`submission-${earlier}`, `submission-${later}`]);
  await expect(page.locator('.everywhere')).toContainText('arrival-later');
  const waits = await page.locator('.everywhere .wait-item').allTextContents();
  expect(waits.findIndex(text => text.includes('arrival-earlier'))).toBeLessThan(waits.findIndex(text => text.includes('arrival-later')));
  await modal.locator('#approve-arrival-earlier').click();
  await expect(modal.locator(`#submission-${earlier}`)).toBeHidden({ timeout: LIVE });
  await modal.locator('#approve-arrival-later').click();
  await expect(modal.locator(`#submission-${later}`)).toBeHidden({ timeout: LIVE });
});

test('typing selects the free form radio while a later named choice sends no retained text', async ({ page }) => {
  const id = 'freeform-radio';
  const sent = write([{ id, kind: 'question', stage: 'shape', prompt: 'Which color?', header: 'Color', ownWords: true,
    options: [{ label: 'Red' }, { label: 'Blue' }] }], ['--send']);
  await page.goto(address());
  const panel = page.locator(`#submission-${sent.submission}`);
  const own = panel.getByRole('radio', { name: 'In your own words', exact: true });
  const text = panel.getByLabel('Your answer', { exact: true });
  const send = panel.getByRole('button', { name: 'Send answers', exact: true });
  await panel.getByRole('radio', { name: 'Red', exact: true }).check();
  await expect(text).toBeHidden();
  await panel.getByRole('button', { name: 'Answer in your own words', exact: true }).click();
  await expect(text).toBeFocused();
  await text.fill('Teal');
  await expect(own).toBeChecked();
  await expect(panel.getByRole('radio', { name: 'Red', exact: true })).not.toBeChecked();
  await text.fill('');
  await expect(own).toBeChecked();
  await expect(send).toBeDisabled();
  await text.fill('Teal');
  await panel.getByRole('radio', { name: 'Blue', exact: true }).check();
  await expect(own).not.toBeChecked();
  await expect(text).toHaveValue('Teal');
  await page.reload();
  await expect(panel.getByRole('radio', { name: 'Blue', exact: true })).toBeChecked();
  await expect(own).not.toBeChecked();
  await expect(text).toHaveValue('Teal');
  const sending = page.waitForRequest(request => request.url().endsWith('/api/answer') && request.method() === 'POST');
  await send.click();
  expect((await sending).postDataJSON().answers).toEqual([{ block: (await read()).stages.flatMap(s => s.blocks).find(b => b.id === id).key, labels: ['Blue'] }]);
  await expect(panel).toBeHidden({ timeout: LIVE });
  const recorded = (await read()).stages.flatMap(s => s.blocks).find(b => b.id === id).answer;
  expect(recorded.labels).toEqual(['Blue']);
  expect(recorded.words).toBeUndefined();
});

test('legacy text stays unselected until editing and explicit free form selection survives reload', async ({ page }) => {
  const id = 'freeform-legacy';
  const sent = write([{ id, kind: 'question', stage: 'shape', prompt: 'Which color?', header: 'Color', ownWords: true,
    options: [{ label: 'Red', recommended: true }, { label: 'Blue' }] }], ['--send']);
  const block = (await read()).stages.flatMap(s => s.blocks).find(b => b.id === id).key;
  await page.goto(address());
  await page.evaluate(({ submission, block }) => {
    localStorage.setItem(`yard.draft.${submission}`, JSON.stringify({ [block]: { labels: [], words: 'Legacy text' } }));
  }, { submission: sent.submission, block });
  await page.reload();
  const panel = page.locator(`#submission-${sent.submission}`);
  const own = panel.getByRole('radio', { name: 'In your own words', exact: true });
  const text = panel.getByLabel('Your answer', { exact: true });
  const send = panel.getByRole('button', { name: 'Send answers', exact: true });
  await expect(text).toHaveValue('Legacy text');
  await expect(own).not.toBeChecked();
  await expect(send).toBeDisabled();
  await text.fill('Green');
  await expect(own).toBeChecked();
  await page.reload();
  await expect(text).toHaveValue('Green');
  await expect(own).toBeChecked();
  const sending = page.waitForRequest(request => request.url().endsWith('/api/answer') && request.method() === 'POST');
  await send.click();
  expect((await sending).postDataJSON().answers).toEqual([{ block, labels: [], words: 'Green' }]);
  await expect(panel).toBeHidden({ timeout: LIVE });
});

test('free form checkboxes combine with named choices and keep selection independently of text', async ({ page }) => {
  const id = 'freeform-multi';
  const sent = write([{ id, kind: 'question', stage: 'shape', prompt: 'Which colors?', header: 'Colors', ownWords: true, multiple: true,
    options: [{ label: 'Red' }, { label: 'Blue' }] }], ['--send']);
  const block = (await read()).stages.flatMap(s => s.blocks).find(b => b.id === id).key;
  await page.goto(address());
  const panel = page.locator(`#submission-${sent.submission}`);
  const own = panel.getByRole('checkbox', { name: 'In your own words', exact: true });
  const text = panel.getByLabel('Your answer', { exact: true });
  const send = panel.getByRole('button', { name: 'Send answers', exact: true });
  await panel.getByRole('checkbox', { name: 'Red', exact: true }).check();
  await panel.getByRole('button', { name: 'Answer in your own words', exact: true }).click();
  await text.fill('Teal');
  await expect(own).toBeChecked();
  await panel.getByRole('checkbox', { name: 'Blue', exact: true }).check();
  await own.uncheck();
  await page.reload();
  await expect(own).not.toBeChecked();
  await expect(text).toHaveValue('Teal');
  await expect(panel.getByRole('checkbox', { name: 'Red', exact: true })).toBeChecked();
  await expect(panel.getByRole('checkbox', { name: 'Blue', exact: true })).toBeChecked();
  await own.check();
  await text.fill('');
  await expect(own).toBeChecked();
  await expect(send).toBeDisabled();
  await text.fill('Amber');
  const sending = page.waitForRequest(request => request.url().endsWith('/api/answer') && request.method() === 'POST');
  await send.click();
  expect((await sending).postDataJSON().answers).toEqual([{ block, labels: ['Red', 'Blue'], words: 'Amber' }]);
  await expect(panel).toBeHidden({ timeout: LIVE });
});

test('the tokens view shows its totals, table, coverage and note with no fold, its counts aligned and its bars thin, and live counts reach it', async ({ page }) => {
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.locator('#head .view-tab', { hasText: 'Tokens' }).click();
  const section = page.locator('#tokens');
  const totals = section.locator('.token-totals');
  await expect(totals).toBeVisible();
  await expect(section.locator('details, summary')).toHaveCount(0);
  for (const part of ['.tokens-table', '.reporting-coverage', '.tokens-note']) await expect(section.locator(part)).toBeVisible();
  expect(await color(totals.locator('dd').first(), 'font-variant-numeric')).toBe('normal');
  const count = section.locator('.tokens-table tbody td.number').first();
  expect(await color(count, 'font-variant-numeric')).toBe('tabular-nums');
  expect(await color(count, 'text-align')).toBe('right');
  const bar = count.locator('.share');
  expect((await box(bar)).height).toBe(4);
  const shown = await box(count);
  const tip = await box(count.locator('.share-fill'));
  expect(tip.x).toBeGreaterThanOrEqual(shown.x);
  const before = Number(await totals.locator('dd').first().getAttribute('title'));
  const posted = await postAsMod('/api/events', [{
    session: 's1', dir: setup.tree, at: since(0), kind: 'request', model: 'claude-opus-5-5',
    tokens: { input: 1, cacheRead: 0, cacheWrite: 0, output: 1 },
  }]);
  expect(posted.status).toBe(200);
  await expect(totals.locator('dd').first()).toHaveAttribute('title', String(before + 1), { timeout: LIVE });
  await expect(section.locator('.tokens-table')).toBeVisible();
});


test('delegated tasks stay in their owner stage through parallel execution, interruption and reassignment', async ({ page }) => {
  const epoch = Math.floor(Date.now() / 1000) - 90;
  const session = 'delegation-browser';
  const owner = ['--session', session];
  const actor = (host, agent) => ({ host, session, agent, agentType: 'builder' });
  const a = { id: 'delegated-a', kind: 'task', stage: 'delegated-stage', title: 'Delegated A', state: 'open', assignee: actor('codex', 'worker-a') };
  const b = { id: 'delegated-b', kind: 'task', stage: 'delegated-stage', title: 'Delegated B', state: 'open', assignee: actor('claude-code', 'worker-b') };
  atEpoch(['write', ...owner], [{ id: 'delegated-stage', kind: 'stage', title: 'Delegated build', status: 'active' }, a, b], epoch);
  atEpoch(['write', ...owner, '--host', 'codex', '--agent', 'worker-a', '--agent-type', 'builder'], [{ ...a, state: 'active' }], epoch + 5);
  atEpoch(['write', ...owner, '--agent', 'worker-b', '--agent-type', 'builder'], [{ ...b, state: 'active' }], epoch + 10);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await page.getByRole('button', { name: 'Timeline', exact: true }).click();
  await chooseStage(page, 'delegated-stage');
  const original = page.locator('#block-delegated-stage');
  const card = original.locator('#block-delegated-a');
  await expect(card.locator('.task-assignee')).toHaveText('Assigned to codex / delegation-browser / worker-a (builder)');
  await expect(original.locator('.pane-kicker .owner')).toHaveText('main agent');
  const end = { session_id: session, cwd: setup.tree, hook_event_name: 'SubagentStop', agent_id: 'worker-a', agent_type: 'builder' };
  atEpoch(['codex', 'hook'], end, epoch + 20);
  await expect(card.locator('.state')).toHaveText('Open', { timeout: LIVE });
  const held = (await read()).stages.flatMap(stage => stage.blocks).find(block => block.id === a.id);
  expect(held.executions).toHaveLength(1);
  expect(held.executions[0].ended).toBe(new Date((epoch + 20) * 1000).toISOString().replace('.000', ''));
  const reassigned = { ...a, assignee: actor('claude-code', 'worker-c'), state: 'active' };
  atEpoch(['write', ...owner], [
    { id: 'delegated-stage', kind: 'stage', title: 'Delegated build', status: 'planned' },
    { id: 'delegated-next', kind: 'stage', title: 'Next work', status: 'active' }, reassigned,
  ], epoch + 25);
  const revision = (await read()).revision;
  atEpoch(['codex', 'hook'], end, epoch + 26);
  expect((await read()).revision).toBe(revision);
  await page.getByRole('button', { name: 'Gantt chart', exact: true }).click();
  const aRow = page.locator('.task-row').filter({ has: page.getByRole('button', { name: 'Delegated A', exact: true }) });
  const bRow = page.locator('.task-row').filter({ has: page.getByRole('button', { name: 'Delegated B', exact: true }) });
  await expect(aRow.locator('.task-assignee')).toContainText('worker-c', { timeout: LIVE });
  await expect(aRow.locator('.task-active')).toHaveCount(2);
  await expect(bRow.locator('.task-active')).toHaveCount(1);
  const active = aRow.locator('.task-active').first();
  await expect(active).toHaveAttribute('title', /worker-a.*15 s/);
  atEpoch(['write', ...owner, '--agent', 'worker-c', '--agent-type', 'builder'], [{ ...reassigned, state: 'done' }], epoch + 40);
  await expect(aRow.locator('.task-done')).toHaveCount(1, { timeout: LIVE });
  await expect(aRow.locator('.task-active').last()).toHaveAttribute('title', /worker-c.*15 s/);
  await page.getByRole('button', { name: 'Timeline', exact: true }).click();
  await expect(original.locator('#block-delegated-a .task-assignee')).toContainText('worker-c');
  expect(await page.locator('#block-delegated-next #block-delegated-a').count()).toBe(0);
});

test('a line set in the face that stands in for Inter takes Inter’s width and height within 2 percent', async ({ page }) => {
  await page.goto(address());
  const sizes = await page.evaluate(async () => {
    await document.fonts.load('400 15px "Inter"');
    await document.fonts.load('600 15px "Inter"');
    const line = 'The page draws each stage of a branch’s Yard Log, its goal and every block it holds.';
    /** @param {string} family @param {number} weight */
    const measure = (family, weight) => {
      const span = document.createElement('span');
      span.textContent = line;
      span.style.cssText = `position:absolute;white-space:nowrap;font:${weight} 15px/normal ${family};`;
      document.body.append(span);
      const { width, height } = span.getBoundingClientRect();
      span.remove();
      return { width, height };
    };
    return [400, 600].map((weight) => ({ inter: measure('"Inter"', weight), fallback: measure('"Inter Fallback"', weight) }));
  });
  for (const { inter, fallback } of sizes) {
    expect(Math.abs(fallback.width - inter.width) / inter.width).toBeLessThan(0.02);
    expect(Math.abs(fallback.height - inter.height) / inter.height).toBeLessThan(0.02);
  }
});

test('a flowchart is drawn by the page in its own design, with orthogonal edges and no label cut, and another kind by Mermaid', async ({ page }) => {
  write([
    { id: 'flowed', kind: 'note', stage: 'shape', title: 'A drawn flow', markdown: '```mermaid\nflowchart TD\n  ask[Ask the person] -->|answered| decide{Decide?}\n  decide -->|yes| build([Build it])\n  decide -.->|no| ask\n  subgraph later [Later work]\n    ship((Ship))\n  end\n  build ==> ship\n```' },
    { id: 'talked', kind: 'note', stage: 'shape', title: 'A conversation', markdown: '```mermaid\nsequenceDiagram\n  Agent->>Person: asks\n  Person-->>Agent: answers\n```' },
  ]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await chooseStage(page, 'shape');
  const flow = page.locator('#block-flowed svg.flow');
  await expect(flow).toBeVisible({ timeout: 10_000 });
  await expect(flow.locator('.flow-node')).toHaveCount(4);
  await expect(flow.locator('.flow-group .flow-group-title')).toHaveText('LATER WORK');
  await expect(flow.locator('.flow-pill')).toHaveCount(3);
  const checked = await flow.evaluate((svg) => {
    const straight = [...svg.querySelectorAll('path.flow-edge')].every((path) => {
      const steps = (path.getAttribute('d') ?? '').match(/[MLA][^MLA]*/g) ?? [];
      /** @type {number[][]} */
      const ends = steps.map((step) => step.trim().slice(1).trim().split(/[\s,]+/).map(Number).slice(-2));
      // Each straight run goes along one axis; the arcs between them turn the elbows.
      return steps.every((step, index) => step[0] !== 'L' || Math.abs(ends[index][0] - ends[index - 1][0]) < 0.5 || Math.abs(ends[index][1] - ends[index - 1][1]) < 0.5);
    });
    const whole = [...svg.querySelectorAll('.flow-node')].every((node) => {
      const shape = /** @type {SVGGraphicsElement} */ (node.querySelector('rect, polygon, circle')).getBBox();
      const text = /** @type {SVGGraphicsElement} */ (node.querySelector('text')).getBBox();
      return text.x >= shape.x && text.x + text.width <= shape.x + shape.width && text.y >= shape.y && text.y + text.height <= shape.y + shape.height;
    });
    return { straight, whole };
  });
  expect(checked).toEqual({ straight: true, whole: true });
  const talked = page.locator('#block-talked .diagram svg');
  await expect(talked).toBeVisible({ timeout: 10_000 });
  await expect(page.locator('#block-talked svg.flow')).toHaveCount(0);
  await page.locator('#block-flowed .diagram-expand').click();
  await expect(page.locator('dialog.modal--diagram svg.flow')).toBeVisible();
});

test('the cards of a question’s options stand side by side, at most three to a row, with the person’s own words beneath, and one beneath another in a narrow window', async ({ page }) => {
  write([{ id: 'cards-q', kind: 'question', stage: 'shape', header: 'Cards', prompt: 'Which card?', options: [{ label: 'Left', detail: 'a', recommended: true }, { label: 'Middle', detail: 'b' }, { label: 'Right', detail: 'c' }, { label: 'Fourth', detail: 'd' }] }], ['--send']);
  for (const [width, across] of [[1440, true], [560, false]]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(address());
    const panel = waitingModal(page);
    await expect(panel).toBeVisible({ timeout: LIVE });
    // In a narrow window the open sidebar lies over the page; the person folds it to answer.
    const fold = page.getByRole('button', { name: 'Fold the sidebar' });
    if (!across && (await fold.isVisible())) await fold.click();
    const form = panel.locator('.question-card', { has: page.locator('.prompt', { hasText: 'Which card?' }) });
    const cards = form.locator('.option-grid > .option-card');
    await expect(cards).toHaveCount(4);
    const [first, second, third, fourth] = [await box(cards.nth(0)), await box(cards.nth(1)), await box(cards.nth(2)), await box(cards.nth(3))];
    expect(Math.abs(first.y - second.y) < 1).toBe(across);
    if (across) {
      expect(Math.abs(first.y - third.y) < 1, 'three to a row').toBe(true);
      expect(fourth.y > first.y + first.height, 'the fourth on the next').toBe(true);
    }
    const own = await box(form.locator('.option-grid + .own-words'));
    const grid = await box(form.locator('.option-grid'));
    expect(own.y).toBeGreaterThan(grid.y + grid.height - 1);
    expect(Math.abs(own.width - grid.width) < 1, 'as wide as the cards').toBe(true);
    const clearing = form.locator('.question-head .clear-choice');
    await expect(clearing).toBeDisabled();
    await form.locator('label.choice', { hasText: 'Middle' }).click();
    await expect(form.locator('.question-state')).toHaveText('Chosen');
    expect(await color(cards.nth(1), 'border-top-color')).toBe('rgb(20, 72, 143)');
    expect(await color(cards.nth(0), 'border-top-color')).not.toBe('rgb(20, 72, 143)');
    await clearing.click();
    await expect(form.locator('.question-state')).toHaveText('Not chosen yet');
    await expect(clearing).toBeDisabled();
  }
  await page.setViewportSize({ width: 1280, height: 900 });
});

test('a wide flowchart keeps its own size and scrolls sideways at 13 pixels, and pointing at a node outlines it and its neighbors in action blue and fades nothing', async ({ page }) => {
  const chain = Array.from({ length: 9 }, (_, n) => `  s${n}[Step ${n} of a long chain] --> s${n + 1}[Step ${n + 1} of a long chain]`).join('\n');
  write([{ id: 'wide-flow', kind: 'note', stage: 'shape', title: 'A wide flow', markdown: `\`\`\`mermaid\nflowchart LR\n${chain}\n\`\`\`` }]);
  await page.goto(address());
  if (await waitingModal(page).isVisible()) await closeWaiting(page);
  await chooseStage(page, 'shape');
  const flow = page.locator('#block-wide-flow svg.flow');
  await expect(flow).toBeVisible({ timeout: 10_000 });
  const scroll = page.locator('#block-wide-flow .diagram-scroll');
  const sizes = await scroll.evaluate((element) => ({ client: element.clientWidth, scroll: element.scrollWidth }));
  expect(sizes.scroll).toBeGreaterThan(sizes.client);
  // It scrolls within its own box: neither the stage's pane nor the main column grows past the window.
  const pane = await box(page.locator('.stage-pane'));
  expect(pane.x + pane.width).toBeLessThanOrEqual(page.viewportSize().width + 0.5);
  expect(await page.locator('#log').evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
  // Drawn at its own size: a label's 13 pixels are 13 on the screen.
  const label = flow.locator('.flow-label').first();
  expect(await label.evaluate((element) => /** @type {SVGGraphicsElement} */ (element).getBoundingClientRect().height)).toBeGreaterThan(12);
  expect(await color(label, 'font-size')).toBe('13px');
  // Pointing at a node outlines it and its neighbor in action blue, and fades nothing.
  const outline = (id) => color(flow.locator(`.flow-node[data-id="${id}"] rect`), 'stroke');
  await flow.locator('.flow-node[data-id="s0"]').hover();
  await expect.poll(() => outline('s1')).toBe('rgb(20, 72, 143)');
  expect(await outline('s0')).toBe('rgb(20, 72, 143)');
  expect(await outline('s5')).not.toBe('rgb(20, 72, 143)');
  expect(await color(flow.locator('.flow-node[data-id="s5"]'), 'opacity')).toBe('1');
  await page.mouse.move(0, 0);
  await expect.poll(() => outline('s1')).not.toBe('rgb(20, 72, 143)');
});

test('a spec-change diagram is drawn as nested panels and cards at its own size, outlines what a card joins and fades nothing, and opens the diff at a chosen card', async ({ page }) => {
  for (const scheme of /** @type {const} */ (['light', 'dark'])) {
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto(address());
    if (await waitingModal(page).isVisible()) await closeWaiting(page);
    await page.evaluate(async () => {
      const { loftView } = await import('./loft/index.js');
      const { add } = await import('./dom.js');
      const node = (key, kind, label, name, parent, change = null) => ({ key, kind, label, name, parent, change });
      const nodes = [
        node('p', 'product', 'P-1', 'Reading List', null),
        node('g', 'feature_group', 'FG-2', 'Sharing', 'p'),
        node('f', 'feature', 'F-3', 'Share a list', 'g', 'changed'),
        node('r', 'requirement', 'RQ-7', 'While a list is shared, the shelf shall refuse edits made through the link.', 'f'),
        node('c1', 'criterion', 'AC-21', 'An edit made through the link is refused, and the link says so.', 'r', 'changed'),
        node('c2', 'criterion', null, 'A reader who follows the link sees the list as it is now.', 'r', 'added'),
        node('c3', 'criterion', 'AC-22', 'The owner sees who opened the link.', 'r', 'removed'),
        node('cmp', 'component', 'CMP-3', 'Link service', null, 'changed'),
      ];
      const report = {
        status: { base: { revision: 'develop', commit: '0123456789abcdef', added: [], changed: [], removed: [] } },
        graph: {
          nodes,
          decisions: [{ key: 'd', kind: 'decision', label: null, name: 'Links are read only', change: 'added' }],
          edges: [{ from: 'f', to: 'cmp', kind: 'realizes' }, { from: 'd', to: 'r', kind: 'subject', role: 'outcome' }],
          diff: nodes.filter((each) => each.change).map((each) => ({ ...each, words: { after: each.name } })),
        },
      };
      document.getElementById('block-spec-test')?.remove();
      const article = document.createElement('article');
      article.id = 'block-spec-test';
      article.className = 'block';
      article.dataset.key = 'spec-test';
      add(article, loftView({ view: 'spec-change', report, recorded: {}, reasons: [] }));
      document.querySelector('.stage-pane .blocks, main, body')?.prepend(article);
    });
    const flow = page.locator('#block-spec-test svg.flow');
    await expect(flow.locator('.spec-card')).toHaveCount(6, { timeout: 10_000 });
    // A diagram wider than its block scrolls within it: the block grows no wider than its pane.
    const [held, pane] = [await box(page.locator('#block-spec-test')), await box(page.locator('.stage-pane'))];
    expect(held.x + held.width).toBeLessThanOrEqual(pane.x + pane.width + 0.5);
    await expect(flow.locator('.spec-panel')).toHaveCount(3);
    await expect(page.locator('#block-spec-test .spec-legend')).toHaveText(/^2 new3 changed1 removed$/);
    // In its block, a compact map of one-line chips, none of whose text runs out of it.
    await expect(flow.locator('.spec-chip')).toHaveCount(6);
    expect(await flow.locator('.spec-name').count()).toBe(0);
    expect(await color(flow.locator('.spec-chip-name').first(), 'font-size')).toBe('12.5px');
    const fits = await flow.evaluate((svg) =>
      [...svg.querySelectorAll('.spec-card')].every((card) => {
        const frame = /** @type {SVGGraphicsElement} */ (card.querySelector('.spec-frame')).getBBox();
        return [...card.querySelectorAll('text')].every((text) => {
          const box = /** @type {SVGGraphicsElement} */ (text).getBBox();
          return box.x >= frame.x && box.x + box.width <= frame.x + frame.width + 0.5 && box.y >= frame.y && box.y + box.height <= frame.y + frame.height + 0.5;
        });
      }),
    );
    expect(fits).toBe(true);
    const bars = { light: ['rgb(25, 158, 112)', 'rgb(37, 106, 191)', 'rgb(227, 73, 72)'], dark: ['rgb(25, 158, 112)', 'rgb(57, 135, 229)', 'rgb(230, 103, 103)'] }[scheme];
    expect(await color(flow.locator('.spec-card--added .spec-bar'), 'fill')).toBe(bars[0]);
    expect(await color(flow.locator('.spec-card--changed .spec-bar'), 'fill')).toBe(bars[1]);
    expect(await color(flow.locator('.spec-card--removed .spec-bar'), 'fill')).toBe(bars[2]);
    // A new criterion without a label shows its kind's prefix.
    expect(await flow.locator('.spec-card[data-key="c2"] .spec-label').textContent()).toBe('AC');
    // Pointing at the decision outlines the Requirement it settles in action blue, and fades nothing.
    const signal = scheme === 'light' ? 'rgb(20, 72, 143)' : 'rgb(142, 197, 242)';
    await flow.locator('.spec-card[data-key="d"]').hover();
    await expect.poll(() => color(flow.locator('.spec-card--context .spec-frame'), 'stroke')).toBe(signal);
    expect(await color(flow.locator('.spec-card[data-key="c3"] .spec-frame'), 'stroke')).not.toBe(signal);
    expect(await color(flow.locator('.spec-card[data-key="c3"]'), 'opacity')).toBe('1');
    await flow.locator('.spec-card[data-key="c1"]').click();
    const entry = page.locator('#block-spec-test .diff li.is-marked');
    await expect(entry).toHaveCount(1);
    await expect(entry).toContainText('An edit made through the link');
    await expect(entry).toBeInViewport();
    // Expanded, the full cards, each name in the page's face at 13 pixels.
    await page.locator('#block-spec-test .diagram-expand').click();
    const expanded = page.locator('dialog.modal[data-modal="diagram"] svg.flow');
    await expect(expanded.locator('.spec-name').first()).toBeVisible({ timeout: 10_000 });
    expect(await color(expanded.locator('.spec-name').first(), 'font-size')).toBe('13px');
    // Dragging it pans, and selects none of its text.
    const name = await box(expanded.locator('.spec-name').first());
    await page.mouse.move(name.x + 2, name.y + name.height / 2);
    await page.mouse.down();
    await page.mouse.move(name.x + 160, name.y + 60, { steps: 8 });
    await page.mouse.up();
    expect(await page.evaluate(() => String(getSelection()))).toBe('');
    await page.keyboard.press('Escape');
  }
  await page.emulateMedia({ colorScheme: 'light' });
});
