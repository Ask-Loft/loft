// A `loft` block's view, drawn from the report `loft` recorded in it, with where and when it
// was recorded.

import { h, inline } from '../dom.js';
import { KIND_NAMES, KIND_PREFIXES } from '../diagrams/spec-graph.js';
import { when } from '../format.js';
import { decisionView } from './decision.js';
import { findingsView } from './findings.js';
import { publishView } from './publish.js';
import { specChangeView } from './spec-change.js';
import { traceView } from './trace.js';

const VIEWS = {
  'spec-change': specChangeView,
  findings: findingsView,
  trace: traceView,
  decision: decisionView,
  publish: publishView,
};

/**
 * @param {any} body the `loft` block's body
 * @param {{ branch?: string, key?: string }} [context]
 */
export function loftView(body, context = {}) {
  const draw = VIEWS[body.view];
  return h(
    'div',
    { class: ['loft-view', `loft-view--${body.view}`], parts: true },
    draw ? draw(body.report ?? {}, body, context) : h('p', {}, `A ${body.view} view, which this page does not draw.`),
    recordedLine(body.recorded ?? {}),
  );
}

/**
 * Where and when `loft` recorded a report.
 * @param {any} recorded
 */
export function recordedLine(recorded) {
  return h(
    'p',
    { class: 'recorded' },
    'Recorded ',
    recorded.commit ? h('code', {}, String(recorded.commit).slice(0, 10)) : 'before the first commit',
    recorded.branch ? ` on ${recorded.branch}` : null,
    recorded.dirty ? ', with changes not committed,' : null,
    ` by loft ${recorded.loft ?? ''}, `,
    h('time', { datetime: recorded.at }, when(recorded.at)),
  );
}

/**
 * A word with a color, never a color alone.
 * @param {string} word
 * @param {string} tone
 */
export function chip(word, tone) {
  return h('span', { class: ['chip', `chip--${tone}`] }, word);
}

/**
 * A label in monospace, apart from the name beside it, after a square in the color of its node's
 * kind, which its prefix names, as Loft Web marks a node. A node of another document's Interface
 * is labeled after the handle of its copy, `shelves:IF-1`, whose prefix follows the colon.
 * @param {string} label
 */
export function tag(label) {
  const prefix = label.slice(label.indexOf(':') + 1).split('-')[0];
  return h('span', { class: ['label', `label--${prefix.toLowerCase()}`] }, label);
}

/**
 * A node's name: as the HTML `loft` rendered from its Markdown, where it gave one, or else as
 * its text.
 * @param {{ name?: string, nameHtml?: string }} node
 */
export function nameOf(node) {
  return node.nameHtml ? inline(node.nameHtml) : node.name ?? '';
}

/**
 * A node by its label, where it has one, and its name, with `mark` between them where one is given.
 * @param {{ label?: string | null, name?: string, nameHtml?: string }} node
 * @param {HTMLElement | null} [mark]
 */
export function named(node, mark = null) {
  return [node.label ? tag(node.label) : null, ' ', ...(mark ? [mark, ' '] : []), nameOf(node)];
}

/**
 * What stands for the label of a node that has none yet, as Loft Web draws it: the square of its
 * kind, then its kind's prefix in a dashed slot, which a publish fills. A kind that has no labels,
 * as a Section has none, gets its square alone.
 * @param {string} kind
 */
function slot(kind) {
  const name = KIND_NAMES[/** @type {keyof typeof KIND_NAMES} */ (kind)];
  const prefix = KIND_PREFIXES[/** @type {keyof typeof KIND_PREFIXES} */ (kind)];
  if (!prefix) return h('span', { class: 'label' }, h('span', { class: 'sr-only' }, name));
  return h('span', { class: ['label', `label--${prefix.toLowerCase()}`] }, h('span', { class: 'label-slot', 'aria-hidden': 'true' }, prefix), h('span', { class: 'sr-only' }, `${name}, no label yet`));
}

/**
 * A node by its label, or the slot for one, and its name, with `mark` between them where one is
 * given.
 * @param {{ kind?: string, label?: string | null, name?: string, nameHtml?: string }} node
 * @param {HTMLElement | null} [mark]
 */
export function slotted(node, mark = null) {
  return node.label || !node.kind || !(node.kind in KIND_NAMES) ? named(node, mark) : [slot(node.kind), named(node, mark)];
}

/** The color of each change a node can have gone through, as Loft Web draws them. @type {Record<string, string>} */
const CHANGE_TONES = { added: 'new', changed: 'changed', removed: 'removed' };

/**
 * A change as a report records it, in a chip of its color, by the word `words` gives for it or else
 * by its own. One this page does not know, as a later `loft` may record, keeps its own word and has
 * no color.
 * @param {string} change
 * @param {Record<string, string>} [words]
 */
export function changeChip(change, words = {}) {
  return chip(Object.hasOwn(words, change) ? words[change] : change, Object.hasOwn(CHANGE_TONES, change) ? CHANGE_TONES[change] : 'plain');
}

/**
 * A node in a list of changes: how it changed, its kind, its label or the slot for one, and its
 * name. A removed node gets no label any more, so it has no slot.
 * @param {{ change: string, kind: string, label?: string | null, name?: string }} node
 */
export function changeItem(node) {
  const kind = node.kind === 'document' ? 'other document' : node.kind;
  return h('li', {}, changeChip(node.change), ' ', h('span', { class: 'kind' }, kind), ' ', node.change === 'removed' ? named(node) : slotted(node));
}

/** @typedef {{ path: string, change: string }} ChangedFile */

/**
 * The files that hold no node, the lint configuration and the monitoring declaration, where a change
 * adds, changes or removes them: each by its path, after its change as `mark` draws it. None where
 * neither changed, or where the report was recorded before it listed them.
 * @param {ChangedFile[]} [files]
 * @param {(file: ChangedFile) => HTMLElement | null} [mark]
 */
export function fileList(files = [], mark = ({ change }) => changeChip(change)) {
  return files.length ? h('ul', { class: 'changed-files' }, files.map((file) => h('li', {}, mark(file), ' ', h('code', {}, file.path)))) : null;
}


