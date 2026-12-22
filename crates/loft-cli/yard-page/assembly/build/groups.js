// The spec nodes an Assembly names, and where each stands in a list of them: under its Feature and
// its Requirement, or in the group of what lies under no Feature.

import { specDiffVersion } from '../records.js';

/**
 * @typedef {{ key: string, kind?: string, label?: string | null, name?: string, nameHtml?: string,
 *   parent?: string | null, change?: string | null }} Node
 * @typedef {{ node: Node | null, criteria: Node[] }} Part
 * @typedef {{ node: Node | null, parts: Map<string, Part>, others: Node[] }} Group
 */

/** The groups of the nodes that lie under no Feature, with their titles: the first before the Features, the others after them, in their order. @type {Record<string, string>} */
export const GROUPS = { areas: 'Products and Feature Groups', components: 'Components and Interfaces', decisions: 'Decisions', others: 'Other nodes' };

/**
 * The nodes an Assembly names, by their keys: those the page server gives, and those its spec
 * diff holds, its decisions included, with how it changes each.
 * @param {any} log
 * @param {any} assembly
 * @returns {Map<string, Node>}
 */
export function nodesAround(log, assembly) {
  /** @type {Map<string, Node>} */
  const nodes = new Map((assembly.nodes ?? []).map((/** @type {Node} */ node) => [node.key, node]));
  const graph = specDiffVersion(log, assembly)?.body?.report?.graph;
  // What the diagram does not draw, such as an entry of `documents`, the diff alone holds.
  for (const node of [...(graph?.nodes ?? []), ...(graph?.diff ?? [])]) {
    nodes.set(node.key, { ...node, ...nodes.get(node.key), change: node.change });
  }
  return nodes;
}

/**
 * `node` and each node above it.
 * @param {Node} node
 * @param {Map<string, Node>} nodes
 */
export function upward(node, nodes) {
  /** @type {Node[]} */
  const line = [];
  for (let at = /** @type {Node | undefined} */ (node); at && !line.includes(at); at = nodes.get(at.parent ?? '')) line.push(at);
  return line;
}

/**
 * The group that holds a node: its Feature's key, or the group of what lies under none.
 * @param {Node[]} line the node and each node above it
 */
function groupOf(line) {
  const feature = line.find((each) => each.kind === 'feature');
  if (feature) return feature.key;
  if (line[0].kind === 'product' || line[0].kind === 'feature_group') return 'areas';
  if (line.some((each) => each.kind === 'component' || each.kind === 'interface')) return 'components';
  return line[0].kind === 'decision' ? 'decisions' : 'others';
}

/**
 * Each of `wanted` in its place among `nodes`: by its Feature, with the criteria under their
 * Requirements and every other node after them, or in the group of what lies under no Feature.
 * @param {Node[]} wanted
 * @param {Map<string, Node>} nodes
 * @returns {Map<string, Group>}
 */
export function grouped(wanted, nodes) {
  /** @type {Map<string, Group>} */
  const groups = new Map();
  for (const node of wanted) {
    const line = upward(node, nodes);
    const above = (/** @type {string} */ kind) => line.find((each) => each.kind === kind) ?? null;
    const [requirement, feature] = [above('requirement'), above('feature')];
    const at = groupOf(line);
    const group = groups.get(at) ?? { node: feature, parts: new Map(), others: [] };
    groups.set(at, group);
    if (node === feature) continue;
    if (node.kind !== 'criterion' && node !== requirement) {
      // What a Component or an Interface holds follows it, though it did not change itself.
      const owner = at === 'components' ? line.findLast((each) => each.kind === 'component' || each.kind === 'interface') : null;
      for (const each of owner ? [owner, node] : [node]) if (!group.others.includes(each)) group.others.push(each);
      continue;
    }
    const part = group.parts.get(requirement?.key ?? '') ?? { node: requirement, criteria: [] };
    group.parts.set(requirement?.key ?? '', part);
    if (node !== requirement) part.criteria.push(node);
  }
  // A Feature ranks after the areas and before the rest.
  const rank = (/** @type {string} */ at) => (at in GROUPS ? Object.keys(GROUPS).indexOf(at) : 0.5);
  return new Map([...groups].sort(([a], [b]) => rank(a) - rank(b)));
}
