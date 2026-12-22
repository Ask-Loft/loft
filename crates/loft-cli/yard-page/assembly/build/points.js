// The points of an Assembly's intent, by their numbers: its aims, each with its reason, and then
// what the work keeps as it is; and after them what it leaves out. The intent's card lists them,
// and the spec diff's card sets each beside the nodes that meet it.

import { h, markdown } from '../../dom.js';

/**
 * @typedef {{ number: number, aim?: string, aimHtml?: string, what?: string, whatHtml?: string,
 *   because?: string, becauseHtml?: string }} Point
 * @typedef {{ what: string, whatHtml?: string, because?: string, becauseHtml?: string }} Thing
 */

/**
 * What a point or a thing left out or open says, with its reason beneath it.
 * @param {Point | Thing} each
 */
export function reasoned(each) {
  const { aim, aimHtml } = /** @type {Point} */ (each);
  return h('div', { class: 'point-words' }, markdown(aimHtml ?? each.whatHtml, aim ?? each.what, 'point-said'), reason(each));
}

/** The reason of `each`, where it gives one. @param {{ because?: string, becauseHtml?: string }} each */
export function reason({ because, becauseHtml }) {
  return markdown(becauseHtml, because, 'point-reason');
}

/**
 * The list of `held` under `title`, numbered as the intent numbers them; none where it holds none.
 * @param {string} title
 * @param {(Point | Thing)[] | undefined} held
 */
function list(title, held) {
  if (!held?.length) return null;
  const first = /** @type {Point} */ (held[0]).number;
  const rows = held.map((each) => h('li', {}, reasoned(each)));
  return h('section', { class: 'intent-points' }, h('h4', {}, title), first ? h('ol', { start: String(first) }, rows) : h('ul', {}, rows));
}

/** The aims of the intent `body`. @param {any} body */
export function aims(body) {
  return list('What it takes', body.aims);
}

/** What the intent `body` keeps as it is and what it leaves out. @param {any} body */
export function keepsAndLeaves(body) {
  return [list('What stays', body.keeps), list('Left out', body.leavesOut)];
}
