// The intent, answered: each point of the intent the spec diff was sent for beside the spec nodes
// that meet it, as the agent names them; what the change holds beyond the intent, beside the
// decision behind it, as `loft` finds it; and what the change leaves open.

import { h, html } from '../../dom.js';
import { count, who } from '../../format.js';
import { blocksByKey } from '../../activity/yard-log.js';
import { icon } from '../../drawing/icons.js';
import { CHANGE_TONES, chip } from '../../loft/index.js';
import { gatedBlock } from '../records.js';
import { upward } from './groups.js';
import { opened, opener } from './opening.js';
import { reason, reasoned } from './points.js';

/**
 * @typedef {import('./groups.js').Node} Node
 * @typedef {import('./points.js').Point} Point
 * @typedef {{ to: number, metBy: string[], because?: string, becauseHtml?: string }} Met
 * @typedef {{ nodes: Map<string, Node>, name: (node: Node, mark?: HTMLElement | null) => any }} Drawing
 */

/**
 * The intent that the spec diff of `assembly` answers, as it was agreed when the spec diff was
 * sent.
 * @param {any} log
 * @param {any} assembly
 */
function intentOf(log, assembly) {
  const { block, version } = assembly.specDiff?.answered?.intent ?? {};
  const held = blocksByKey(log).get(block);
  return ((held?.versions ?? []).find((/** @type {any} */ each) => each.key === version) ?? held?.version)?.body ?? {};
}

/**
 * The panel of the answer the spec diff of `assembly` gives; none where it holds no answer.
 * @param {any} log
 * @param {any} assembly
 * @param {Drawing} drawing
 */
export function answeredPanel(log, assembly, drawing) {
  const answer = gatedBlock(log, 'spec-approved')?.version?.body;
  const { beyond = [] } = assembly.specDiff?.answered ?? {};
  if (!answer?.answers) return null;
  const { aims = [], keeps = [] } = intentOf(log, assembly);
  const met = new Map(answer.answers.map((/** @type {Met} */ each) => [each.to, each]));
  const row = (/** @type {Point} */ point) =>
    h('li', { class: 'answer-row' }, h('div', { class: 'answer-point' }, h('span', { class: 'answer-number' }, String(point.number)), reasoned(point)), metBy(log, met.get(point.number), drawing));
  const counts = [
    aims.length ? count(aims.length, 'aim') : null,
    keeps.length ? `${keeps.length} to keep` : null,
    beyond.length ? `${beyond.length} beyond the intent` : null,
    answer.open?.length ? `${answer.open.length} left open` : null,
  ];
  return h(
    'section',
    { class: 'card-panel answered', parts: true },
    h('header', {}, h('h3', {}, 'The intent, answered'), h('span', { class: 'criteria-count' }, counts.filter(Boolean).join(', '))),
    aims.length ? h('ol', { class: 'answers' }, aims.map(row)) : null,
    part('What stays', 'ol', keeps.map(row)),
    part('Beyond the intent', 'ul', beyond.map((/** @type {any} */ each) => beyondRow(log, each, drawing))),
    part('Left open', 'ul', (answer.open ?? []).map((/** @type {import('./points.js').Thing} */ each) => h('li', { class: 'answer-row' }, reasoned({ ...each, because: undefined, becauseHtml: undefined }), reason(each)))),
  );
}

/**
 * A part of the panel after the aims; none where it holds no row.
 * @param {string} title
 * @param {'ol' | 'ul'} tag
 * @param {HTMLElement[]} rows
 */
function part(title, tag, rows) {
  return rows.length ? h('section', { class: 'answer-part' }, h('h4', {}, title), h(tag, { class: 'answers' }, rows)) : null;
}

/**
 * The nodes that meet a point: those the change touches, themselves or beneath them, then how they
 * meet it, then the number of those it leaves as they are, which opens to them.
 * @param {any} log
 * @param {Met | undefined} met
 * @param {Drawing} drawing
 */
