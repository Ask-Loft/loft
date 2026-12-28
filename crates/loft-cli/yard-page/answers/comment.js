// The person's comments on a block that waits on them: their words without a verdict, which reach
// the agent while the block goes on waiting. Each comment made is shown beneath its block with the
// person and the time; while the block waits, a field beneath them, apart from the controls that
// answer or decide it, sends another. What the person types and has not sent is kept in this
// browser only, and kept there when the page server refuses it.

import * as api from './api.js';
import { h } from '../dom.js';
import { when } from '../format.js';
import { actor } from '../agents.js';
import { getJson, setJson } from '../prefs.js';

/**
 * The comments made on `block`, in the order the person sent them, each with the person and the
 * time; none where it has none.
 * @param {import('../activity/yard-log.js').Block} block
 * @returns {HTMLElement | null}
 */
export function commentList(block) {
  const comments = block.comments ?? [];
  if (!comments.length) return null;
  return h(
    'ul',
    { class: 'comments', 'aria-label': 'Your comments' },
    comments.map((comment) => h(
      'li',
      { class: 'comment', dataset: { key: comment.key } },
      h('span', { class: 'byline' }, actor(comment.act?.by), ' ', h('time', { datetime: comment.act?.at }, when(comment.act?.at))),
      h('p', { class: 'comment-text' }, comment.text),
    )),
  );
}

/**
 * The comments made on `block`, then the field that sends another, for a block that waits on the
 * person. A comment of blanks alone is not sent; one the page server records is forgotten from
 * this browser, and one it refuses stays in the field with what refused it.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {{ tree: string, branch: string, refresh: () => void, notify: (text: string) => void }} where
 * @param {string} [prefix] the prefix of its ids, unique on the page
 */
export function commentField(block, where, prefix = '') {
  const kept = `comment.${block.key}`;
  const id = `${prefix}comment-${block.id}`;
  const text = /** @type {HTMLTextAreaElement} */ (
    h('textarea', {
      id,
      class: 'comment-input',
      rows: 1,
      placeholder: 'Ask or say something without answering',
      oninput: (/** @type {any} */ event) => setJson(kept, event.target.value || null),
    })
  );
  text.value = getJson(kept, '');
  const message = h('p', { class: 'comment-message', role: 'status', 'aria-live': 'polite' });
  const send = h('button', { type: 'button', class: 'secondary', id: `${prefix}send-comment-${block.id}` }, 'Comment');
  send.addEventListener('click', async () => {
    if (!text.value.trim()) {
      message.textContent = 'Write the comment first; a blank one is not sent.';
      text.focus();
      return;
    }
    send.setAttribute('disabled', '');
    message.textContent = 'Sending…';
    const reply = await api.comment(where.tree, where.branch, block.key, text.value);
    send.removeAttribute('disabled');
    if (reply.body?.outcome === 'commented') {
      setJson(kept, null);
      text.value = '';
      message.textContent = 'Comment sent. The block still waits on you.';
    } else {
      const errors = (reply.body?.errors ?? []).map((/** @type {any} */ error) => error.message).join(' ');
      message.textContent = `Not sent: ${errors || `the page server answered ${reply.status}`}.`;
    }
    where.notify(message.textContent);
    where.refresh();
  });
  return h(
    'div',
    { class: 'comment-block', dataset: { key: block.key } },
    commentList(block),
    h('label', { class: 'comment-label', for: id }, 'Comment without answering'),
    h('div', { class: 'comment-row' }, text, send),
    message,
  );
}
