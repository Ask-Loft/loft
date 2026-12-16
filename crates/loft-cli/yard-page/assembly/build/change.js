// What the spec diff does to one node, as its row of the list says it: the mark of a node new,
// changed or removed; the words it opens to, where they say more than its name, or gives as they are,
// as a decision does; and for a decision each subject it gained or lost, beside the subject's role.

import { h } from '../../dom.js';
import { icon } from '../../drawing/icons.js';
import * as kept from '../../drawing/kept.js';
import { CHANGE_TONES, chip } from '../../loft/index.js';
import { diffWords, pinWords } from '../../loft/spec-change.js';

/** The word of each change, as the card's counts give it. @type {Record<string, string>} */
const CHANGE_WORDS = { added: 'new', changed: 'changed', removed: 'removed' };

/** A subject's role in a decision, its outcome first: its icon, and its words, gained and lost. @type {Record<string, { icon: import('../../drawing/icons.js').IconName, added: string, removed: string }>} */
const ROLES = {
  outcome: { icon: 'outcome', added: 'Outcome', removed: 'No longer its outcome' },
  affected: { icon: 'affects', added: 'Affects', removed: 'No longer affects' },
};

/**
 * The mark of how the spec diff changes a node; none on one it leaves as it is.
 * @param {{ change?: string | null }} node
 */
export function changeMark({ change }) {
  return change ? chip(CHANGE_WORDS[change], CHANGE_TONES[change]) : null;
}

/** The kinds whose words are read with their name, and not folded away: what was decided, and where another document lies. */
const READ = new Set(['decision', 'document']);

/**
 * Words written as paragraphs, each on as many lines as it needs: a line a file wraps joins the one
 * before it, unless it begins an item or a heading.
 * @param {string} words
 */
function paragraphs(words) {
  return words.split(/\n\s*\n/).map((each) => h('p', {}, each.replace(/\n(?!\s*(?:[-*#|>]|\d+\.))/g, ' ')));
}

/**
 * What opens beneath the name of the node `entry` tells of: what changed in its words, marked as
 * they were and are, or those that follow the name of a new or removed one. None where its words say
 * no more than its name, or are read with it.
 * @param {any} entry
 * @returns {{ title: string, icon: import('../../drawing/icons.js').IconName, words: () => HTMLElement } | null}
 */
function opening(entry) {
  if (!entry || entry.pin) return null;
  const { before, after } = entry.words ?? {};
  if (before !== undefined && after !== undefined) return before === after ? null : { title: 'What changed', icon: 'changes', words: () => diffWords({ before, after }) };
  const [added, removed] = [beyond(entry, after), beyond(entry, before)];
  if (added) return READ.has(entry.kind) ? null : { title: 'Description', icon: 'description', words: () => h('div', { class: 'diff-words' }, paragraphs(added)) };
  return removed ? { title: 'Description', icon: 'description', words: () => diffWords({ before: removed }) } : null;
}

/** What `words` say after the name of `entry`, which its row gives. @param {any} entry @param {string | undefined} words */
function beyond(entry, words) {
  const name = entry.name ?? '';
  return words?.startsWith(name) ? words.slice(name.length).trim() : words;
}

/**
 * Where a node's words are opened: the id of what opens, and where the page keeps that it is open.
 * @typedef {{ id: string, path: string | null }} Place
 */

/** Whether the words at `place` are drawn open. @param {Place} place */
function isOpen({ path }) {
  return path ? kept.opened(path, false) : false;
}

/**
 * The control that opens the words of `entry`, to stand after the node's name: an icon of a change or
 * of a description, with a chevron that turns over once they are open, its title given on hover and
 * to a reader, or shown where `worded`. None where nothing opens.
 * @param {any} entry
 * @param {Place} place
 * @param {boolean} [worded]
 */
export function wordsToggle(entry, place, worded = false) {
  const held = opening(entry);
  if (!held) return null;
  const button = h(
    'button',
    {
      type: 'button',
      class: 'words-toggle',
      title: held.title,
      'aria-expanded': String(isOpen(place)),
      'aria-controls': place.id,
      onclick: () => {
        const open = button.getAttribute('aria-expanded') !== 'true';
        button.setAttribute('aria-expanded', String(open));
        // The words may have been drawn again since, so they are looked up.
        /** @type {ParentNode} */ (/** @type {unknown} */ (button.getRootNode())).querySelector(`[id="${place.id}"]`)?.toggleAttribute('hidden', !open);
        kept.keep(button);
      },
    },
    h('span', { class: worded ? null : 'sr-only' }, held.title),
    icon(held.icon),
    icon('chevron'),
  );
  if (place.path) kept.track(button, { path: place.path, open: false });
  return button;
}

/**
 * What `entry` of the diff says beyond the node's name: the words `wordsToggle` opens; those of a new
 * decision as they are; or a line of its own, where its pin moved or only its other fields changed.
 * @param {any} entry
 * @param {Place} place
 */
export function wordsOf(entry, place) {
  if (!entry) return null;
  if (entry.pin) return h('p', { class: 'change-note' }, pinWords(entry.pin));
  const held = opening(entry);
  if (held) return h('div', { class: 'node-words diff', id: place.id, hidden: !isOpen(place) }, held.words());
  const { before, after } = entry.words ?? {};
  if (before !== undefined && after !== undefined) return h('p', { class: 'change-note' }, 'Only its other fields changed.');
  const added = beyond(entry, after);
  return added ? h('div', { class: 'node-text' }, paragraphs(added)) : null;
}

/**
 * The subjects a decision gained and lost, its outcome first: a row for each, its role as an icon
 * whose words are given on hover and to a reader, then the node, named by `node`, which leads to
 * its row, struck through where the decision lost it. None where `entry` holds none.
 * @param {any} entry
 * @param {(node: any) => any} node
 */
export function subjectsOf(entry, node) {
  if (!entry?.subjects?.length) return null;
  const order = (/** @type {any} */ { role, change }) => Object.keys(ROLES).indexOf(role) + (change === 'removed' ? 2 : 0);
  return h(
    'ul',
    { class: 'node-subjects', 'aria-label': 'Its subjects' },
    [...entry.subjects].sort((a, b) => order(a) - order(b)).map((subject) => {
      const role = ROLES[subject.role] ?? ROLES.affected;
      const words = role[/** @type {'added' | 'removed'} */ (subject.change)];
      const named = node({ ...subject, change: null });
      return h(
        'li',
        {},
        h('span', { class: 'node-role', title: words }, icon(role.icon), h('span', { class: 'sr-only' }, words)),
        h('span', { class: 'node-named' }, subject.change === 'removed' ? h('del', {}, named) : named),
      );
    }),
  );
}
