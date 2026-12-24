// The page's small icons, each a drawing in light strokes beside or in place of words.

import { h, svg } from '../dom.js';

/**
 * Small icons drawn in light strokes on a square of 16: a check, a person, an agent as the head of a
 * robot, a pencil, a magnifier, a document, an Assembly as a box on a line, a hollow circle, the
 * dashed circle of what no task builds yet, two bars of a pause, a start in a circle, a ship as a
 * check in a circle, a clock, the hash of the tokens, the arc of a spinner, the arc on its ring of
 * work under way, a star of what is new, two arrows of what was replaced, a chevron of what opens
 * beneath it, an arrow that turns back to an earlier station, an arrow on to the next, the diamond
 * of a gate, a commit as a ring on a line, the flag of a decision's outcome, the waves of what it affects, the
 * lines of a description, the plus over a minus of what changed, a cross and the mark of what is
 * held back.
 */
const ICONS = {
  check: ['M3.5 8.5l3 3 6-7'],
  person: ['M8 2.75a2.75 2.75 0 1 0 0 5.5a2.75 2.75 0 1 0 0-5.5z', 'M2.75 13.75c.6-2.5 2.75-3.75 5.25-3.75s4.65 1.25 5.25 3.75'],
  agent: ['M3.5 5.5h9v7.25h-9z', 'M8 5.5V3', 'M6.25 8.25v1.75M9.75 8.25v1.75'],
  pencil: ['M10.5 2.75l2.75 2.75-7.5 7.5H3v-2.75z', 'M9 4.25l2.75 2.75'],
  search: ['M7 2.75a4.25 4.25 0 1 0 0 8.5a4.25 4.25 0 1 0 0-8.5z', 'M10.25 10.25l3 3'],
  document: ['M4 1.75h5.25L12 4.5v9.75H4z', 'M9.25 1.75V4.5H12', 'M6 8h4M6 10.5h4'],
  assembly: ['M4 3h8v6.5H4z', 'M6.75 3v2.5h2.5V3', 'M1.5 12.25h13', 'M4.5 12.25v1.5M11.5 12.25v1.5'],
  circle: ['M8 4.75a3.25 3.25 0 1 0 0 6.5a3.25 3.25 0 1 0 0-6.5z'],
  untasked: ['M8 2.75a5.25 5.25 0 1 0 0 10.5a5.25 5.25 0 1 0 0-10.5z'],
  pause: ['M6 4.5v7', 'M10 4.5v7'],
  start: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M6.75 5.6v4.8L10.6 8z'],
  shipped: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M5.1 8.2l2.05 2.05l3.75-4.2'],
  clock: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M8 4.5V8l2.5 1.75'],
  tokens: ['M6 2.5l-1.5 11M11.5 2.5l-1.5 11M2.5 6h11M2 10h11'],
  spinner: ['M8 2.75a5.25 5.25 0 1 1-5.25 5.25'],
  working: ['M8 2.25a5.75 5.75 0 1 0 0 11.5a5.75 5.75 0 0 0 0-11.5z', 'M8 2.25a5.75 5.75 0 0 1 5.75 5.75'],
  new: ['M8 2l1.65 4.35L14 8l-4.35 1.65L8 14l-1.65-4.35L2 8l4.35-1.65z'],
  replaced: ['M3 5.5h9.5M10 3l2.5 2.5L10 8', 'M13 10.5H3.5M6 8l-2.5 2.5L6 13'],
  chevron: ['M3.5 6l4.5 4.5L12.5 6'],
  returned: ['M6.25 3.5L3 6.75L6.25 10', 'M3 6.75h6.75a3 3 0 0 1 0 6H7.5'],
  next: ['M3 8h10', 'M9.25 4.25L13 8l-3.75 3.75'],
  gate: ['M8 3L13 8L8 13L3 8z'],
  commit: ['M8 5.25a2.75 2.75 0 1 0 0 5.5a2.75 2.75 0 1 0 0-5.5z', 'M1.5 8h3.75M10.75 8h3.75'],
  outcome: ['M4 14V2.75h8.5l-2.25 3.1 2.25 3.1H4'],
  affects: ['M8 7a1 1 0 1 0 0 2a1 1 0 1 0 0-2z', 'M5.2 5.2a4 4 0 0 0 0 5.6M10.8 5.2a4 4 0 0 1 0 5.6', 'M3.1 3.1a6.9 6.9 0 0 0 0 9.8M12.9 3.1a6.9 6.9 0 0 1 0 9.8'],
  description: ['M3 4.5h10', 'M3 8h10', 'M3 11.5h6'],
  changes: ['M8 2.75v6.5', 'M4.75 6h6.5', 'M4.75 12.75h6.5'],
  cross: ['M5 5l6 6', 'M11 5l-6 6'],
  size: ['M1.75 5.25h12.5v5.5H1.75z', 'M4.75 5.25v2.5M8 5.25v3M11.25 5.25v2.5'],
  behind: ['M4.5 2.25v11.5', 'M11.5 3a1.75 1.75 0 1 0 0 3.5a1.75 1.75 0 1 0 0-3.5z', 'M11.5 6.5c0 3.5-3 5-7 5'],
  flagged: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M8 4.75v4', 'M8 11v.25'],
};

/** @typedef {keyof typeof ICONS} IconName */

/**
 * A small icon that a reader skips, its words beside it saying what it marks.
 * @param {IconName} name
 */
export function icon(name) {
  return svg('svg', { class: ['icon', `icon--${name}`].join(' '), viewBox: '0 0 16 16', width: 14, height: 14, 'aria-hidden': 'true' }, ICONS[name].map((d) => svg('path', { d })));
}

/**
 * An icon that gives `words` while the person points at it, and to a reader.
 * @param {IconName} name
 * @param {string} words
 * @param {any} [kind] the classes it takes beside its own
 */
export function marked(name, words, kind) {
  return h('span', { class: ['told-icon', kind].flat(), title: words }, icon(name), h('span', { class: 'sr-only' }, `${words} `));
}
