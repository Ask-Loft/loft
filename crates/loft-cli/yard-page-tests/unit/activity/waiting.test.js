// What waits on the person in the branch's Yard Log shown, in the panel along the bottom of the
// page: when it opens by itself, when it stays closed, how the person opens it again, and when it
// closes.

import { forget, root } from '../dom.js';

import assert from 'node:assert/strict';
import { afterEach, beforeEach, test } from 'node:test';

import * as prefs from '../../../yard-page/prefs.js';
import { h } from '../../../yard-page/dom.js';
import * as modal from '../../../yard-page/shell/modal.js';
import { logHead, logView } from '../../../yard-page/activity/log.js';
import { openWaiting, waitingModal } from '../../../yard-page/activity/waiting.js';
import { EXPLORE, act, block, log, open, question, stage } from '../fixtures.js';

const window = /** @type {any} */ (globalThis.window);

/** @type {any} */ (globalThis).mermaid = {
  initialize() {},
  async render(_id, text) {
    const escaped = text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
    return { svg: `<svg viewBox="0 0 400 200"><text>${escaped}</text></svg>` };
  },
};

/** @type {string[]} */
let notices = [];
const fetched = globalThis.fetch;

beforeEach(() => {
  forget();
  notices = [];
  globalThis.fetch = async () => new Response(JSON.stringify({ outcome: 'answered', errors: [] }), { status: 200 });
});

afterEach(() => {
  globalThis.fetch = fetched;
});

const where = { tree: '/work/shelf', branch: 'feat/shelf', refresh: () => {}, notify: (text) => notices.push(text) };

/** The dialog of what waits. */
function dialog() {
  return /** @type {any} */ (document.querySelector('dialog.modal[data-modal="waiting"]'));
}

/** A Yard Log's page drawn into the document, with what waits brought into the panel, as the page does. */
function page(shown, more = {}) {
  const at = root();
  const context = {
    tree: '/work/shelf',
    branch: 'feat/shelf',
    last: null,
    now: Date.parse('2026-01-01T12:00:00Z'),
    width: 960,
    refresh: () => {},
    notify: () => {},
    onView: () => {},
    onPick: () => {},
    onWaiting: openWaiting,
    ...more,
  };
  at.append(h('header', { id: 'head', class: 'page-head' }, logHead(shown, context)), logView(shown, context));
  waitingModal(shown, where);
  return at;
}

/** The same Yard Log at a later revision, with `submissions` open. */
function later(shown, submissions, revision = shown.revision + 1) {
  return { ...shown, revision, submissions };
}

test('opening a branch’s Yard Log that has an open submission opens the panel, every open submission in it oldest first', () => {
  const first = question('color', ['Red', 'Blue']);
  const second = question('size', ['Big', 'Small']);
  const shown = log([stage('s', 'S', 'active', [first, second])], {
    submissions: [open([second], '2026-01-01T10:09:00Z'), open([first], '2026-01-01T10:04:00Z', EXPLORE)],
  });
  page(shown);
  assert.ok(dialog().open);
  const panels = [...dialog().querySelectorAll('.modal-body .submission')];
  assert.equal(panels.length, 2);
  assert.deepEqual(panels.map((panel) => panel.querySelector('.question-form').dataset.key), [first.key, second.key]);
  assert.match(panels[0].querySelector('.sent').textContent, /Sent by Explore at/);
  assert.equal(dialog().querySelector('.modal-head h2').textContent, '2 blocks wait on you');
});

test('opening a Yard Log that has an open submission puts the focus on the first block that waits and brings it into view, and a later one moves neither', () => {
  const first = question('color', ['Red', 'Blue']);
  const second = question('size', ['Big', 'Small']);
  const third = question('shape', ['Round', 'Square']);
  const submissions = [open([second], '2026-01-01T10:09:00Z'), open([first], '2026-01-01T10:04:00Z', EXPLORE)];
  const shown = log([stage('s', 'S', 'active', [first, second, third])], { submissions });
  const scrolled = Element.prototype.scrollIntoView;
  /** @type {string[]} */
  const brought = [];
  Element.prototype.scrollIntoView = function scrollIntoView() {
    if (this.id) brought.push(this.id);
  };
  try {
    page(shown);
    assert.equal(document.activeElement?.closest('.question-form')?.dataset.key, first.key);
    assert.deepEqual(brought, [`block-${first.id}`]);
    // A submission sent while the person reads opens the panel and moves neither the focus nor the page.
    brought.length = 0;
    dialog().querySelector('.modal-close').click();
    const field = document.body.appendChild(h('input', { type: 'text' }));
    field.focus();
    waitingModal(later(shown, [...submissions, open([third], '2026-01-01T10:12:00Z')]), where);
    assert.ok(dialog().open);
    assert.equal(document.activeElement, field);
    assert.deepEqual(brought, []);
  } finally {
    Element.prototype.scrollIntoView = scrolled;
  }
});

