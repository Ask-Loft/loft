// Deciding an Assembly's blocks where its record shows them, in no panel over the page: the bar
// beneath each block that waits on the person's approval, its rejection opened in place of it,
// and the page leading the person to the station where a block waits.

import { forget, root } from '../dom.js';

import assert from 'node:assert/strict';
import { afterEach, beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { openWaiting, waitingModal } from '../../../yard-page/activity/waiting.js';
import { T, atQa, delivered, view } from './delivered.js';
import { open } from '../fixtures.js';

/** @type {any[]} */
let posted = [];
const fetched = globalThis.fetch;

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
  posted = [];
  globalThis.fetch = async (path, init) => {
    posted.push({ path, body: JSON.parse(String(init?.body ?? 'null')) });
    return new Response(JSON.stringify({ outcome: 'answered', errors: [] }), { status: 200 });
  };
});

afterEach(() => {
  globalThis.fetch = fetched;
});

/** Takes the person's verdict off `block` and has its submission wait on the person. */
function waitOn(made, block, at) {
  delete block.outcome;
  block.responses = [];
  made.log.submissions = [open([block], at)];
}

/** The view of `made` at `station` drawn into the page. */
function drawn(made, station) {
  const { shown } = view(made, station);
  root().replaceChildren(shown);
  return shown;
}

/** Lets the page take a request's reply. */
const settled = () => new Promise((resolve) => setTimeout(resolve, 0));

const dialog = () => /** @type {any} */ (document.querySelector('dialog.modal[data-modal="waiting"]'));

test("the plan that waits ends Build's record in a bar that approves it or opens its rejection, and says the person can also answer in the chat", () => {
  const made = delivered();
  const plan = made.blocks.plan;
  waitOn(made, plan, T('11:58'));
  const part = drawn(made, 'build').querySelector('.build-plan');
  const bar = part.lastElementChild;
  assert.ok(bar.matches(`.decision-bar[data-key="${plan.key}"]`), 'the bar ends the plan');
  assert.deepEqual([...bar.querySelectorAll('.decision-row button')].map((control) => control.textContent), ['Approve', 'Reject…']);
  assert.equal(bar.querySelector('.decision-chat').textContent, 'You can also answer in the chat.');
  assert.equal(bar.querySelector('.rejection').hidden, true);
  made.log.submissions[0].agent = { host: 'codex', session: 's2' };
  assert.ok(!drawn(made, 'build').querySelector('.decision-chat'), 'only where the agent runs in Claude Code');
});

test('rejecting puts the station, the reason and the controls that send and cancel it in place of the bar, and Cancel puts the bar back with the reason kept', () => {
  const made = delivered();
  const plan = made.blocks.plan;
  waitOn(made, plan, T('11:58'));
  let shown = drawn(made, 'build');
  /** @type {HTMLElement} */ (shown.querySelector(`#here-reject-${plan.id}`)).click();
  const rejection = shown.querySelector(`#here-rejection-${plan.id}`);
  assert.equal(rejection.hidden, false);
  assert.equal(shown.querySelector('.decision-row').hidden, true, 'in place of the bar');
  assert.equal(shown.querySelector(`#here-reject-${plan.id}`).getAttribute('aria-expanded'), 'true');
  assert.equal(document.activeElement?.id, `here-reason-${plan.id}`);
  const picker = /** @type {HTMLSelectElement} */ (rejection.querySelector(`#here-station-${plan.id}`));
  assert.deepEqual([...picker.options].map((option) => option.textContent), ['Back to Intent', 'Back to Specify', 'Stay at Build']);
  assert.equal(picker.value, 'build');
  assert.equal(rejection.querySelector(`#here-send-rejection-${plan.id}`).textContent, 'Reject the plan');
  const reason = /** @type {HTMLTextAreaElement} */ (rejection.querySelector(`#here-reason-${plan.id}`));
  reason.value = 'Split the import';
  reason.dispatchEvent(new Event('input'));
  /** @type {HTMLElement} */ (rejection.querySelector(`#here-cancel-${plan.id}`)).click();
  assert.equal(rejection.hidden, true);
  assert.equal(shown.querySelector('.decision-row').hidden, false, 'the bar is back');
  shown = drawn(made, 'build');
  assert.equal(shown.querySelector(`#here-rejection-${plan.id}`).hidden, true, 'a canceled rejection stays closed when the page draws again');
  /** @type {HTMLElement} */ (shown.querySelector(`#here-reject-${plan.id}`)).click();
  assert.equal(/** @type {HTMLTextAreaElement} */ (shown.querySelector(`#here-reason-${plan.id}`)).value, 'Split the import', 'the reason is kept');
});

test('an opened rejection stays open while the page draws again', () => {
  const made = delivered();
  const plan = made.blocks.plan;
  waitOn(made, plan, T('11:58'));
  /** @type {HTMLElement} */ (drawn(made, 'build').querySelector(`#here-reject-${plan.id}`)).click();
  assert.equal(drawn(made, 'build').querySelector(`#here-rejection-${plan.id}`).hidden, false);
});

