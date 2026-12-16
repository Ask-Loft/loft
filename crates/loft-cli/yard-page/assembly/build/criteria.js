// What an Assembly works toward, tied to the tasks that build it: the criteria its spec diff adds
// or changes and the spec nodes its tasks serve, each under its Feature and its Requirement, with
// each task that builds it, how far the task is and the commit that completed it. A node a task, a
// decision or the words of the plan name leads to its row of the list, in the spec diff's card; a
// criterion leads back to its task in Build's record. A task that serves a Requirement or a
// Feature builds each criterion under it, and is listed once, at the node it serves.

import { h } from '../../dom.js';
import { count, ms } from '../../format.js';
import * as kept from '../../drawing/kept.js';
import { icon } from '../../drawing/icons.js';
import { slotted } from '../../loft/index.js';
import { specDiffShown, specDiffVersion } from '../records.js';
import { segmentBar, segmentKey } from './bar.js';

/**
 * @typedef {{ key: string, kind?: string, label?: string | null, name?: string, nameHtml?: string,
 *   parent?: string | null, change?: string | null }} Node
 * @typedef {'proven' | 'built' | 'work' | 'planned' | 'none'} Standing
 * @typedef {{ node: Node, tasks: any[], own: any[], closest: any[], standing: Standing }} Criterion
 *   with every task that builds it, those that serve it itself, and those that name it most
 *   closely: its own, else its Requirement's, else its Feature's
 * @typedef {{ node: Node | null, criteria: Criterion[] }} Part
 * @typedef {{ node: Node | null, parts: Map<string, Part>, others: Node[] }} Group
 * @typedef {{ node?: string, onNode?: (key: string) => void, onTask?: (key: string) => void }} Follow
 * @typedef {ReturnType<typeof linksOf>} Links
 */

/** The icon of a task's state. @type {Record<string, 'check' | 'spinner' | 'circle' | 'cross'>} */
export const TASK_ICONS = { done: 'check', active: 'spinner', open: 'circle', dropped: 'cross' };

/** A task's state in words. @type {Record<string, string>} */
const TASK_WORDS = { done: 'Done', active: 'In work', open: 'Planned' };

/** How far a criterion is, in words, the furthest first. @type {[Standing, string][]} */
const STANDINGS = [
  ['proven', 'Proven'],
  ['built', 'Built'],
  ['work', 'In work'],
  ['planned', 'Planned'],
  ['none', 'No task yet'],
];

/** The icon of how far a criterion is, each its own, as it stands without its word. @type {Record<Standing, import('../../drawing/icons.js').IconName>} */
const STANDING_ICONS = { proven: 'shipped', built: 'check', work: 'spinner', planned: 'circle', none: 'untasked' };

/** A label as the words of a plan or a task write it, with the handle of its document where it has one. */
const LABEL = /\b(?:[a-z][\w-]*:)?[A-Z]{1,4}-\d+\b/g;

/** Whether an agent has begun `task`. @param {any} task */
function begun(task) {
  return task.version.body.state !== 'open' || Boolean(task.executions?.length);
}

/** When `task` was done, where it is. @param {any} task */
function doneAt(task) {
  return ms(task.executions?.at(-1)?.ended ?? task.version.act?.at);
}

/**
 * The task a criterion leads to of `tasks`, those that name it most closely, so that a task that
 * builds it comes before one that reviews its whole Feature: the last of them done, else the one
 * active, else the first planned.
 * @param {any[]} tasks
 */
function leading(tasks) {
  const of = (/** @type {string} */ state) => tasks.filter((task) => task.version.body.state === state);
  return of('done').sort((a, b) => doneAt(b) - doneAt(a))[0] ?? of('active')[0] ?? tasks[0];
}

/**
 * How far the criterion that `tasks` build is, `passing` where QA's proof shows it with a passing
 * test.
 * @param {any[]} tasks
 * @param {boolean} passing
 * @returns {Standing}
 */
function standingOf(tasks, passing) {
  if (passing) return 'proven';
  if (!tasks.length) return 'none';
  if (tasks.every((task) => task.version.body.state === 'done')) return 'built';
  return tasks.some(begun) ? 'work' : 'planned';
}

/**
 * The nodes an Assembly names, by their keys: those the page server gives, and those its spec
 * diff draws and does not remove, with how it changes each.
 * @param {any} log
 * @param {any} assembly
 * @returns {Map<string, Node>}
 */
