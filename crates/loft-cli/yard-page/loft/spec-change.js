// A `spec-change` view: a diagram of the changed Products, Feature Groups, Features,
// Requirements, criteria, Components, Interfaces, Constraints, Quality Attributes, Sections and
// decisions, drawn by the page as nested panels and cards (`diagrams/spec-diagram.js`), each saying how
// it changed, with what holds each for context and the `realizes`, `provides`, `requires` and
// subject edges between them,
// under a legend that counts the changes; beneath it, a folded diff of the words of every changed
// node and the subjects each decision gained and lost, which choosing a card unfolds at its
// entry. A diagram of more than 30 boxes draws each Feature Group as one box that counts its
// changed nodes, and opens one Feature Group at a time.
// A report recorded before the words were kept has no diff: its Features count their
// Requirements and criteria, and a folded tree lists its changed nodes.

import { draw } from '../diagrams/diagrams.js';
import { h } from '../dom.js';
import * as kept from '../drawing/kept.js';
import { digest, drawSpecChange } from '../diagrams/spec-diagram.js';
import { CHANGE_WORDS, KIND_PREFIXES, boxes, isFolded, labelOf } from '../diagrams/spec-graph.js';
import { compareWords } from './words.js';
import { changeItem, named, slotted, tag } from './index.js';

/**
 * The legend above the diagram: each change the diagram holds, keyed by its bar, with how many
 * nodes and decisions went through it, those within a folded Feature Group included.
 * @param {any[]} nodes
 */
function legend(nodes) {
  const counts = ['added', 'changed', 'removed'].map((change) => [change, nodes.filter((node) => node.change === change).length]);
  const held = counts.filter(([, n]) => n);
  if (!held.length) return null;
  return h(
    'p',
    { class: 'spec-legend' },
    held.map(([change, n]) =>
      h('span', { class: 'spec-legend-item' }, h('span', { class: `spec-key spec-key--${change}`, 'aria-hidden': 'true' }), `${n} ${CHANGE_WORDS[/** @type {keyof typeof CHANGE_WORDS} */ (change)].toLowerCase()}`),
    ),
  );
}

/**
 * What `beside` gives of an entry of the diff, such as the tasks that build it, is drawn after it.
 * `tallied` says that what the view lies in gives its base and its counts, so the view gives neither.
 * @param {any} report
 * @param {any} body
 * @param {{ key?: string, tallied?: boolean, beside?: (entry: any) => HTMLElement | null }} [context]
 */
export function specChangeView(report, body, context = {}) {
  const status = report.status ?? {};
  const base = status.base ?? {};
  const graph = report.graph ?? { nodes: [], decisions: [], edges: [] };
  const changes = ['added', 'changed', 'removed'].flatMap((change) =>
    (base[change] ?? []).map((node) => ({ ...node, change })),
  );
  const decisions = graph.decisions ?? [];
  const compared = h(
    'p',
    { class: 'base' },
    `Compared with ${base.revision ?? body.base ?? 'the base branch'}`,
    base.commit ? [' at ', h('code', {}, String(base.commit).slice(0, 10))] : null,
    '.',
  );
  const unchanged = graph.diff ? !graph.diff.length : !changes.length && !decisions.length;
  if (unchanged) {
    return [h('p', { class: 'clean' }, `The specification has not changed since ${base.revision ?? 'the base revision'}.`), context.tallied ? null : compared];
  }
  // The Feature Group the person opened, kept by the block, or by this drawing without one.
  const place = context.key ? `${context.key}/group` : null;
  /** @type {string | null} */
  let chosen = null;
  const opened = () => (place ? kept.get(place, null) : chosen);
  /** @param {string | null} key */
  const choose = (key) => (place ? kept.set(place, key, null) : (chosen = key));
  const target = h('div', { class: 'diagram spec-diagram' });
  const key = digest(JSON.stringify([graph.nodes, graph.decisions, graph.edges]));
  /** Brings the diff's entry of the node `chosen` into view, unfolding the diff, and marks it. @param {string} chosen */
  const show = (chosen) => {
    // The diff beneath the diagram may have been drawn again since.
    const fold = /** @type {HTMLDetailsElement | null} */ (drawing.parentElement?.querySelector(':scope > details.change-tree') ?? null);
    if (!fold) return;
    fold.open = true;
    for (const each of fold.querySelectorAll('li.is-marked')) each.classList.remove('is-marked');
    const entry = /** @type {HTMLElement[]} */ ([...fold.querySelectorAll('li[data-key]')]).find((each) => each.dataset.key === chosen);
    entry?.classList.add('is-marked');
    entry?.scrollIntoView?.({ block: 'nearest', behavior: 'smooth' });
  };
  const picker = h('div', { class: 'group-picker' });
  const drawing = h('div', { class: 'spec-drawing' }, context.tallied ? null : [compared, legend([...(graph.nodes ?? []), ...decisions])], target, picker);
  const redraw = () => {
    const open = opened();
    const { shown, groups, folded } = boxes(graph, open);
    void draw(target, {
      key: `spec\n${key}\n${open ?? ''}`,
      draw: (id, expanded) => drawSpecChange(graph, open, id, expanded),
      choose: (chosen) => {
        const group = shown.find((node) => node.key === chosen && isFolded(node));
        if (group) {
          choose(group.key);
          redraw();
        } else show(chosen);
      },
    });
    picker.replaceChildren(
      ...(folded
        ? [
            h('span', { class: 'picker-words' }, 'Open a Feature Group: '),
            ...groups.map((group) =>
              h(
                'button',
                {
                  type: 'button',
                  class: ['group-button', group.key === open ? 'is-open' : null],
                  'aria-pressed': group.key === open ? 'true' : 'false',
                  onclick: () => {
                    choose(group.key === open ? null : group.key);
                    redraw();
                  },
                },
                `${group.label ?? ''} ${group.name} (${group.count})`.trim(),
              ),
            ),
          ]
        : []),
    );
  };
  redraw();
  const fold = { path: context.key ? `${context.key}/changes` : null, open: false };
  const diff = graph.diff;
  const heading = (/** @type {number} */ n) => (context.tallied ? 'Every change, node by node' : `${n} nodes and decisions changed`);
  // The diff is a part of its own: what lies beside its entries changes while the diagram stays.
  const tree = diff
    ? kept.details(
        fold,
        { class: 'fold change-tree diff', parts: true },
        h('summary', {}, heading(diff.length)),
        h('ul', { parts: true }, diff.map((/** @type {any} */ entry) => diffItem(entry, context.beside?.(entry)))),
      )
    : kept.details(
        fold,
        { class: 'fold change-tree' },
        h('summary', {}, heading(changes.length + decisions.length)),
        h('ul', {}, [...changes, ...decisions].map(changeItem)),
      );
  return h('div', { class: 'spec-change', parts: true }, drawing, tree);
}

