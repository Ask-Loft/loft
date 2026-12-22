// What opens beneath the name it is told of, by a small control that stands after that name and
// turns its chevron over once it is open. The page keeps what the person opened.

import { h } from '../../dom.js';
import { icon } from '../../drawing/icons.js';
import * as kept from '../../drawing/kept.js';

/**
 * Where something opens: the id of what opens, and where the page keeps that it is open.
 * @typedef {{ id: string, path: string | null }} Place
 */

/** Whether what opens at `place` is drawn open. @param {Place} place */
function isOpen({ path }) {
  return path ? kept.opened(path, false) : false;
}

/**
 * The control that opens what lies at `place`: `title`, shown where `worded` and else given on hover
 * and to a reader beside the icon `mark`, then the chevron.
 * @param {Place} place
 * @param {{ title: string, worded?: boolean, mark?: import('../../drawing/icons.js').IconName }} what
 */
export function opener(place, { title, worded = false, mark }) {
  const button = h(
    'button',
    {
      type: 'button',
      class: ['opener', worded ? 'is-worded' : null],
      title: worded ? null : title,
      'aria-expanded': String(isOpen(place)),
      'aria-controls': place.id,
      onclick: () => {
        const open = button.getAttribute('aria-expanded') !== 'true';
        button.setAttribute('aria-expanded', String(open));
        // What opens may have been drawn again since, so it is looked up.
        /** @type {ParentNode} */ (/** @type {unknown} */ (button.getRootNode())).querySelector(`[id="${place.id}"]`)?.toggleAttribute('hidden', !open);
        kept.keep(button);
      },
    },
    h('span', { class: worded ? null : 'sr-only' }, title),
    mark ? icon(mark) : null,
    icon('chevron'),
  );
  if (place.path) kept.track(button, { path: place.path, open: false });
  return button;
}

/** What opens at `place`, hidden until it is opened. @param {Place} place @param {string} className @param {...any} children */
export function opened(place, className, ...children) {
  return h('div', { class: className, id: place.id, hidden: !isOpen(place) }, ...children);
}