test('nothing of an open submission is shown above the timeline or the Gantt chart', () => {
  const asked = question('color', ['Red', 'Blue']);
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  for (const view of ['gantt', 'timeline']) {
    prefs.set('view', view);
    const drawn = page(shown);
    assert.ok(!drawn.querySelector('.submission'), `nothing above the ${view}`);
    assert.ok(!drawn.querySelector('.question-form'), `no form above the ${view}`);
  }
});

test('where Yard Log has no open submission, no panel opens and nothing shows above the timeline', () => {
  const drawn = page(log([stage('s', 'S', 'active', [question('color', ['Red', 'Blue'])])]));
  assert.ok(!modal.isOpen('waiting'));
  assert.ok(!drawn.querySelector('.submission'));
  assert.ok(!drawn.querySelector('#open-waiting'));
});

test('a closed, inherited or newer Yard Log opens no panel and offers nothing to answer', () => {
  const asked = question('color', ['Red', 'Blue']);
  const submissions = [open([asked], '2026-01-01T10:04:00Z')];
  const yardLog = { key: 'k', title: 'Shelf', branch: 'feat/shelf', format: 'yardlog/1', closedBy: 'agent', closed: act('2026-01-01T11:00:00Z', 9) };
  for (const shown of [
    log([stage('s', 'S', 'done', [asked])], { submissions, yardLog }),
    log([stage('s', 'S', 'active', [asked])], { submissions, inherited: true }),
    log([stage('s', 'S', 'active', [asked])], { submissions, leftOut: 0 }),
  ]) {
    const drawn = page(shown);
    assert.ok(!modal.isOpen('waiting'));
    assert.ok(!drawn.querySelector('#open-waiting'));
  }
});

test('the panel closes by its close button, and by Escape while the focus is within it', () => {
  const asked = question('color', ['Red', 'Blue']);
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  page(shown);
  assert.ok(dialog().classList.contains('modal--docked'));
  dialog().querySelector('.modal-close').click();
  assert.ok(!dialog().open);
  openWaiting();
  assert.ok(dialog().open);
  const escape = () => new window.KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  document.body.dispatchEvent(escape());
  assert.ok(dialog().open, 'an Escape outside the panel leaves it open');
  dialog().querySelector('input').dispatchEvent(escape());
  assert.ok(!dialog().open);
});

test('a change to Yard Log that sends no new submission leaves the panel closed', () => {
  const asked = question('color', ['Red', 'Blue']);
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  page(shown);
  modal.close('waiting');
  const note = block('note', 'n', { title: 'Meanwhile', markdown: 'x' }, { revision: 4 });
  waitingModal({ ...later(shown, shown.submissions), stages: [stage('s', 'S', 'active', [asked, note])] }, where);
  assert.ok(!dialog().open);
});

test('a submission sent after the panel was closed opens it again', () => {
  const first = question('color', ['Red', 'Blue']);
  const second = question('size', ['Big', 'Small']);
  const shown = log([stage('s', 'S', 'active', [first, second])], { submissions: [open([first], '2026-01-01T10:04:00Z')] });
  page(shown);
  modal.close('waiting');
  waitingModal(later(shown, [...shown.submissions, open([second], '2026-01-01T10:09:00Z')]), where);
  assert.ok(dialog().open);
  assert.equal(dialog().querySelectorAll('.submission').length, 2);
});

/** Another worktree's Yard Log where nothing waits, and where it is shown. */
function elsewhere() {
  const other = log([stage('t', 'T', 'active', [])], { tree: '/work/other' });
  return { other, at: { ...where, tree: '/work/other' } };
}

test('returning to a branch’s Yard Log whose open submission the panel showed opens the panel again', () => {
  const asked = question('color', ['Red', 'Blue']);
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  page(shown);
  assert.ok(dialog().open);
  const { other, at } = elsewhere();
  waitingModal(other, at);
  assert.ok(!dialog().open, 'nothing waits in the other Yard Log');
  // The page draws the Yard Log it left once more while the one it returns to loads.
  waitingModal(other, where);
  assert.ok(!dialog().open);
  waitingModal(shown, where);
  assert.ok(dialog().open);
  assert.equal(dialog().querySelector('.question-form').dataset.key, asked.key);
});

