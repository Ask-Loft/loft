// A change drawn into the page: what it alters is drawn anew, and everything else stays the very
// element it was, with what the person sees and does in it. Each test draws a view, changes what
// it is drawn from and draws it again, and holds the elements before against those after.

import { forget, root } from '../dom.js';

import assert from 'node:assert/strict';
import { afterEach, beforeEach, test } from 'node:test';

import * as inherited from '../../../yard-page/answers/inherited.js';
import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { drawAll } from '../../../yard-page/diagrams/diagrams.js';
import { h } from '../../../yard-page/dom.js';
import { assemblyHead } from '../../../yard-page/assembly/head/head.js';
import { change } from '../../../yard-page/answers/question-form.js';
import { logView } from '../../../yard-page/activity/log.js';
import { repaint } from '../../../yard-page/drawing/repaint.js';
import { drawSidebar } from '../../../yard-page/shell/trees.js';
import { tick } from '../../../yard-page/drawing/total.js';
import { NODES, T, atQa, delivered, drawing, view } from '../assembly/delivered.js';
import { block, log, open, stage } from '../fixtures.js';

/** @type {any} */ (globalThis).mermaid = {
  initialize() {},
  async render(_id, text) {
    return { svg: `<svg viewBox="0 0 400 200"><text>${text}</text></svg>` };
  },
};

const fetched = globalThis.fetch;

/** @type {HTMLElement} */
let page;

beforeEach(() => {
  forget();
  kept.reset();
  inherited.forget();
  for (const name of ['inherited', 'repositories', 'kept', 'order']) prefs.set(name, null);
  prefs.set('view', 'timeline');
  page = root();
});

afterEach(() => {
  globalThis.fetch = fetched;
});

/** Lets the drawings and the requests asked for finish. */
async function settled() {
  for (let turn = 0; turn < 5; turn += 1) await new Promise((resolve) => setTimeout(resolve, 0));
}

/** The element `selector` finds on the page. */
const part = (/** @type {string} */ selector) => /** @type {any} */ (page.querySelector(selector));

/** Draws `shown` into the page as a change is drawn. */
function draw(shown) {
  repaint(page, shown);
  drawAll(page);
}

/** Draws the plain Yard Log `shown`. */
const drawLog = (shown) => draw(logView(shown, /** @type {any} */ (drawing().context)));

/** Draws the Assembly `made` at `station` and `cycle`. */
const drawAt = (made, station, cycle) => draw(view(made, station, cycle).shown);

/** Writes the next version of `each` with `body` over its own. */
function revise(each, body) {
  const version = { ...each.version, key: `${each.version.key}+`, number: each.version.number + 1, body: { ...each.version.body, ...body } };
  Object.assign(each, { version, versions: [...each.versions, version], versionCount: each.versionCount + 1 });
}

/** Which of the elements `found` gives, by name, are the same after `act` as before it. */
function stays(found, act) {
  const before = found();
  act();
  const after = found();
  return Object.fromEntries(Object.keys(before).map((name) => [name, Boolean(before[name]) && before[name] === after[name]]));
}

/** The elements `selectors` find, by name. */
const at = (selectors) => () => Object.fromEntries(Object.entries(selectors).map(([name, selector]) => [name, part(selector)]));

/** A note whose Markdown holds a diagram of `source`. */
const diagramNote = (id, source) => block('note', id, { title: id, html: `<p>As drawn.</p><pre><code class="language-mermaid">${source}</code></pre>` });

test('a block a change leaves as it was stays in place with its diagram drawn, while the block revised beside it is drawn anew', async () => {
  const [still, revised] = [diagramNote('still', 'pie title Still'), diagramNote('revised', 'pie title First')];
  const shown = log([stage('now', 'Now', 'active', [still, revised])]);
  drawLog(shown);
  await settled();
  assert.ok(part('#block-still .diagram svg'), 'drawn');
  revise(revised, { html: '<pre><code class="language-mermaid">pie title Second</code></pre>' });
  const same = stays(at({ still: '#block-still', diagram: '#block-still .diagram svg', revised: '#block-revised', head: '.stage-head' }), () => drawLog(shown));
  assert.deepEqual(same, { still: true, diagram: true, revised: false, head: true });
  await settled();
  assert.equal(part('#block-revised .diagram svg').textContent, 'pie title Second');
});

