// An Assembly on the Yard page in a headless Chromium, served by `loft yard serve`: the Rust test
// walks it from Intent to Specify, its intent rejected once with a reason and agreed at its second
// version and its spec diff sent for approval, with a request counted in each of its cycles. The
// tests share that Assembly and run in order: the first approves its spec diff on the page.

import { expect, test } from '@playwright/test';

import { answerInTerminal, postAsMod, setup, since, write } from './yard.js';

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

test('the head gives its tree and branches under its path, and who started it under its start, one at a time, on hover and on focus', async ({ page }) => {
  await page.goto(at());
  const path = page.locator('.assembly-path');
  const start = page.locator('.assembly-start');
  await expect(path.locator('.head-tip')).toBeHidden();
  await path.hover();
  await expect(path.locator('.head-tip')).toBeVisible();
  await expect(path.locator('.head-tip')).toContainText('Branch ');
  await page.locator('#log-title').hover();
  await page.keyboard.press('Tab');
  await path.focus();
  await page.keyboard.press('Tab');
  await expect(start).toBeFocused();
  await expect(start.locator('.head-tip')).toContainText('Started by ');
  await expect(start.locator('.head-tip')).toBeVisible();
  await path.hover();
  await expect(start.locator('.head-tip')).toBeHidden();
});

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

test("a station's record says how its cycle ended, and the cycle's tokens open the costs at that cycle, marked in view through a reload", async ({ page }) => {
  await page.goto(at('order'));
  await expect(page.locator('.cycle-head .cycle-facts')).toContainText(/Passed the gate\s+intent agreed by /);
  const tokens = page.locator('.cycle-tokens');
  await expect(tokens.locator('.figure')).toHaveText('4');
  await tokens.hover();
  await expect(tokens.locator('.head-tip')).toHaveText('Tokens1 input1 cache read1 cache write1 output');
  await tokens.click();
  const costs = page.locator('#costs');
  await expect(costs).toBeVisible();
  const picked = costs.locator('tr.is-picked');
  await expect(picked).toHaveCount(1);
  await expect(picked).toBeInViewport();
  await expect(costs.locator('tbody[data-by="station"] tr:not(.group) th').first()).toHaveText('Intent');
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
  await diff.getByRole('button', { name: 'Show the whole specification' }).click();
  await expect(diff).toHaveClass(/is-whole/);
  await expect(diff.getByRole('button', { name: 'Show only its opening' })).toBeVisible();
  const order = page.locator('.station-pick', { hasText: 'Intent' });
  await order.click();
  await expect(diff).not.toHaveClass(/is-whole/);
  await intent.getByRole('button', { name: 'Show the whole intent' }).click();
  await expect(intent).toHaveClass(/is-whole/);
  await order.click();
  await expect(intent).not.toHaveClass(/is-whole/);
});