test('a panel the person closed opens again once they return to its Yard Log from another', () => {
  const asked = question('color', ['Red', 'Blue']);
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  page(shown);
  modal.close('waiting');
  waitingModal(later(shown, shown.submissions), where);
  assert.ok(!dialog().open, 'a change within the Yard Log leaves it closed');
  const { other, at } = elsewhere();
  waitingModal(other, at);
  waitingModal(later(shown, shown.submissions, shown.revision + 2), where);
  assert.ok(dialog().open);
});

test('a button among the controls of the page’s head gives the count of the blocks that wait and opens the panel', () => {
  const first = question('color', ['Red', 'Blue']);
  const second = question('size', ['Big', 'Small']);
  const shown = log([stage('s', 'S', 'active', [first, second])], { submissions: [open([first, second], '2026-01-01T10:04:00Z')] });
  const drawn = page(shown);
  modal.close('waiting');
  const button = drawn.querySelector('header#head #open-waiting');
  assert.equal(button.textContent, '2 wait on you');
  button.click();
  assert.ok(dialog().open);
});

test('each waiting block’s button to answer opens the panel at that block’s form', () => {
  const asked = question('color', ['Red', 'Blue']);
  const approval = block('approval', 'ship', { title: 'Ship it', html: '<p>May I?</p>' });
  const shown = log([stage('s', 'S', 'active', [asked, approval])], { submissions: [open([asked, approval], '2026-01-01T10:04:00Z')] });
  const drawn = page(shown);
  modal.close('waiting');
  drawn.querySelector(`article[data-key="${approval.key}"] button.link`).click();
  assert.ok(dialog().open);
  const form = dialog().querySelector(`.decision-form[data-key="${approval.key}"]`);
  assert.ok(form);
  assert.ok(form.contains(document.activeElement), 'the focus is in the block’s form');
});

test('what was chosen or typed and not sent is shown again when the panel opens again', () => {
  const asked = question('color', ['Red', 'Blue'], { ownWords: true });
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  page(shown);
  const blue = dialog().querySelector('input[value="Blue"]');
  blue.checked = true;
  blue.dispatchEvent(new Event('change'));
  const words = dialog().querySelector(`#words-${asked.id}`);
  words.value = 'Or teal';
  words.dispatchEvent(new Event('input'));
  modal.close('waiting');
  openWaiting();
  assert.equal(dialog().querySelector('input[value="Blue"]').checked, false);
  assert.ok(dialog().querySelector(`#words-${asked.id}`).classList.contains('is-chosen'));
  assert.equal(dialog().querySelector(`#words-${asked.id}`).value, 'Or teal');
});

test('accepting the recommendations shows them chosen in the panel at once', () => {
  const asked = question('color', ['Red', 'Blue']);
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  page(shown);
  const accept = [...dialog().querySelectorAll('button')].find((button) => button.textContent === 'Accept the recommendations');
  accept.click();
  const recommended = asked.version.body.options.find((option) => option.recommended).label;
  assert.ok(dialog().querySelector(`input[value="${recommended}"]`).checked);
});

test('the panel closes by itself once nothing in it waits on the person, and the page then says what was sent', async () => {
  const asked = question('color', ['Red', 'Blue']);
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  page(shown);
  const blue = dialog().querySelector('input[value="Blue"]');
  blue.checked = true;
  blue.dispatchEvent(new Event('change'));
  dialog().querySelector('button.primary').click();
  await new Promise((done) => setTimeout(done, 0));
  assert.deepEqual(notices, ['Sent.']);
  waitingModal(later(shown, []), where);
  assert.ok(!dialog().open);
});

test('a diagram in a waiting block is drawn in the panel, as it is in the timeline', async () => {
  const asked = question('color', ['Red', 'Blue'], {
    contextHtml: '<pre><code class="language-mermaid">sequenceDiagram\n  A-&gt;&gt;B: hi</code></pre>',
  });
  const shown = log([stage('s', 'S', 'active', [asked])], { submissions: [open([asked], '2026-01-01T10:04:00Z')] });
  page(shown);
  for (let turn = 0; turn < 5; turn += 1) await new Promise((done) => setTimeout(done, 0));
  const body = dialog().querySelector('.modal-body');
  assert.ok(!body.querySelector('pre > code.language-mermaid'), 'the diagram is still a code block');
  assert.equal(body.querySelector('.diagram svg text')?.textContent, 'sequenceDiagram\n  A->>B: hi');
});