test('a block added takes its place among those that stay, and one that Yard Log no longer holds leaves the page', () => {
  const [first, last, added] = ['first', 'last', 'added'].map((id) => block('note', id, { title: id, html: `<p>${id}</p>` }));
  const now = stage('now', 'Now', 'active', [first, last]);
  const order = () => [...page.querySelectorAll('.blocks > article')].map((each) => each.id);
  drawLog(log([now]));
  now.blocks = [first, added, last];
  assert.deepEqual(stays(at({ first: '#block-first', last: '#block-last' }), () => drawLog(log([now]))), { first: true, last: true });
  assert.deepEqual(order(), ['block-first', 'block-added', 'block-last']);
  now.blocks = [added, last];
  assert.deepEqual(stays(at({ added: '#block-added', last: '#block-last' }), () => drawLog(log([now]))), { added: true, last: true });
  assert.deepEqual(order(), ['block-added', 'block-last']);
});

test('in the list of stages, only the row of the stage that changed is drawn anew, and another order moves the rows as they are', () => {
  const stages = ['one', 'two', 'three'].map((id) => stage(id, id, id === 'two' ? 'active' : 'done', [block('note', `${id}-note`, { title: id })]));
  const shown = log(stages);
  drawLog(shown);
  stages[1].version.body.title = 'Two, renamed';
  const rows = at({ one: '#row-one', two: '#row-two', three: '#row-three' });
  assert.deepEqual(stays(rows, () => drawLog(shown)), { one: true, two: false, three: true });
  const order = () => [...page.querySelectorAll('.stages > li.station')].map((each) => each.id);
  const before = order();
  prefs.set('order', 'oldest');
  assert.deepEqual(stays(rows, () => drawLog(shown)), { one: true, two: true, three: true });
  assert.deepEqual(order(), before.reverse());
});

test("a change to a task of Build's record redraws its row and the criterion it builds, and leaves the other tasks and the documents in place", () => {
  const made = delivered();
  drawAt(made, 'build', 'c5');
  const { store, importing } = made.blocks;
  const same = stays(
    at({
      store: `#block-${store.id} > .row-fold > summary`,
      other: `#block-${importing.id}`,
      line: '.assembly-line',
      intent: '.document.intent',
      spec: '.document.spec-diff',
      radius: '.document.spec-diff .touched',
      head: '.cycle-head',
      criterion: `#node-${NODES.criterion.key}`,
    }),
    () => {
      store.version.body.title = 'Store the shelf, renamed';
      drawAt(made, 'build', 'c5');
    },
  );
  assert.deepEqual(same, { store: false, other: true, line: true, intent: true, spec: true, radius: true, head: true, criterion: false });
  assert.match(part(`#block-${store.id} .row-title`).textContent, /renamed/);
});

test('in the costs, only the rows whose tokens changed are drawn anew', () => {
  prefs.set('view', 'tokens');
  const made = delivered();
  drawAt(made);
  const row = (/** @type {string} */ by) => [...page.querySelectorAll(`tbody[data-by="${by}"] tr`)];
  const rows = () => ({ gate: row('gate')[1], node: row('node')[1], stage: row('stage')[1] });
  const same = stays(rows, () => {
    made.log.tokenSums.stages[0].tokens = { ...made.log.tokenSums.stages[0].tokens, output: 900 };
    drawAt(made);
  });
  assert.deepEqual(same, { gate: true, node: true, stage: false });
});

test('a fold of a block that stayed in place is kept as the person folds it afterwards', () => {
  const [folded, revised] = [block('note', 'folded', { title: 'Folded', html: '<p>In it.</p>', folded: true }), block('note', 'revised', { title: 'Other', html: '<p>1</p>' })];
  const shown = log([stage('now', 'Now', 'active', [folded, revised])]);
  drawLog(shown);
  revise(revised, { html: '<p>2</p>' });
  drawLog(shown);
  const fold = part('#block-folded details.fold');
  fold.open = true;
  revise(revised, { html: '<p>3</p>' });
  drawLog(shown);
  assert.ok(part('#block-folded details.fold') === fold, 'the fold the person opened is the one on the page');
  assert.equal(fold.open, true);
  kept.flush();
  kept.reset();
  page.replaceChildren();
  drawLog(shown);
  assert.equal(part('#block-folded details.fold').open, true, 'as after a reload');
});

