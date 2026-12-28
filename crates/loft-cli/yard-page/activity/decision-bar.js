// An approval or a plan of an Assembly as the person decides it where the Assembly's record shows
// it, in no panel over the page: a bar with the control that approves it and the control that opens
// its rejection, and, where the agent that sent it runs in Claude Code, that the person can also
// answer in the chat. The rejection opens in place of the bar: the station it sends the Assembly
// to, the field for the reason, the control that sends it and the control that cancels it, which
// puts the bar back. The reason typed and not sent is kept in this browser, as the panel keeps it.
// Beneath them stand the person's comments on it and the field that sends another.

import { h } from '../dom.js';
import { answerable, blocksByKey, openSubmissions, waitingBlocks } from './yard-log.js';
import { rejectionStations } from '../answers/answers.js';
import { messageLine, reasonField, sendVerdict, stationPicker } from '../answers/answering.js';
import { commentField } from '../answers/comment.js';

/** The blocks whose rejection the person opened, by key, so that the page drawn again keeps it open. @type {Set<string>} */
const rejecting = new Set();

/**
 * What the person calls `block` in the control that rejects it, and what the agent does with the
 * reason.
 * @param {import('../activity/yard-log.js').Block} block
 * @returns {{ name: string, after: string }}
 */
function wordsOf(block) {
  switch (block.version.body.gate) {
    case 'intent-agreed':
      return { name: 'intent', after: 'The agent takes your reason back to the discussion and sends the intent again.' };
    case 'spec-approved':
      return { name: 'specification', after: 'The agent revises the specification with your reason and sends it again.' };
    case 'ship-approved':
      return { name: 'request', after: 'The agent takes your reason, goes back to the station it concerns and asks again.' };
    default:
      return block.kind === 'plan'
        ? { name: 'plan', after: 'The agent revises the plan with your reason and sends it again.' }
        : { name: 'approval', after: 'The agent takes your reason back to its work.' };
  }
}

/**
 * The open submission of `log` that waits on `block`, where one does.
 * @param {any} log
 * @param {import('../activity/yard-log.js').Block} block
 */
function submissionOf(log, block) {
  const blocks = blocksByKey(log);
  return openSubmissions(log).find((submission) => waitingBlocks(submission, blocks).some((each) => each.key === block.key));
}

/**
 * The bar that decides `block` of the Assembly whose Yard Log is `log`, while it waits on the
 * person; none where it does not, or where the page takes no answer for `log`.
 * @param {any} log
 * @param {import('../activity/yard-log.js').Block | undefined} block
 * @param {import('../answers/answering.js').Where} where
 * @returns {HTMLElement | null}
 */
export function decisionBar(log, block, where) {
  const submission = block && answerable(log) ? submissionOf(log, block) : undefined;
  if (!block || !submission) return null;
  const id = (/** @type {string} */ name) => `here-${name}-${block.id}`;
  const words = wordsOf(block);
  const reason = reasonField(block, id('reason'), 3);
  const station = stationPicker(block, rejectionStations(log, block), 'here-');
  const message = messageLine();
  const opener = h('button', { type: 'button', class: 'secondary', id: id('reject'), 'aria-controls': id('rejection'), 'aria-expanded': 'false' }, 'Reject…');
  const bar = h(
    'div',
    { class: 'decision-row' },
    h('button', { type: 'button', class: 'primary', id: id('approve'), onclick: () => sendVerdict(block, 'approved', {}, where, message) }, 'Approve'),
    opener,
    submission.agent?.host === 'claude-code' ? h('span', { class: 'decision-chat' }, 'You can also answer in the chat.') : null,
  );
  const rejection = h(
    'div',
    { class: 'rejection', id: id('rejection') },
    station ? h('label', { class: 'rejection-field', for: station.id }, 'Where the rejection sends the Assembly', station) : null,
    h('label', { class: 'rejection-field', for: reason.id }, 'Why you reject it', reason),
    h('p', { class: 'rejection-hint' }, words.after),
    h(
      'div',
      { class: 'rejection-actions' },
      h('button', { type: 'button', class: 'primary', id: id('send-rejection'), onclick: async () => { if (await sendVerdict(block, 'rejected', { reason, station }, where, message)) rejecting.delete(block.key); } }, `Reject the ${words.name}`),
      h('button', { type: 'button', class: 'link', id: id('cancel'), onclick: () => { show(false); opener.focus(); } }, 'Cancel'),
    ),
  );
  /** @param {boolean} open */
  const show = (open) => {
    bar.hidden = open;
    rejection.hidden = !open;
    opener.setAttribute('aria-expanded', open ? 'true' : 'false');
    if (open) rejecting.add(block.key);
    else rejecting.delete(block.key);
  };
  opener.addEventListener('click', () => {
    show(true);
    reason.focus();
  });
  show(rejecting.has(block.key));
  return h('div', { class: 'decision-bar', id: id('decision'), dataset: { key: block.key } }, bar, rejection, message, commentField(block, where, 'here-'));
}
