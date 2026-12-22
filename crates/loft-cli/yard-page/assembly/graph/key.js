// The key to the shapes and colors of an Assembly's graph, folded behind its button until the
// person opens it, which this browser remembers.

import { h } from '../../dom.js';
import * as prefs from '../../prefs.js';
import { PARTS } from './model.js';

/** The shape of each kind of card, and the color of each state, by the class that draws it. */
const KINDS = [
  ['is-task', 'task'],
  ['is-crew', 'subagents'],
  ['is-wait', 'wait on you'],
  ['is-loft', 'Loft runs and views'],
];
const STATES = [
  ['is-active', 'at work'],
  ['is-fix', 'a fix'],
  ['is-done', 'done'],
  ['is-open', 'not started'],
  ['is-dropped', 'dropped'],
  ['is-crew', 'subagents'],
  ['is-stopped', 'stopped unfinished'],
  ['is-wait', 'wait on you'],
  ['is-loft', 'Loft'],
  ['is-failed', 'failed'],
];

/**
 * A row of the key: each mark of `marks`, drawn by its class, with its words.
 * @param {string} shape
 * @param {string[][]} marks
 * @param {string} [lead]
 */
function row(shape, marks, lead) {
  return h('p', {}, lead ? h('span', {}, lead) : null, marks.map(([mark, words]) => h('span', { class: 'graph-mark' }, h('span', { class: [shape, mark], 'aria-hidden': 'true' }), words)));
}

/**
 * The key and the button that opens and folds it, which calls `onFold` once it has.
 * @param {() => void} onFold
 * @returns {{ button: HTMLElement, key: HTMLElement }}
 */
export function graphKey(onFold) {
  const key = h(
    'div',
    { class: 'graph-key' },
    row('graph-shape', KINDS),
    row('graph-swatch', STATES),
    row('graph-part', PARTS.map(([part, words]) => [`is-${part}`, words]), 'A stage’s bar divides its time as the Gantt chart does:'),
    h('p', {}, 'Rest on a card for its whole title and the cards tied to it. Pick a station’s head to see it alone, or a card or a stage’s title to open it in the timeline.'),
  );
  const button = h('button', { type: 'button', class: 'graph-key-toggle' }, 'Key');
  const show = (/** @type {boolean} */ open) => {
    key.hidden = !open;
    button.setAttribute('aria-expanded', String(open));
  };
  show(prefs.get('graph-key') === 'open');
  button.addEventListener('click', () => {
    show(Boolean(key.hidden));
    prefs.set('graph-key', key.hidden ? null : 'open');
    onFold();
  });
  return { button, key };
}