test('a document shown whole stays in place, and its control folds it once the change is drawn', () => {
  const made = delivered();
  drawAt(made, 'build', 'c5');
  const intent = () => part('.document.intent');
  intent().querySelector('.document-toggle').click();
  const same = stays(at({ intent: '.document.intent', words: '.document.intent .document-whole > .prose' }), () => {
    made.blocks.store.version.body.title = 'Renamed';
    drawAt(made, 'build', 'c5');
  });
  assert.deepEqual(same, { intent: true, words: true });
  assert.ok(intent().classList.contains('is-whole'));
  intent().querySelector('.document-toggle').click();
  assert.ok(!intent().classList.contains('is-whole'));
  assert.equal(intent().querySelector('.document-whole').hasAttribute('inert'), true);
});

/** The Assembly with its plan waiting on the person, drawn at Build's cycle where its tasks stand. */
function planWaits() {
  const made = delivered();
  delete made.blocks.plan.outcome;
  made.blocks.plan.responses = [];
  made.log.submissions = [open([made.blocks.plan], T('11:58'))];
  drawAt(made, 'build', 'c5');
  return made;
}

test('the bar that decides a plan keeps the station picked, the reason typed and why the answer was not sent through a change elsewhere', async () => {
  globalThis.fetch = /** @type {any} */ (async () => new Response(JSON.stringify({ outcome: 'refused', errors: [{ message: 'The lock is held.' }] }), { status: 409 }));
  const made = planWaits();
  const { plan, store } = made.blocks;
  part(`#here-reject-${plan.id}`).click();
  const station = part(`#here-station-${plan.id}`);
  const reason = part(`#here-reason-${plan.id}`);
  station.value = 'specify';
  reason.value = 'It misses the import.';
  reason.dispatchEvent(new Event('input'));
  reason.focus();
  part(`#here-send-rejection-${plan.id}`).click();
  await settled();
  store.version.body.title = 'Renamed';
  const same = stays(at({ bar: '.decision-bar', station: `#here-station-${plan.id}` }), () => drawAt(made, 'build', 'c5'));
  assert.deepEqual(same, { bar: true, station: true });
  assert.equal(station.value, 'specify');
  assert.ok(document.activeElement === reason, 'the focus stays where the person types');
  assert.match(part('.decision-bar .send-message').textContent, /Not sent: The lock is held\./);
  assert.match(part(`#block-${store.id} .row-title`).textContent, /Renamed/);
});

test('a question that stayed in place shows a choice made elsewhere since, as in the panel of what waits', () => {
  const made = delivered();
  const { asked, store } = made.blocks;
  const submission = open([asked], T('12:24'));
  made.log.submissions = [submission];
  drawAt(made, 'build', 'c5');
  const form = '.question-form[data-here]';
  const same = stays(at({ form }), () => {
    store.version.body.title = 'Renamed';
    drawAt(made, 'build', 'c5');
  });
  assert.deepEqual(same, { form: true });
  const [{ label }] = asked.version.body.options;
  change(submission.open[0].key, { [asked.key]: { labels: [label] } });
  assert.deepEqual([...page.querySelectorAll(`${form} .option-input`)].filter((input) => /** @type {any} */ (input).checked).map((input) => input.getAttribute('value')), [label]);
  assert.match(part('.send-count').textContent, /1 of 1 answered/);
});

test("the head's control that sends an Assembly back offers the stations before the one a change moved it to", () => {
  const made = atQa();
  const show = () => repaint(page, ...assemblyHead(made.log, made.assembly, /** @type {any} */ (drawing().context)));
  show();
  assert.deepEqual(stays(at({ pause: '#assembly-pause', back: '#assembly-back' }), show), { pause: true, back: true });
  made.assembly.station = 'build';
  show();
  part('#assembly-back').click();
  assert.deepEqual([...document.querySelectorAll('#back-station option')].map((option) => option.getAttribute('value')), ['order', 'specify']);
});

test('what the page itself placed beside the pointer is no change: the row under it stays', () => {
  const rows = (/** @type {string} */ last) => h('ul', { parts: true }, h('li', {}, h('span', { class: 'rating-why' }, 'Because.')), h('li', {}, last));
  draw(rows('one'));
  part('.rating-why').style.left = '40px';
  assert.deepEqual(stays(at({ first: 'li', last: 'li:last-child' }), () => draw(rows('two'))), { first: true, last: false });
});