function nodesAround(log, assembly) {
  /** @type {Map<string, Node>} */
  const nodes = new Map((assembly.nodes ?? []).map((/** @type {Node} */ node) => [node.key, node]));
  const graph = specDiffVersion(log, assembly)?.body?.report?.graph;
  for (const node of graph?.nodes ?? []) {
    if (node.change !== 'removed') nodes.set(node.key, { ...node, ...nodes.get(node.key), change: node.change });
  }
  return nodes;
}

/**
 * `node` and each node above it.
 * @param {Node} node
 * @param {Map<string, Node>} nodes
 */
function upward(node, nodes) {
  /** @type {Node[]} */
  const line = [];
  for (let at = /** @type {Node | undefined} */ (node); at && !line.includes(at); at = nodes.get(at.parent ?? '')) line.push(at);
  return line;
}

/**
 * What the list holds, worked out once for a draw.
 * @param {any} log
 * @param {any} assembly
 */
function gather(log, assembly) {
  const nodes = nodesAround(log, assembly);
  const tasks = (log.stages ?? []).flatMap((/** @type {any} */ stage) => (stage.blocks ?? []).filter((/** @type {any} */ block) => block.kind === 'task'));
  /** The tasks that serve each node, a dropped one among none of them. @type {Map<string, any[]>} */
  const serving = new Map();
  for (const task of tasks) {
    for (const key of task.version.body.serves ?? []) {
      const held = serving.get(key) ?? [];
      serving.set(key, held);
      if (task.version.body.state !== 'dropped') held.push(task);
    }
  }
  const passing = new Set((assembly.qa?.proof?.criteria ?? []).filter((/** @type {any} */ each) => each.passes).map((/** @type {any} */ each) => each.key));
  /** @type {Map<string, Group>} */
  const groups = new Map();
  /** @type {Map<string, Criterion>} */
  const criteria = new Map();
  /** The nodes the list shows, with the group each lies in. @type {Map<string, string>} */
  const shown = new Map();
  for (const node of nodes.values()) {
    const line = upward(node, nodes);
    const above = (/** @type {string} */ kind) => line.find((each) => each.kind === kind) ?? null;
    const [requirement, feature] = [above('requirement'), above('feature')];
    const changed = node.kind === 'criterion' && (node.change === 'added' || node.change === 'changed');
    if (!changed && !serving.has(node.key) && !(node.kind === 'criterion' && requirement && serving.has(requirement.key))) continue;
    const at = feature?.key ?? '';
    const group = groups.get(at) ?? { node: feature, parts: new Map(), others: [] };
    groups.set(at, group);
    for (const each of [node, requirement, feature]) if (each) shown.set(each.key, at);
    if (node === feature) continue;
    if (node.kind !== 'criterion' && node !== requirement) {
      group.others.push(node);
      continue;
    }
    const part = group.parts.get(requirement?.key ?? '') ?? { node: requirement, criteria: [] };
    group.parts.set(requirement?.key ?? '', part);
    if (node === requirement) continue;
    // Its own tasks, and those of the Requirement and the Feature above it, the closest first.
    const levels = [node, requirement, feature].map((each) => (each && serving.get(each.key)) || []);
    const builders = [...new Set(levels.flat())];
    const closest = levels.find((level) => level.length) ?? [];
    const criterion = { node, tasks: builders, own: levels[0], closest, standing: standingOf(builders, passing.has(node.key)) };
    part.criteria.push(criterion);
    criteria.set(node.key, criterion);
  }
  return { groups, criteria, serving, shown };
}

/**
 * How many of `criteria` stand at each standing, the furthest first, with how many are built.
 * @param {Criterion[]} criteria
 */
function progress(criteria) {
  const counts = STANDINGS.map(([kind, word]) => ({ kind, word, amount: criteria.filter((each) => each.standing === kind).length })).filter(({ amount }) => amount);
  const built = counts.filter(({ kind }) => kind === 'proven' || kind === 'built').reduce((sum, { amount }) => sum + amount, 0);
  return { counts, built, words: `${built} of ${count(criteria.length, 'criterion', 'criteria')} built` };
}

/**
 * The ties between an Assembly's spec nodes and its tasks, for one draw of its view: the list of
 * its criteria, and the links its records draw a node or a task with.
 * @param {any} log
 * @param {any} assembly
 * @param {Follow} follow
 */