test('a rejection is not sent without its reason, and is sent with the station picked; an approval is sent alone', async () => {
  const made = delivered();
  const plan = made.blocks.plan;
  waitOn(made, plan, T('11:58'));
  const shown = drawn(made, 'build');
  /** @type {HTMLElement} */ (shown.querySelector(`#here-reject-${plan.id}`)).click();
  /** @type {HTMLElement} */ (shown.querySelector(`#here-send-rejection-${plan.id}`)).click();
  await settled();
  assert.deepEqual(posted, []);
  assert.match(shown.querySelector('.decision-bar .send-message').textContent, /^Give the reason for the rejection/);
  const reason = /** @type {HTMLTextAreaElement} */ (shown.querySelector(`#here-reason-${plan.id}`));
  reason.value = 'The spec misses the import';
  /** @type {HTMLSelectElement} */ (shown.querySelector(`#here-station-${plan.id}`)).value = 'specify';
  /** @type {HTMLElement} */ (shown.querySelector(`#here-send-rejection-${plan.id}`)).click();
  await settled();
  assert.deepEqual(posted.map((each) => each.body.answers), [[{ block: plan.key, verdict: 'rejected', reason: 'The spec misses the import', station: 'specify' }]]);
  posted = [];
  /** @type {HTMLElement} */ (drawn(made, 'build').querySelector(`#here-approve-${plan.id}`)).click();
  await settled();
  assert.deepEqual(posted.map((each) => each.body.answers), [[{ block: plan.key, verdict: 'approved' }]]);
});

test('an approval given from the bar after a rejection was canceled sends no reason, though one was typed', async () => {
  const made = delivered();
  const plan = made.blocks.plan;
  waitOn(made, plan, T('11:58'));
  const shown = drawn(made, 'build');
  /** @type {HTMLElement} */ (shown.querySelector(`#here-reject-${plan.id}`)).click();
  const reason = /** @type {HTMLTextAreaElement} */ (shown.querySelector(`#here-reason-${plan.id}`));
  reason.value = 'Split the import';
  reason.dispatchEvent(new Event('input'));
  /** @type {HTMLElement} */ (shown.querySelector(`#here-cancel-${plan.id}`)).click();
  /** @type {HTMLElement} */ (shown.querySelector(`#here-approve-${plan.id}`)).click();
  await settled();
  assert.deepEqual(posted.map((each) => each.body.answers), [[{ block: plan.key, verdict: 'approved' }]]);
});

test("a ship request sent while the Assembly is at QA is decided in Ship's record, before Ship is reached", async () => {
  const made = atQa();
  const ship = made.blocks.ship;
  waitOn(made, ship, T('13:58'));
  const record = drawn(made, 'ship').querySelector('.station-record');
  assert.equal(record.querySelector('.unreached').textContent, 'Not reached yet.');
  assert.match(record.querySelector('.ship-request h3').textContent, /Ship the shelf$/);
  /** @type {HTMLElement} */ (record.querySelector(`#here-approve-${ship.id}`)).click();
  await settled();
  assert.deepEqual(posted.map((each) => each.body.answers), [[{ block: ship.key, verdict: 'approved' }]]);
});

test("an approval sent among a station's blocks that serves no gate ends its card in the same bar", () => {
  const made = delivered();
  const plan = made.blocks.plan;
  const asked = { ...plan, kind: 'approval', key: 'k-sqlite', id: 'sqlite', version: { ...plan.version, key: 'v-sqlite', body: { title: 'Use SQLite', html: '<p>One file.</p>' } }, versions: undefined };
  made.stages.build.blocks.push(asked);
  waitOn(made, asked, T('12:20'));
  const card = view(made, 'build', 'c5').shown.querySelector(`article[data-key="${asked.key}"]`);
  assert.ok(card.classList.contains('is-answered-here'));
  assert.ok(card.querySelector(`.decision-bar[data-key="${asked.key}"] #here-approve-${asked.id}`));
  assert.ok(!card.querySelector('.waits'), 'no link to a panel');
});

test("on an Assembly, the head's button leads to the station where the block waits and puts the focus on its bar, and no panel opens", () => {
  const made = delivered();
  const plan = made.blocks.plan;
  waitOn(made, plan, T('11:58'));
  /** @type {string[]} */
  const shown = [];
  const where = { tree: '/work/shelf', branch: 'feat/shelf', refresh() {}, notify() {}, show: (/** @type {string} */ key) => shown.push(key) };
  drawn(made, 'order');
  waitingModal(made.log, where);
  assert.ok(!dialog()?.open, 'opening the Assembly opens no panel');
  openWaiting();
  assert.deepEqual(shown, [plan.key], 'the page is drawn where the plan waits');
  assert.ok(!dialog()?.open);
  drawn(made, 'build');
  waitingModal(made.log, where);
  assert.equal(document.activeElement?.id, `here-approve-${plan.id}`);
  assert.ok(!dialog()?.open);
});
