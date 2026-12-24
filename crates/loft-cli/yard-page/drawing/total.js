// The total time of a Yard Log in the sidebar's lists, since its work was started. That of a running
// one grows where it stands: a row drawn again only for the time that passed stays in place, so
// whatever draws the rows takes their times on with `tick`, as the page does between two draws.

import { h } from '../dom.js';
import { ms, span } from '../format.js';

/** When the work of `entry` was started. @param {any} entry */
export function startOf(entry) {
  return ms(entry.assembly?.startedAt ?? entry.openedAt);
}

/**
 * The total time of a Yard Log since it was started: to now while a session of it runs, when it
 * keeps its start so that `tick` takes it on, and else to when its work ended. A running time, and
 * nothing else of the total, is drawn from its start, so that the time that passed is no change of
 * its row.
 * @param {any} entry
 * @param {number} now
 */
export function total(entry, now) {
  const start = startOf(entry);
  const end = entry.running ? now : ms(entry.lastAt);
  if (Number.isNaN(start) || Number.isNaN(end)) return null;
  const time = span(end - start);
  return h('span', { class: 'total', title: 'Total time since it was started' }, entry.running ? h('span', { dataset: { start }, from: start }, time) : time);
}

/**
 * Takes the times of the running Yard Logs in `list` on to `now`, where they stand: each in the
 * text it already is, where it holds one, so that nothing is added to the page, and only where it
 * reads otherwise by now.
 * @param {ParentNode} list
 * @param {number} now
 */
export function tick(list, now) {
  for (const time of list.querySelectorAll('.total > [data-start]')) {
    const passed = span(now - Number(/** @type {HTMLElement} */ (time).dataset.start));
    if (time.textContent === passed) continue;
    if (time.firstChild?.nodeType === 3) time.firstChild.nodeValue = passed;
    else time.textContent = passed;
  }
}