export function linksOf(log, assembly, { node: picked, onNode, onTask }) {
  const { groups, criteria, serving, shown } = gather(log, assembly);
  const held = [...criteria.values()];
  // The rows lie in the spec diff's card, so before it is shown a node leads nowhere.
  const rows = specDiffShown(log, assembly) && onNode ? onNode : null;
  const labels = new Map([...nodesAround(log, assembly).values()].filter((node) => node.label && shown.has(node.key)).map((node) => [node.label, node]));
  const changed = held.filter(({ node }) => node.change === 'added' || node.change === 'changed');

  /** Where the fold of the group `at` is kept. @param {string} at */
  const foldOf = (at) => (log.yardLog?.key ? `${log.yardLog.key}/criteria/${at || 'others'}` : null);

  /**
   * A spec node by its label, or the slot for one, and its name, leading to its row where the list
   * holds it.
   * @param {Node} node
   */
  const node = (node) => {
    const words = slotted(node);
    return rows && shown.has(node.key)
      ? h('button', { type: 'button', class: 'node-link', dataset: { node: node.key }, title: 'Show it in the spec diff', onclick: () => rows(node.key) }, words)
      : words;
  };

  /** A task by its title, its state and the commit that completed it. @param {any} task */
  const taskLink = (task) => {
    const { title, state, commit } = task.version.body;
    const words = [icon(TASK_ICONS[state] ?? 'circle'), h('span', { class: 'task-link-title' }, title), h('span', { class: 'task-link-state' }, TASK_WORDS[state] ?? state), commit ? h('code', { title: commit }, String(commit).slice(0, 10)) : null];
    const attributes = { class: ['task-link', `state--${state}`], dataset: { task: task.key }, title };
    return onTask ? h('button', { type: 'button', ...attributes, onclick: () => onTask(task.key) }, words) : h('span', attributes, words);
  };

  /** @param {any[]} tasks */
  const taskLinks = (tasks) => (tasks.length ? h('ul', { class: 'built-by', 'aria-label': 'Built by' }, tasks.map((task) => h('li', {}, taskLink(task)))) : null);

  /**
   * A criterion by its label and its name, leading to its task where one builds it.
   * @param {Node} node
   */
  const criterion = (node) => {
    const tasks = criteria.get(node.key)?.closest ?? [];
    if (!tasks.length || !onTask) return slotted(node);
    const task = leading(tasks);
    return h('button', { type: 'button', class: 'criterion-link', dataset: { task: task.key }, title: `Show the task that builds it: ${task.version.body.title}`, onclick: () => onTask(task.key) }, slotted(node));
  };

  /** Marks the row of `key` where it is the one picked. @param {string} key */
  const marked = (key) => (key === picked ? 'is-marked' : null);

  /**
   * A criterion with the tasks that serve it itself; those that serve its Requirement or its
   * Feature stand once, at that node's head.
   * @param {Criterion} each
   */
  const criterionRow = ({ node, own, standing }) => {
    const word = STANDINGS.find(([kind]) => kind === standing)?.[1];
    return h(
      'li',
      { class: ['criterion', `is-${standing}`, marked(node.key)], id: `node-${node.key}`, dataset: { key: node.key } },
      h('span', { class: 'criterion-state', title: word }, icon(STANDING_ICONS[standing]), h('span', { class: 'sr-only' }, word)),
      h('div', { class: 'criterion-words' }, h('span', {}, criterion(node)), taskLinks(own)),
    );
  };

  /** @param {Part} part */
  const partRow = ({ node, criteria }) => {
    const rows = criteria.length ? h('ul', { class: 'criteria', parts: true }, criteria.map(criterionRow)) : null;
    if (!node) return rows;
    return h('section', { class: ['criteria-part', marked(node.key)], id: `node-${node.key}`, dataset: { key: node.key }, parts: true }, h('h4', {}, slotted(node)), taskLinks(serving.get(node.key) ?? []), rows);
  };

  /** @param {[string, Group]} group */
  const groupFold = ([at, { node, parts, others }]) => {
    const its = [...parts.values()].flatMap((part) => part.criteria);
    const { counts, words } = progress(its);
    return kept.details(
      { path: foldOf(at), open: groups.size === 1 },
      { class: ['fold', 'criteria-group', node ? marked(node.key) : null], id: node ? `node-${node.key}` : null, parts: true },
      h('summary', {}, h('span', { class: 'criteria-group-name' }, node ? slotted(node) : 'Other nodes'), its.length ? h('span', { class: 'criteria-count' }, words) : null, segmentBar(counts, words)),
      h(
        'div',
        { class: 'criteria-group-body', parts: true },
        node ? taskLinks(serving.get(node.key) ?? []) : null,
        [...parts.values()].map(partRow),
        others.length
          ? h('ul', { class: 'criteria', parts: true }, others.map((each) => h('li', { class: ['criterion', 'is-other', marked(each.key)], id: `node-${each.key}`, dataset: { key: each.key } }, h('span', { class: 'criterion-state' }, each.kind ?? ''), h('div', { class: 'criterion-words' }, h('span', {}, slotted(each)), taskLinks(serving.get(each.key) ?? [])))))
          : null,
      ),
    );
  };

  return {
    node,
    criterion,
    /**
     * The tasks that name the criterion `key` most closely of those that build it, each leading to
     * its row.
     * @param {string | undefined} key
     */
    built: (key) => taskLinks(criteria.get(key ?? '')?.closest ?? []),
    /**
     * The criteria the list holds under the Requirement or the Feature `key`, each leading to its
     * row, in a fold kept at `path`; none where it holds none.
     * @param {string} key
     * @param {string} path
     */
    under: (key, path) => {
      const group = groups.get(shown.get(key) ?? '');
      const parts = group?.node?.key === key ? [...group.parts.values()] : [group?.parts.get(key)];
      const its = parts.flatMap((part) => part?.criteria ?? []);
      if (!its.length) return null;
      return kept.details({ path, open: false }, { class: 'fold served-criteria' }, h('summary', {}, count(its.length, 'criterion', 'criteria')), h('ul', {}, its.map((each) => h('li', {}, node(each.node)))));
    },
    /** Whether a task of the Assembly serves a node. */
    tasked: serving.size > 0,
    /** How many of the criteria the list holds are built, in words; none where it holds none. */
    tally: () => (held.length ? h('p', { class: 'criteria-tally' }, progress(held).words) : null),
    /** How many of the criteria the spec diff adds or changes a task builds, in words; none where it changes none. */
    covered: () => {
      if (!changed.length) return null;
      const covered = changed.filter(({ tasks }) => tasks.length).length;
      return `Its tasks build ${covered} of the ${count(changed.length, 'criterion', 'criteria')} the spec diff adds or changes`;
    },
    /** The list: each criterion and each node served, with its tasks. */
    list: () => {
      if (!groups.size) return null;
      const { counts, words } = progress(held);
      return h(
        'section',
        { class: 'criteria-list', parts: true },
        h('header', {}, h('h3', {}, 'Criteria and the tasks that build them'), held.length ? h('span', { class: 'criteria-count' }, words) : null),
        segmentBar(counts, words),
        counts.length ? segmentKey(counts.map(({ kind, word, amount }) => ({ kind, words: `${amount} ${word.toLowerCase()}` }))) : null,
        [...groups].map(groupFold),
      );
    },
    /** Has the group that holds the node `key` drawn open, as the person who picked the node asks. @param {string} key */
    open: (key) => {
      const path = shown.has(key) ? foldOf(shown.get(key) ?? '') : null;
      if (path) kept.set(path, true, groups.size === 1);
    },
    /**
     * Gives each label written in `element` that the list holds the way to its row.
     * @template {HTMLElement | null} E
     * @param {E} element
     * @returns {E}
     */
    words: (element) => {
      if (element && rows) linkLabels(element, labels, rows);
      return element;
    },
  };
}

/**
 * Gives each label of `labels` written within `element` the way to its node's row, leaving what is
 * a link or a block of code as it is.
 * @param {Element} element
 * @param {Map<string | null | undefined, Node>} labels
 * @param {(key: string) => void} onNode
 */
function linkLabels(element, labels, onNode) {
  for (const child of [...element.childNodes]) {
    if (child.nodeType === 1) {
      const tag = /** @type {Element} */ (child).tagName;
      if (tag !== 'A' && tag !== 'PRE' && tag !== 'BUTTON') linkLabels(/** @type {Element} */ (child), labels, onNode);
      continue;
    }
    const text = child.nodeType === 3 ? child.textContent ?? '' : '';
    /** @type {(string | HTMLElement)[]} */
    const parts = [];
    let from = 0;
    for (const { 0: label, index } of text.matchAll(LABEL)) {
      const node = labels.get(label);
      if (!node) continue;
      parts.push(text.slice(from, index), h('button', { type: 'button', class: 'node-link node-link--label', dataset: { node: node.key }, title: node.name ?? '', onclick: () => onNode(node.key) }, label));
      from = index + label.length;
    }
    if (parts.length) /** @type {ChildNode} */ (child).replaceWith(...parts, text.slice(from));
  }
}
