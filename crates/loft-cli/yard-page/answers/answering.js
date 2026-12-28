// An open submission as the person answers it: each question's options to choose from, with the
// recommended ones marked and the person's own words where the question allows them; a way to
// accept the recommendations; sending every answer at once, offered only once each question
// has one, beside the count of the questions answered; and approving or rejecting each approval
// or plan, a rejection with its reason; and beneath each block, the person's comments on it and the
// field that sends another. What the person chose and has not sent is kept in this browser only.

import * as api from './api.js';
import { h, html } from '../dom.js';
import { when } from '../format.js';
import { actor } from '../agents.js';
import { getJson, setJson } from '../prefs.js';
import { change, draftOf, follow, keep, prefixOf, questionForm } from './question-form.js';
import { commentField } from './comment.js';
import { PLAN_APPROVAL, acceptRecommendations, answeredCount, readyToSend, toSend, verdictToSend } from './answers.js';

/**
 * @typedef {{ tree: string, branch: string, refresh: () => void, notify: (text: string) => void,
 *   show?: (blockKey: string) => void }} Where `show` draws the page where it answers the block
 *   `blockKey` in place, as an Assembly's record at the block's station.
 */

/**
 * The panel of an open submission and the blocks it waits on, with the stations a rejection of
 * each of an Assembly's blocks may send it to, by the block's key.
 * @param {import('../activity/yard-log.js').Submission} submission
 * @param {import('../activity/yard-log.js').Block[]} waiting
 * @param {Where} where
 * @param {Map<string, { id: string, title: string }[]>} [stations]
 */
export function submissionPanel(submission, waiting, where, stations = new Map()) {
  const questions = waiting.filter((block) => block.kind === 'question');
  return h(
    'section',
    { class: 'submission', id: `submission-${submission.key}`, dataset: { key: submission.key } },
    h(
      'header',
      { class: 'submission-head' },
      h('p', { class: 'sent' }, 'Sent by ', actor(submission.agent ?? submission.sent?.by), ' at ', h('time', { datetime: submission.sent?.at }, when(submission.sent?.at))),
    ),
    waiting.map((block) => block.kind === 'question'
      ? questionForm(block, submission.key, 'panel', commentField(block, where))
      : decisionForm(block, where, stations.get(block.key) ?? [])),
    questions.length ? sendRow(submission, questions, where, 'panel') : null,
  );
}

/**
 * The control that sends every answer of a submission whose questions are `questions`, offered
 * only once each has an answer, the recommendations' too, and beside them the count of the
 * questions answered and, where the agent that sent it runs in Claude Code, that the person can
 * also answer in the chat; beneath, what came of the send.
 * @param {import('../activity/yard-log.js').Submission} submission
 * @param {import('../activity/yard-log.js').Block[]} questions
 * @param {Where} where
 * @param {import('./question-form.js').Scope} scope
 */
export function sendRow(submission, questions, where, scope) {
  const message = messageLine();
  const send = h('button', { type: 'button', class: 'primary', id: `${prefixOf(scope)}send-${submission.key}` }, 'Send answers');
  const tally = h('p', { class: 'send-count' });
  const chat = submission.agent?.host === 'claude-code' ? ' · You can also answer in the chat.' : '';
  const update = () => {
    const draft = draftOf(submission.key);
    const ready = readyToSend(draft, questions);
    send.toggleAttribute('disabled', !ready);
    send.title = ready ? '' : 'Answer each question to send';
    const { answered, asked } = answeredCount(draft, questions);
    tally.textContent = `${answered} of ${asked} answered${chat}`;
  };
  send.addEventListener('click', async () => {
    const draft = draftOf(submission.key);
    if (!readyToSend(draft, questions)) return;
    send.setAttribute('disabled', '');
    message.textContent = 'Sending…';
    const reply = await api.answer(where.tree, where.branch, toSend(draft, questions));
    if (isRecorded(reply)) keep(submission.key, {});
    else update();
    message.textContent = sentWords(reply);
    where.notify(message.textContent);
    where.refresh();
  });
  const recommended = questions.some((block) => block.version.body.options.some((/** @type {any} */ option) => option.recommended));
  const accept = recommended
    ? h(
        'button',
        {
          type: 'button',
          class: 'secondary',
          onclick: () => {
            change(submission.key, acceptRecommendations(draftOf(submission.key), questions));
            where.refresh();
          },
        },
        'Accept the recommendations',
      )
    : null;
  update();
  const asked = questions.map((block) => `${block.key}@${block.version.number}`).join(' ');
  const row = h('div', { class: 'send-block', dataset: { questions: asked } }, h('div', { class: 'send-row' }, send, accept, tally), message);
  follow(scope, row, submission.key, update);
  return row;
}

/**
 * Whether the page server recorded a send: what it did not record stays to be sent again.
 * @param {{ status: number, body: any }} reply
 */
export function isRecorded(reply) {
  return ['answered', 'answered elsewhere'].includes(reply.body?.outcome);
}

/**
 * What the page says once answers are sent.
 * @param {{ status: number, body: any }} reply
 */