/** A listing of two Yard Logs, the second with `waiting` blocks that wait on the person. */
function listing(waiting) {
  const entry = (/** @type {string} */ branch, more = {}) => ({ key: branch, branch, title: branch, inherited: false, closed: false, waiting: 0, running: false, ...more });
  const trees = [entry('feat/shelf'), entry('docs', { waiting })].map((each, index) => ({ tree: `/work/${index}`, main: !index, branch: each.branch, logs: [each], assemblies: [] }));
  return { repositories: [{ repository: '/work/shelf', trees, inherited: 1 }], waiting: [], count: waiting };
}

test('in the sidebar, only the Yard Log that changed is drawn anew, and the carried ones read since show in the fold that stayed', async () => {
  let title = 'Old work';
  globalThis.fetch = /** @type {any} */ (async () => ({ status: 200, text: async () => JSON.stringify({ total: 1, from: 0, logs: [{ key: 'old', branch: 'old', title, inherited: true, closed: true, tree: '/work/shelf' }] }) }));
  prefs.setJson('repositories', { '/work/shelf': true });
  prefs.setJson('inherited', { '/work/shelf': true });
  const show = (/** @type {number} */ waiting) => drawSidebar(page, listing(waiting), null, false, { onToggle() {} });
  show(0);
  await settled();
  const rows = () => {
    const items = [...page.querySelectorAll('.repository > .logs > li')];
    const named = (/** @type {string} */ name) => items.find((item) => item.textContent?.includes(name));
    return { head: part('.side-head'), other: named('feat/shelf'), changed: named('docs'), carried: part('details.inherited') };
  };
  title = 'Old work, renamed';
  assert.deepEqual(stays(rows, () => show(2)), { head: true, other: true, changed: false, carried: true });
  await settled();
  assert.match(part('.inherited-logs').textContent, /Old work, renamed/);
});

/** When the running Yard Log of `showRunning` was started. */
const START = Date.parse('2026-01-05T12:00:00Z');

/** Draws the sidebar of `listing(waiting)` with its first Yard Log running. */
function showRunning(waiting) {
  const shown = listing(waiting);
  Object.assign(shown.repositories[0].trees[0].logs[0], { running: true, openedAt: new Date(START).toISOString() });
  drawSidebar(page, shown, null, false, { onToggle() {} });
}

test('in the sidebar, a running Yard Log whose time alone has grown stays in place as another one changes, and its time grows on where it stands', (t) => {
  let now = START + 12_000;
  t.mock.method(Date, 'now', () => now);
  showRunning(0);
  const time = part('.is-running [data-start]');
  const words = time.firstChild;
  assert.equal(time.textContent, '12 s');
  now += 1000;
  assert.deepEqual(stays(at({ running: '.logs > .is-running', changed: '.logs > li:not(.is-running)' }), () => showRunning(2)), { running: true, changed: false });
  assert.equal(time.textContent, '13 s', 'the change brings the time up to now');
  tick(page, now + 1000);
  assert.equal(time.textContent, '14 s');
  assert.ok(time.firstChild === words, 'the time is told in the very text it was');
});

test('a running Yard Log carried from another branch stays in its fold as the fold is read again, and its time is brought up to now', async (t) => {
  let now = START + 12_000;
  t.mock.method(Date, 'now', () => now);
  const carried = { key: 'old', branch: 'old', title: 'Old work', inherited: true, closed: false, running: true, openedAt: new Date(START).toISOString(), tree: '/work/shelf' };
  globalThis.fetch = /** @type {any} */ (async () => ({ status: 200, text: async () => JSON.stringify({ total: 1, from: 0, logs: [carried] }) }));
  prefs.setJson('repositories', { '/work/shelf': true });
  prefs.setJson('inherited', { '/work/shelf': true });
  showRunning(0);
  await settled();
  const row = part('.inherited-logs > li');
  assert.equal(row.querySelector('.total').textContent, '12 s');
  showRunning(2);
  // The fold's own reading ends after the sidebar is drawn, and draws its rows once more.
  now += 1000;
  await settled();
  assert.ok(part('.inherited-logs > li') === row, 'the row stays');
  assert.equal(row.querySelector('.total').textContent, '13 s');
});

test('in the sidebar, a running Yard Log is drawn anew once its total says something else than the time that passed', () => {
  showRunning(0);
  part('.is-running .total').title = 'As it was said before';
  assert.deepEqual(stays(at({ running: '.logs > .is-running' }), () => showRunning(0)), { running: false });
});