function metBy(log, met, drawing) {
  if (!met) return h('div', { class: 'answer-met' });
  const { nodes } = drawing;
  const named = met.metBy.map((key) => nodes.get(key) ?? { key, name: key });
  const touched = named.filter((node) => node.change || changedBeneath(node, nodes).length);
  const still = named.filter((node) => !touched.includes(node));
  const key = log.yardLog?.key;
  const place = { id: `still-${met.to}`, path: key ? `${key}/still/${met.to}` : null };
  const rows = (/** @type {Node[]} */ held) => h('ul', { class: 'node-list' }, held.map((node) => h('li', {}, nodeWords(node, drawing))));
  return h(
    'div',
    { class: 'answer-met' },
    touched.length ? rows(touched) : null,
    reason(met),
    still.length
      ? h('div', { class: 'answer-still' }, opener(place, { title: `${still.length} already in the specification`, worded: true }), opened(place, 'answer-opened', rows(still)))
      : null,
  );
}

/** Each node the change adds, changes or removes beneath `node`. @param {Node} node @param {Map<string, Node>} nodes */
function changedBeneath(node, nodes) {
  return [...nodes.values()].filter((each) => each.change && each.key !== node.key && upward(each, nodes).includes(node));
}

/**
 * A node by its label and name, marked where the change changes or removes it, and a Requirement
 * with how many criteria it holds and how the change alters them.
 * @param {Node} node
 * @param {Drawing} drawing
 */
function nodeWords(node, { nodes, name }) {
  const { change } = node;
  const mark = change === 'changed' || change === 'removed' ? chip(change, CHANGE_TONES[change]) : null;
  return [name(node, mark), node.kind === 'requirement' ? criteriaWords(node, nodes) : null];
}

/**
 * How many criteria the Requirement `node` holds and, where it is not new, how many of them the
 * change adds and changes and how many it removes.
 * @param {Node} node
 * @param {Map<string, Node>} nodes
 */
function criteriaWords(node, nodes) {
  const its = [...nodes.values()].filter((each) => each.kind === 'criterion' && each.parent === node.key);
  const of = (/** @type {string} */ change) => its.filter((each) => each.change === change).length;
  const held = its.length - (node.change === 'removed' ? 0 : of('removed'));
  const altered = node.change === 'added' || node.change === 'removed' ? [] : [[of('added'), 'new'], [of('changed'), 'changed'], [of('removed'), 'removed']];
  const words = [count(held, 'criterion', 'criteria'), ...altered.filter(([amount]) => amount).map(([amount, word]) => `${amount} ${word}`)];
  return [' ', h('span', { class: 'node-path' }, words.join(', '))];
}

/**
 * A node beyond the intent beside each decision that bears on it.
 * @param {any} log
 * @param {{ node: Node, decisions: string[] }} beyond
 * @param {Drawing} drawing
 */
function beyondRow(log, { node, decisions }, drawing) {
  const blocks = blocksByKey(log);
  return h(
    'li',
    { class: 'answer-row' },
    h('div', { class: 'answer-node' }, nodeWords(drawing.nodes.get(node.key) ?? node, drawing)),
    h('div', { class: 'answer-why' }, decisions.map((key) => decisionWords(blocks.get(key)))),
  );
}

/**
 * The first sentence of a decision's consequence, then its number after the icon of who took it,
 * which says who did and what it decided on hover and to a reader.
 * @param {any} block
 */
function decisionWords(block) {
  if (!block) return null;
  const { title, consequence, consequenceHtml, takenBy } = block.version.body;
  const isPerson = Boolean(takenBy?.name ?? takenBy?.email);
  const said = `Decided by ${takenBy ? who(takenBy) : 'the agent'}: ${title}`;
  return h(
    'p',
    {},
    consequenceHtml ? firstSentence(html(consequenceHtml)) : consequence,
    ' ',
    h('span', { class: 'answer-taken', title: said }, icon(isPerson ? 'person' : 'agent'), h('span', { 'aria-hidden': 'true' }, `D${block.number ?? ''}`), h('span', { class: 'sr-only' }, `D${block.number ?? ''}. ${said}`)),
  );
}

/**
 * What the first paragraph of `rendered` holds up to the end of its first sentence.
 * @param {HTMLElement} rendered
 */
function firstSentence(rendered) {
  /** @type {(ChildNode | string)[]} */
  const held = [];
  for (const child of [...(rendered.querySelector('p') ?? rendered).childNodes]) {
    const end = child.nodeType === 3 ? (child.textContent ?? '').search(/[.!?](?=\s)/) : -1;
    if (end >= 0) return [...held, (child.textContent ?? '').slice(0, end + 1)];
    held.push(child);
  }
  return held;
}