export function sentWords(reply) {
  const body = reply.body ?? {};
  if (body.outcome === 'answered') return 'Sent.';
  if (body.outcome === 'answered elsewhere') {
    const where = (body.elsewhere ?? []).map((block) => `${block.id} ${block.channel === 'terminal' ? 'in the terminal' : 'on the page'}`);
    return `Sent. ${where.length ? `Answered elsewhere first, so the first answer is kept: ${where.join(', ')}.` : ''}`.trim();
  }
  return notSentWords(reply);
}

/**
 * What the page says of a request the page server did not record: its errors, else its status.
 * @param {{ status: number, body: any }} reply
 */
export function notSentWords(reply) {
  const errors = (reply.body?.errors ?? []).map((/** @type {any} */ error) => error.message).join(' ');
  return `Not sent: ${errors || `the page server answered ${reply.status}`}.`;
}

/**
 * A line of a form that says what came of its request, for as long as the form stays on the page.
 */
export function messageLine() {
  return h('p', { class: 'send-message', role: 'status', 'aria-live': 'polite', from: 'the form' });
}

/**
 * Where a rejection of an Assembly's block sends it: the block's station, chosen, where the
 * Assembly stays and the agent revises the block, or a station before it; none for a plain Yard
 * Log's block.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {{ id: string, title: string }[]} choices
 * @param {string} [prefix] the prefix of its id, unique on the page
 * @returns {HTMLSelectElement | null}
 */
export function stationPicker(block, choices, prefix = '') {
  if (!choices.length) return null;
  const own = choices.length - 1;
  const picker = /** @type {HTMLSelectElement} */ (
    h(
      'select',
      { id: `${prefix}station-${block.id}` },
      choices.map((choice, at) => h(
        'option',
        { value: choice.id, selected: at === own },
        at === own ? `Stay at ${choice.title}` : `Back to ${choice.title}`,
      )),
    )
  );
  picker.value = choices[own].id;
  return picker;
}

/**
 * The field for the reason of a rejection of `block`. The reason typed and not sent is kept in
 * this browser, as a chosen answer is, so that a change drawn while the person types does not lose
 * it, and every field drawn of the block shows it.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {string} id
 * @param {number} rows
 */
export function reasonField(block, id, rows) {
  const kept = `reason.${block.key}`;
  const reason = /** @type {HTMLTextAreaElement} */ (h('textarea', { id, rows, oninput: (event) => setJson(kept, event.target.value || null) }));
  reason.value = getJson(kept, '');
  return reason;
}

/**
 * Sends the person's verdict on `block` with the fields given, a rejection only with its reason
 * and to the station chosen, and says in `message` what came of it. The reason kept for the block
 * is forgotten once the page server records the verdict.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {'approved' | 'rejected'} verdict
 * @param {{ reason?: HTMLTextAreaElement, station?: HTMLSelectElement | null }} fields
 * @param {Where} where
 * @param {HTMLElement} message
 * @returns {Promise<boolean>} whether the page server recorded it
 */
export async function sendVerdict(block, verdict, fields, where, message) {
  const sent = verdictToSend(block, verdict, fields.reason?.value, fields.station?.value);
  if (!sent) {
    message.textContent = 'Give the reason for the rejection; it is not sent without one.';
    fields.reason?.focus();
    return false;
  }
  message.textContent = 'Sending…';
  const reply = await api.answer(where.tree, where.branch, [sent]);
  const recorded = isRecorded(reply);
  if (recorded) setJson(`reason.${block.key}`, null);
  message.textContent = reply.body?.outcome === 'answered elsewhere'
    ? 'It was decided elsewhere first, so the first outcome is kept.'
    : sentWords(reply).replace('Sent.', verdict === 'approved' ? 'Approved.' : 'Rejected.');
  where.notify(message.textContent);
  where.refresh();
  return recorded;
}

/**
 * Approving or rejecting an approval or a plan; a rejection of an Assembly's block names where
 * the Assembly goes.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {Where} where
 * @param {{ id: string, title: string }[]} [choices]
 */
function decisionForm(block, where, choices = []) {
  const body = block.version.body;
  const reason = reasonField(block, `reason-${block.id}`, 2);
  reason.placeholder = 'Why it is rejected';
  const station = stationPicker(block, choices);
  const message = messageLine();
  const decide = (/** @type {'approved' | 'rejected'} */ verdict) => sendVerdict(block, verdict, { reason, station }, where, message);
  return h(
    'div',
    { class: 'decision-form', dataset: { key: block.key } },
    h('h4', {}, h('span', { class: 'kind' }, block.kind === 'plan' ? 'Plan' : 'Approval'), ' ', body.title),
    block.kind === 'plan' ? h('p', { class: 'plan-mode' }, PLAN_APPROVAL) : null,
    html(body.html ?? ''),
    h(
      'div',
      { class: 'decide-row' },
      h('button', { type: 'button', class: 'primary', id: `approve-${block.id}`, onclick: () => decide('approved') }, 'Approve'),
      h('label', { class: 'reason', for: `reason-${block.id}` }, 'Reason for a rejection', reason),
      station
        ? h('label', { class: 'station', for: `station-${block.id}` }, 'A rejection sends the Assembly', station)
        : null,
      h('button', { type: 'button', class: 'danger', id: `reject-${block.id}`, onclick: () => decide('rejected') }, 'Reject'),
    ),
    message,
    commentField(block, where),
  );
}
