// One bar of segments side by side, each as long as its share of the whole and colored by what it
// stands for, with the same shares in words, so that no color speaks alone.

import { h } from '../../dom.js';

/**
 * @typedef {{ kind: string, amount: number, title?: string }} Segment
 */

/**
 * A bar with a segment for each of `segments` in order, named `label` for a reader; none where
 * they amount to nothing.
 * @param {Segment[]} segments
 * @param {string} label
 */
export function segmentBar(segments, label) {
  const all = segments.reduce((sum, { amount }) => sum + amount, 0);
  if (!all) return null;
  return h(
    'div',
    { class: 'segments', role: 'img', 'aria-label': label },
    segments
      .filter(({ amount }) => amount)
      .map(({ kind, amount, title }) => h('span', { class: ['segment', `segment--${kind}`], style: `flex-grow:${amount}`, title: title ?? null })),
  );
}

/**
 * What each color of a bar stands for, in words.
 * @param {{ kind: string, words: any }[]} items
 */
export function segmentKey(items) {
  return h(
    'ul',
    { class: 'segment-key' },
    items.map(({ kind, words }) => h('li', {}, h('span', { class: ['segment-dot', `segment--${kind}`], 'aria-hidden': 'true' }), words)),
  );
}