/**
 * A node of the diff: how it changed, its kind, its label and its name, then its words: a changed
 * node's once, with the words removed and the words added marked in place; an added node's as
 * they are, the word beside them saying they were added; a removed node's struck through. A
 * decision's lists beneath them each subject it gained or lost, marked added or removed, with its
 * role. What lies `beside` it comes last.
 * @param {{ key?: string, change: string, kind: string, label?: string | null, name?: string,
 *   words?: { before?: string, after?: string }, subjects?: Subject[],
 *   pin?: { before: number | null, after: number | null } }} entry
 * @param {HTMLElement | null} [beside]
 */
export function diffItem(entry, beside) {
  const { before, after } = entry.words ?? {};
  /** @type {import('./words.js').Run[]} */
  const runs =
    before === undefined
      ? [{ text: after ?? '', mark: 'same' }]
      : compareWords(before, after ?? '');
  const item = changeItem(entry);
  if (entry.key) item.dataset.key = entry.key;
  item.append(
    h(
      'div',
      { class: 'diff-words' },
      runs.map(({ text, mark }) => (mark === 'added' ? h('ins', {}, text) : mark === 'removed' ? h('del', {}, text) : text)),
    ),
  );
  if (entry.pin) item.append(h('p', { class: 'diff-pin' }, pinned(entry.pin)));
  else if (before !== undefined && before === after) item.append(h('p', { class: 'diff-same' }, 'Only its other fields changed.'));
  item.append(...(entry.subjects ?? []).map(subjectLine));
  if (beside) item.append(beside);
  return item;
}

/**
 * @typedef {{ key?: string, kind?: string, label?: string | null, name?: string, role: string,
 *   change: 'added' | 'removed' }} Subject
 */

/**
 * A subject a decision gained or lost: its change, its label, or the slot for one, and its
 * name, as every node is named on the page, marked as added or removed, and its role.
 * @param {Subject} subject
 */
function subjectLine(subject) {
  const label = labelOf(subject);
  const slotless = subject.label || !(/** @type {string} */ (subject.kind) in KIND_PREFIXES);
  const shown = !subject.name ? tag(label) : slotless ? named({ ...subject, label }) : slotted(subject);
  return h('p', { class: 'diff-subject' }, `Subject ${subject.change}: `, h(subject.change === 'added' ? 'ins' : 'del', {}, shown), ` as ${subject.role}`);
}

/**
 * The publish sequence of a copy's pin before and after, in words.
 * @param {{ before: number | null, after: number | null }} pin
 */
function pinned({ before, after }) {
  if (before !== null && after !== null) return `Pinned at publish sequence ${before} → ${after}`;
  if (after !== null) return `Pinned at publish sequence ${after}`;
  return `Was pinned at publish sequence ${before}`;
}
