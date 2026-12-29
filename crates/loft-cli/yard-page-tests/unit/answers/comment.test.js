// The person's comment on a block that waits on them: a field apart from the answer, in the panel
// and in an Assembly's record, that sends no blank comment, keeps the text the page server refuses,
// and leaves the answer chosen as it was; the comments made shown beneath their block.

import { forget, root } from '../dom.js';

import assert from 'node:assert/strict';
import { afterEach, beforeEach, test } from 'node:test';

import { choose } from '../../../yard-page/answers/answers.js';
import { submissionPanel } from '../../../yard-page/answers/answering.js';
import { decisionBar } from '../../../yard-page/activity/decision-bar.js';
import { card } from '../../../yard-page/activity/blocks.js';
import { questionForm } from '../../../yard-page/answers/question-form.js';
import { commentField } from '../../../yard-page/answers/comment.js';
import { act, answer, block, question } from '../fixtures.js';

/** @type {any[]} */
let posted = [];
/** @type {{ status: number, body: any }} */
let reply = { status: 200, body: { outcome: 'commented', errors: [] } };
const fetched = globalThis.fetch;

beforeEach(() => {
  forget();
  posted = [];
  reply = { status: 200, body: { outcome: 'commented', errors: [] } };
  globalThis.fetch = async (path, init) => {
    posted.push({ path, body: JSON.parse(String(init?.body ?? 'null')) });
    return new Response(JSON.stringify(reply.body), { status: reply.status });
  };
});

afterEach(() => {
  globalThis.fetch = fetched;
});

const where = { tree: '/work/shelf', branch: 'feat/shelf', refresh: () => {}, notify: () => {} };
const sent = { at: '', revision: 1, by: {} };
const settle = () => new Promise((resolve) => setTimeout(resolve, 10));
const PERSON = { name: 'Ada Reader', email: 'ada@example.com' };

/** @param {any} panel @param {string} id @param {string} text */
function type(panel, id, text) {
  const field = panel.querySelector(`#${id}`);
  field.value = text;
  field.dispatchEvent(new Event('input'));
}

/** An Assembly's Yard Log whose submission waits on `waiting`, answerable on the page. @param {any} waiting */
function waitingLog(waiting) {
  const stage = block('stage', 'build', { title: 'Build', status: 'active', station: 'build' });
  return {
    stages: [{ ...stage, blocks: [waiting] }],
    submissions: [{ open: [{ key: 'sub', state: 'open', blocks: [waiting.key], sent: act('2026-01-01T10:00:00Z', 1) }] }],
    yardLog: { closedBy: 'open' },
    inherited: false,
  };
}

test('a question, an approval and a plan that wait each offer the field for a comment in the panel', () => {
  const asked = question('shelf', ['Top', 'Bottom']);
  const approval = block('approval', 'ship', { title: 'Ship it?', markdown: 'x', html: '<p>x</p>' });
  const plan = block('plan', 'build', { title: 'The plan', markdown: 'x', html: '<p>x</p>' });
  const panel = submissionPanel({ key: 's1', state: 'open', blocks: [asked.key, approval.key, plan.key], sent }, [asked, approval, plan], where);
  for (const id of ['shelf', 'ship', 'build']) {
    assert.ok(panel.querySelector(`#comment-${id}`), `no field for ${id}`);
    assert.ok(panel.querySelector(`#send-comment-${id}`), `no control for ${id}`);
  }
  const form = panel.querySelector('.question-form');
  assert.equal(form.querySelector('.comment-block'), null, 'the field stands apart from the answer');
});

test('a question and an approval that wait in an Assembly record offer the field there', () => {
  const approval = block('approval', 'check', { title: 'Check it?', markdown: 'x', html: '<p>x</p>' });
  const bar = decisionBar(waitingLog(approval), approval, where);
  assert.ok(bar?.querySelector('#here-comment-check'));
  const asked = question('shelf', ['Top', 'Bottom']);
  const form = questionForm(asked, 'sub', 'here', commentField(asked, where, 'here-'));
  assert.ok(form.querySelector('#here-comment-shelf'));
});

