// The head of a list of an Assembly's record, as of its tasks, its checks and what a task serves.

import { h } from '../dom.js';

/**
 * The head of a list: its name in small capitals and its count.
 * @param {string} label
 * @param {string} counted
 */
export function stripHead(label, counted) {
  return h('p', { class: 'strip-head' }, h('span', { class: 'strip-label' }, label), counted ? h('span', { class: 'strip-count' }, counted) : null);
}
