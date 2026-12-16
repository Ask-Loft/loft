// The page's small icons, each a drawing in light strokes beside or in place of words.

import { svg } from '../dom.js';

/**
 * Small icons drawn in light strokes on a square of 16: a check, a person, a pencil, a magnifier,
 * a document, an Assembly as a box on a line, a hollow circle, two bars of a pause, a start in a
 * circle, a ship as a check in a circle, a clock, the hash of the tokens, the arc of a spinner, the
 * arc on its ring of work under way and a cross.
 */
const ICONS = {
  check: ['M3.5 8.5l3 3 6-7'],
  person: ['M8 2.75a2.75 2.75 0 1 0 0 5.5a2.75 2.75 0 1 0 0-5.5z', 'M2.75 13.75c.6-2.5 2.75-3.75 5.25-3.75s4.65 1.25 5.25 3.75'],
  pencil: ['M10.5 2.75l2.75 2.75-7.5 7.5H3v-2.75z', 'M9 4.25l2.75 2.75'],
  search: ['M7 2.75a4.25 4.25 0 1 0 0 8.5a4.25 4.25 0 1 0 0-8.5z', 'M10.25 10.25l3 3'],
  document: ['M4 1.75h5.25L12 4.5v9.75H4z', 'M9.25 1.75V4.5H12', 'M6 8h4M6 10.5h4'],
  assembly: ['M4 3h8v6.5H4z', 'M6.75 3v2.5h2.5V3', 'M1.5 12.25h13', 'M4.5 12.25v1.5M11.5 12.25v1.5'],
  circle: ['M8 4.75a3.25 3.25 0 1 0 0 6.5a3.25 3.25 0 1 0 0-6.5z'],
  pause: ['M6 4.5v7', 'M10 4.5v7'],
  start: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M6.75 5.6v4.8L10.6 8z'],
  shipped: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M5.1 8.2l2.05 2.05l3.75-4.2'],
  clock: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M8 4.5V8l2.5 1.75'],
  tokens: ['M6 2.5l-1.5 11M11.5 2.5l-1.5 11M2.5 6h11M2 10h11'],
  spinner: ['M8 2.75a5.25 5.25 0 1 1-5.25 5.25'],
  working: ['M8 2.25a5.75 5.75 0 1 0 0 11.5a5.75 5.75 0 0 0 0-11.5z', 'M8 2.25a5.75 5.75 0 0 1 5.75 5.75'],
  cross: ['M5 5l6 6', 'M11 5l-6 6'],
};

/** @typedef {keyof typeof ICONS} IconName */

/**
 * A small icon that a reader skips, its words beside it saying what it marks.
 * @param {IconName} name
 */
export function icon(name) {
  return svg('svg', { class: ['icon', `icon--${name}`].join(' '), viewBox: '0 0 16 16', width: 14, height: 14, 'aria-hidden': 'true' }, ICONS[name].map((d) => svg('path', { d })));
}