test('a comment is sent to the page server with the block and its text, and its field is cleared once recorded', async () => {
  const asked = question('shelf', ['Top', 'Bottom']);
  const panel = submissionPanel({ key: 's2', state: 'open', blocks: [asked.key], sent }, [asked], where);
  root().append(panel);
  type(panel, 'comment-shelf', 'Why not both?');
  panel.querySelector('#send-comment-shelf').click();
  await settle();
  assert.deepEqual(posted.map((each) => each.path), ['/api/comment']);
  assert.deepEqual(posted[0].body, { tree: '/work/shelf', branch: 'feat/shelf', block: asked.key, text: 'Why not both?' });
  assert.equal(panel.querySelector('#comment-shelf').value, '');
  assert.equal(localStorage.getItem(`yard.comment.${asked.key}`), null);
});

test('sending a comment leaves the answer chosen as it was', async () => {
  const asked = question('shelf', ['Top', 'Bottom']);
  const draft = choose({}, asked, 'Bottom');
  localStorage.setItem('yard.draft.s3', JSON.stringify(draft));
  const panel = submissionPanel({ key: 's3', state: 'open', blocks: [asked.key], sent }, [asked], where);
  root().append(panel);
  type(panel, 'comment-shelf', 'Why?');
  panel.querySelector('#send-comment-shelf').click();
  await settle();
  assert.deepEqual(JSON.parse(localStorage.getItem('yard.draft.s3')), draft);
  assert.equal(panel.querySelector('input[value="Bottom"]').checked, true);
  assert.ok(posted.every((each) => each.path === '/api/comment'));
});

test('a comment of blanks alone is not sent', async () => {
  const approval = block('approval', 'ship', { title: 'Ship it?', markdown: 'x', html: '<p>x</p>' });
  const panel = submissionPanel({ key: 's4', state: 'open', blocks: [approval.key], sent }, [approval], where);
  root().append(panel);
  type(panel, 'comment-ship', '  \n ');
  panel.querySelector('#send-comment-ship').click();
  await settle();
  assert.equal(posted.length, 0);
});

test('a comment the page server refuses stays in the browser with what refused it', async () => {
  reply = { status: 409, body: { outcome: 'refused', errors: [{ kind: 'no-longer-waits', message: 'block `ship` no longer waits on the person: it was approved in the terminal first' }] } };
  const approval = block('approval', 'ship', { title: 'Ship it?', markdown: 'x', html: '<p>x</p>' });
  const panel = submissionPanel({ key: 's5', state: 'open', blocks: [approval.key], sent }, [approval], where);
  root().append(panel);
  type(panel, 'comment-ship', 'Wait, why?');
  panel.querySelector('#send-comment-ship').click();
  await settle();
  assert.equal(JSON.parse(localStorage.getItem(`yard.comment.${approval.key}`)), 'Wait, why?');
  assert.equal(panel.querySelector('#comment-ship').value, 'Wait, why?');
  assert.match(panel.querySelector('.comment-message').textContent, /approved in the terminal first/);
});

test('a block that no longer waits offers no field, and shows its comments with the person and the time', () => {
  const asked = question('shelf', ['Top', 'Bottom'], {});
  asked.answer = answer(['Top'], 'page');
  asked.comments = [
    { key: 'c1', act: act('2026-01-01T10:02:00Z', 2, PERSON), channel: 'page', text: 'First.' },
    { key: 'c2', act: act('2026-01-01T10:03:00Z', 3, PERSON), channel: 'page', text: 'Second.' },
  ];
  const context = { blocks: new Map([[asked.key, asked]]), decisions: new Map(), marked: new Set(), waiting: new Set(), answerHere: () => null };
  const drawn = card(asked, context);
  assert.equal(drawn.querySelector('.comment-input'), null);
  const shown = [...drawn.querySelectorAll('.comment')];
  assert.deepEqual(shown.map((each) => each.querySelector('.comment-text').textContent), ['First.', 'Second.']);
  assert.match(shown[0].querySelector('.byline').textContent, /Ada Reader/);
  assert.equal(shown[0].querySelector('time').getAttribute('datetime'), '2026-01-01T10:02:00Z');
});
