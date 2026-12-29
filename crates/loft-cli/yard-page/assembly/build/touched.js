// What a spec diff touches of what is approved already: each file that holds no node and that it
// changes or removes; each node it changes, removes, supersedes or retires, under the nodes above it;
// and each Feature it only adds to. A changed node carries no mark, as what changed in it is told
// beneath its name.

import { h } from '../../dom.js';
import { icon } from '../../drawing/icons.js';
import { chip, fileList, slotted } from '../../loft/index.js';
import { changeMark } from './change.js';
import { GROUPS, grouped, upward } from './groups.js';

/** @typedef {import('./groups.js').Node} Node */

/**
 * The list of what the spec diff `diff` touches: its files, then the Features `features` in their
 * order, each with what stands beside its name. `nodes` places each; `name` names a node with its
 * mark, leading to its row of the scope; `detail` gives what changed in its words, and `toggle` the
 * control that opens it.
 * @param {{ files: import('../../loft/index.js').ChangedFile[], blastRadius: { changed: any[], removed: any[], superseded: any[], retired: any[] } }} diff
 * @param {{ node: Node, beside: any }[]} features
 * @param {{ nodes: Map<string, Node>, name: (node: any, mark?: HTMLElement | null) => any, detail: (node: Node) => any, toggle: (node: Node) => any }} context
 */
export function touchedList({ files, blastRadius: radius }, features, { nodes, name, detail, toggle }) {
  /** Each node touched with its mark, and what supersedes it, by its key. @type {Map<string, { node: Node, mark: HTMLElement | null, by?: any }>} */
  const touched = new Map();
  const place = (/** @type {any} */ given, /** @type {string} */ change, /** @type {{ mark?: HTMLElement, by?: any }} */ more = {}) => {
    const node = { ...given, ...nodes.get(given.key), change };
    touched.set(node.key, { node, mark: change === 'changed' ? null : changeMark(node), ...more });
  };
  for (const node of radius.changed) place(node, 'changed');
  for (const node of radius.removed) place(node, 'removed');
  for (const decision of radius.superseded) place({ kind: 'decision', ...decision }, 'changed', { mark: chip('superseded', 'plain'), by: decision.by });
  for (const decision of radius.retired) place({ kind: 'decision', ...decision }, 'changed', { mark: chip('retired', 'plain') });
  // A file it adds was not there to approve.
  const approved = fileList(files.filter(({ change }) => change !== 'added'), changeMark);
  if (!touched.size && !features.length && !approved) return h('p', { class: 'clean' }, 'It changes nothing that is already approved.');

  const around = new Map([...features.map(({ node }) => /** @type {[string, Node]} */ ([node.key, node])), ...nodes, ...[...touched].map(([key, { node }]) => /** @type {[string, Node]} */ ([key, node]))]);
  /** A node by its name: marked where it is touched, and muted where it only holds one that is. @param {Node} node */
  const words = (node) => {
    const held = touched.get(node.key);
    return held ? h('span', { class: 'is-touched' }, name(held.node, held.mark), toggle(held.node)) : h('span', { class: 'is-context' }, slotted(node));
  };
  /** What is said beneath a node's name: what supersedes it, or what changed in its words. @param {Node} node */
  const beneath = (node) => {
    const held = touched.get(node.key);
    if (!held) return null;
    if (held.by) return h('p', { class: 'superseded-by', title: 'Superseded by' }, icon('replaced'), h('span', { class: 'sr-only' }, 'Superseded by '), h('span', {}, name({ kind: 'decision', name: held.by.key, ...held.by })));
    return held.mark?.textContent === 'retired' ? null : detail(held.node);
  };
  const list = (/** @type {Node[]} */ held) => (held.length ? h('ul', { class: 'node-list' }, held.map((node) => h('li', { dataset: { key: node.key } }, words(node), beneath(node)))) : null);
  /** The Product and the Feature Group a Feature lies in. @param {Node} feature */
  const within = (feature) => upward(feature, around).slice(1).reverse().map((each) => each.name).join(' / ');

  const aside = new Map(features.map(({ node, beside }) => [node.key, beside]));
  const first = features.flatMap(({ node }) => around.get(node.key) ?? []);
  const groups = grouped([...new Set([...first, ...[...touched].flatMap(([key]) => around.get(key) ?? [])])], around);
  const sections = [...groups].map(([at, { node: feature, parts, others }]) =>
    h(
      'section',
      { class: 'touched-group' },
      h('h4', {}, feature ? [h('span', {}, touched.has(feature.key) ? words(feature) : name({ ...feature, change: null }), h('span', { class: 'node-path' }, within(feature))), aside.get(feature.key)] : GROUPS[at]),
      feature ? beneath(feature) : null,
      [...parts.values()].map(({ node, criteria }) => h('div', { class: 'touched-part' }, node ? h('div', { class: 'touched-head', dataset: { key: node.key } }, words(node), beneath(node)) : null, list(criteria))),
      list(others),
    ),
  );
  return [approved ? h('section', { class: 'touched-group' }, h('h4', {}, 'Files'), approved) : null, ...sections];
}
