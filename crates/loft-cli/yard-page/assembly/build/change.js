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
 * What `entry` of the diff says beyond the node's name: the words of a changed node, with what was
 * removed and what was added marked, and those of a new or removed one after its name, in a fold
 * kept at `path`; those of a new decision as they are; or a line of its own, where its pin moved or
 * only its other fields changed.
 * @param {any} entry
 * @param {string | null} path
 */
export function wordsOf(entry, path) {
  if (!entry) return null;
  if (entry.pin) return h('p', { class: 'change-note' }, pinWords(entry.pin));
  const { before, after } = entry.words ?? {};
  const name = entry.name ?? '';
  /** The words that follow the node's name, which its row gives. @param {string | undefined} words */
  const beyond = (words) => (words?.startsWith(name) ? words.slice(name.length).trim() : words);
  /** @param {string} title @param {any} words */
  const fold = (title, words) => kept.details({ path, open: false }, { class: 'fold node-words diff' }, h('summary', {}, title), words);
  if (before !== undefined && after !== undefined) {
    return before === after ? h('p', { class: 'change-note' }, 'Only its other fields changed.') : fold('What changed', diffWords({ before, after }));
  }
  const [added, removed] = [beyond(after), beyond(before)];
  if (added) return READ.has(entry.kind) ? h('div', { class: 'node-text' }, paragraphs(added)) : fold('Description', h('div', { class: 'diff-words' }, paragraphs(added)));
  return removed ? fold('Description', diffWords({ before: removed })) : null;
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