test('each point of the answer stands beside the nodes that meet it, and above them across the width of a phone', async ({ page }) => {
  await page.goto(at('order'));
  await page.locator('.document.spec-diff').getByRole('button', { name: 'Show the whole specification' }).click();
  const row = page.locator('.answered .answer-row').first();
  const boxes = async () => [await row.locator('.answer-point').boundingBox(), await row.locator('.answer-met').boundingBox()];
  const [point, met] = await boxes();
  expect(met.x).toBeGreaterThanOrEqual(point.x + point.width);
  expect(Math.abs(met.y - point.y)).toBeLessThanOrEqual(2);
  await page.setViewportSize({ width: 400, height: 800 });
  const [above, beneath] = await boxes();
  expect(beneath.y).toBeGreaterThanOrEqual(above.y + above.height);
  expect(Math.abs(beneath.x - above.x)).toBeLessThanOrEqual(2);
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

test("a label in the plan leads to the node's row of the spec diff and a criterion there to its task in Build's record, each in view, and the browser's back control returns", async ({ page }) => {
  const plan = { id: 'plan', kind: 'plan', stage: 'build', title: 'Build the shelf', gate: 'plan-approved', markdown: 'First RQ-2.' };
  const task = { id: 'store', kind: 'task', stage: 'build', title: 'Store the shelf', state: 'open', detail: 'One table.', serves: [REQUIREMENT] };
  write([plan, task]);
  await page.goto(at('build'));
  const row = page.locator('.task-item', { hasText: 'Store the shelf' });
  await page.locator('.plan-item > details > summary').click();
  await page.locator('.plan-words .node-link').click();
  const led = page.locator(`#node-${REQUIREMENT}`);
  await expect(led.locator('h4')).toBeInViewport();
  await expect(page).toHaveURL(new RegExp(`node=${REQUIREMENT}`));
  await led.locator('.criterion-link').first().click();
  await expect.poll(() => row.evaluate((task) => task.getAnimations().length)).toBe(1);
  await expect(row.locator('summary').first()).toBeInViewport();
  await page.goBack();
  await expect(led.locator('h4')).toBeInViewport();
  await page.reload();
  await expect(led.locator('h4')).toBeInViewport();
});

test("a spec node of the costs leads to its row of the spec diff, shown whole with the row in view", async ({ page }) => {
  write([{ id: 'plan', kind: 'plan', stage: 'build', title: 'Build the shelf', gate: 'plan-approved', markdown: 'First RQ-2.' }], ['--send']);
  answerInTerminal([{ block: 'plan', verdict: 'approved' }]);
  write([{ id: 'store', kind: 'task', stage: 'build', title: 'Store the shelf', state: 'active', detail: 'One table.', serves: [REQUIREMENT] }]);
  const request = { session: 's1', dir: setup.tree, at: since(0), kind: 'request', model: 'claude-opus-5-5', tokens: { input: 5, cacheRead: 5, cacheWrite: 5, output: 5 } };
  expect((await postAsMod('/api/events', [request])).status).toBe(200);
  await page.goto(at('build'));
  await page.locator('.view-tab[data-view="tokens"]').click();
  await page.locator('#costs tbody[data-by="node"] .node-link').click();
  await expect(page.locator('.document.spec-diff')).toHaveClass(/is-whole/);
  const led = page.locator(`#node-${REQUIREMENT}`);
  await expect(led.locator('h4')).toBeInViewport();
});

test('the row a node leads to is lit and fades away, and is lit again as the person is led to it once more', async ({ page }) => {
  write([{ id: 'plan', kind: 'plan', stage: 'build', title: 'Build the shelf', gate: 'plan-approved', markdown: 'First RQ-2.' }]);
  await page.goto(at('build'));
  await page.locator('.plan-item > details > summary').click();
  const link = page.locator('.plan-words .node-link');
  const lit = () => page.locator(`#node-${REQUIREMENT}`).evaluate((row) => row.getAnimations().length);
  for (let time = 0; time < 2; time += 1) {
    await link.click();
    await expect.poll(lit).toBe(1);
    await expect.poll(lit, { timeout: 4000 }).toBe(0);
  }
});

test('at the width of a phone, the record and the costs fit the window and the page never scrolls sideways', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(at('order'));
  // In a narrow window the open sidebar lies over the page; the person folds it to read.
  await page.getByRole('button', { name: 'Fold the sidebar' }).click();
  await expect(page.locator('.cycle-head')).toBeVisible();
  expect(await scrollsSideways(page)).toBe(false);
  await page.locator('.cycle-tokens').click();
  await expect(page.locator('#costs')).toBeVisible();
  expect(await scrollsSideways(page)).toBe(false);
});

/** Opens the Assembly's page and shows its graph. */
async function openGraph(page) {
  await page.goto(at());
  await page.locator('.view-tab[data-view="graph"]').click();
  await expect(page.locator('.graph-canvas')).toBeVisible();
}

/**
 * Where in the window the graph says it draws `name`, or null where it draws no such thing: the
 * pointer is moved over the canvas until the tip is headed by it, and off it again.
 */
function drawnAt(page, name) {
  return page.evaluate((named) => {
    const canvas = document.querySelector('.graph-canvas');
    const tip = document.querySelector('.graph-tip');
    const box = canvas.getBoundingClientRect();
    const move = (type, x, y) => canvas.dispatchEvent(new MouseEvent(type, { clientX: x, clientY: y }));
    let found = null;
    for (let y = box.top + 4; !found && y < box.bottom; y += 4) {
      for (let x = box.left + 4; !found && x < box.right; x += 6) {
        move('mousemove', x, y);
        if (!tip.hidden && tip.querySelector('strong').textContent === named) found = { x, y };
      }
    }
    move('mouseleave', 0, 0);
    return found;
  }, name);
}

test('resting the pointer on a task in the graph says its title in full beside it, within the window, and picking it opens the timeline at the task', async ({ page }) => {
  // The graph draws a stage once it started: the agent carries on from Specify to Build.
  write([{ id: 'specify', kind: 'stage', title: 'specify', status: 'done' }, { id: 'build', kind: 'stage', title: 'build', status: 'active' }]);
  await openGraph(page);
  await expect(page.locator('.assembly-line, .station-record')).toHaveCount(0);
  const task = await drawnAt(page, 'Store the shelf');
  expect(task).not.toBeNull();
  const tip = page.locator('.graph-tip');
  await expect(tip).toBeHidden();
  await page.mouse.move(task.x + 3, task.y + 3);
  await expect(tip.locator('strong')).toHaveText('Store the shelf');
  const box = await tip.boundingBox();
  const { width, height } = page.viewportSize();
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(width);
  expect(box.y + box.height).toBeLessThanOrEqual(height);
  await page.mouse.click(task.x + 3, task.y + 3);
  await expect(page.locator('.view-tab[data-view="timeline"]')).toHaveAttribute('aria-current', 'page');
  const row = page.locator('#block-store');
  await expect(row.locator('summary').first()).toBeInViewport();
});

test('the graph fits the width of the page and the height the window leaves, is laid out again as the window is resized, and never scrolls sideways', async ({ page }) => {
  await openGraph(page);
  const holder = page.locator('.graph-holder');
  const room = () => holder.evaluate((element) => {
    const canvas = element.querySelector('canvas').getBoundingClientRect();
    const box = element.getBoundingClientRect();
    const { clientWidth, scrollWidth, clientHeight, scrollHeight } = element;
    return { wide: canvas.width - clientWidth, over: [scrollWidth - clientWidth, scrollHeight - clientHeight], beneath: window.innerHeight - box.bottom };
  });
  for (const [width, height] of [[1280, 900], [1920, 1080], [900, 700]]) {
    await page.setViewportSize({ width, height });
    const where = `in a window of ${width} by ${height}`;
    await expect.poll(async () => Math.abs((await room()).wide), where).toBeLessThanOrEqual(1);
    const { over, beneath } = await room();
    expect(over, where).toEqual([0, 0]);
    expect(beneath, where).toBeGreaterThanOrEqual(0);
    expect(beneath, where).toBeLessThanOrEqual(60);
    expect(await scrollsSideways(page), where).toBe(false);
  }
});

test('the graph is drawn in the colors of the scheme the browser asks for, and again in the other’s when it asks for that', async ({ page }) => {
  /** The color of the canvas beneath the words of the head of Intent, and that of the page's ground. */
  const colors = (head) => page.evaluate(({ x, y }) => {
    const canvas = document.querySelector('.graph-canvas');
    const box = canvas.getBoundingClientRect();
    const ratio = canvas.width / box.width;
    const drawn = canvas.getContext('2d').getImageData((x - box.left) * ratio, (y + 40 - box.top) * ratio, 1, 1).data;
    const ground = document.body.appendChild(document.createElement('i'));
    ground.style.color = 'var(--canvas)';
    const page = getComputedStyle(ground).color;
    ground.remove();
    return { drawn: `rgb(${drawn[0]}, ${drawn[1]}, ${drawn[2]})`, page };
  }, head);
  await page.emulateMedia({ colorScheme: 'light' });
  await openGraph(page);
  const head = await drawnAt(page, 'Intent');
  await expect.poll(async () => { const { drawn, page: ground } = await colors(head); return drawn === ground; }).toBe(true);
  const light = (await colors(head)).drawn;
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect.poll(async () => { const { drawn, page: ground } = await colors(head); return drawn === ground; }).toBe(true);
  expect((await colors(head)).drawn).not.toBe(light);
});

test('a task an agent lists shows in the open graph within 2 seconds, and a stage of more tasks than the window has room for scrolls down within the graph', async ({ page }) => {
  await openGraph(page);
  expect(await drawnAt(page, 'Import a shelf')).toBeNull();
  const listed = (id, title) => ({ id, kind: 'task', stage: 'build', title, state: 'open', detail: 'One table.', serves: [REQUIREMENT] });
  write([listed('import', 'Import a shelf')]);
  await expect.poll(() => drawnAt(page, 'Import a shelf'), { timeout: LIVE }).not.toBeNull();
  write(Array.from({ length: 400 }, (_, index) => listed(`shelf-${index}`, `Shelf number ${index}`)));
  await page.setViewportSize({ width: 760, height: 420 });
  const holder = page.locator('.graph-holder');
  await expect.poll(() => holder.evaluate((element) => element.scrollHeight - element.clientHeight)).toBeGreaterThan(0);
  expect(await holder.evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
  expect(await scrollsSideways(page)).toBe(false);
});
