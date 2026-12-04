// Ship's record: the ship request, what approving it does and, while it waits on the person, the
// control that opens it to approve or reject; once approved, the shipping: the commit pushed, the
// pull request's address, number and state, the merge with its commit and how Yard Client learned
// of it, and the publish with the labels it gave, the Assembly's own among them. A dropped
// Assembly's record says whether its pull request was closed.

import { h } from '../dom.js';
import { when } from '../format.js';
import { gatedBlock, standingOf } from './records.js';
import { tag } from '../loft/index.js';
import { verdictLine } from './documents.js';

/**
 * The ship request and what approving it does.
 * @param {any} log
 * @param {{ onWaiting?: (block?: string) => void }} context
 */
function request(log, context) {
  const block = gatedBlock(log, 'ship-approved');
  if (!block || standingOf(log, block) === 'drafted') return h('p', { class: 'empty' }, 'No ship request is sent yet.');
  const base = log.yardLog?.base ?? 'the base branch';
  const waiting = standingOf(log, block) === 'waiting';
  return h(
    'section',
    { class: 'ship-request' },
    h('h3', {}, 'Ship request: ', block.version.body.title),
    h('p', { class: 'ship-does' }, `Approving it lets the agent push the branch and open a pull request into ${base}, with the commits it holds. Yard Client pushes and merges nothing.`),
    waiting
      ? h('p', {}, 'Waits on your approval. ', context.onWaiting ? h('button', { type: 'button', class: 'primary decide', onclick: () => context.onWaiting?.(block.key) }, 'Approve or reject') : null)
      : h('p', {}, verdictLine(block.outcome)),
  );
}

/**
 * The pull request's last record: its address, number and state, and the commit pushed.
 * @param {any} pull
 */
function pullLine(pull) {
  return h(
    'p',
    { class: 'pull' },
    'Pull request ',
    h('a', { href: pull.url, target: '_blank', rel: 'noopener' }, `#${pull.number}`),
    ` ${pull.state}`,
    pull.commit ? [', the commit pushed ', h('code', {}, String(pull.commit).slice(0, 10))] : null,
    ', recorded ',
    h('time', { datetime: pull.act.at }, when(pull.act.at)),
    '.',
  );
}

/**
 * The merge, with its commit and how Yard Client learned of it.
 * @param {any} assembly
 */
function mergeLine(assembly) {
  const merged = assembly.merged;
  if (merged) {
    const at = merged.mergedAt ?? merged.act.at;
    return h('p', { class: 'merge' }, 'Merged as ', h('code', {}, String(merged.commit).slice(0, 10)), ', ', h('time', { datetime: at }, when(at)), '; the agent learned of it from the forge.');
  }
  if (assembly.state === 'shipped') return h('p', { class: 'merge' }, 'Merged: the base branch holds its Yard Log.');
  return h('p', { class: 'merge is-none' }, 'Not merged yet.');
}

/**
 * The publish, with the labels it gave, the Assembly's own among them.
 * @param {any} assembly
 */
function publishLine(assembly) {
  if (!assembly.label) return h('p', { class: 'publish is-none' }, assembly.published ? 'Published; no label is given yet.' : 'Not published yet.');
  const nodes = assembly.labeledNodes ?? [];
  return h(
    'section',
    { class: 'publish' },
    h('p', {}, 'Published, labeled ', tag(assembly.label), `, binding ${nodes.length} ${nodes.length === 1 ? 'node' : 'nodes'} of its spec diff.`),
    nodes.length
      ? h('ul', { class: 'labeled-nodes' }, nodes.map((/** @type {any} */ node) => h('li', {}, node.label ? tag(node.label) : 'no label', ' ', h('code', {}, node.node))))
      : null,
  );
}

/**
 * Ship's record.
 * @param {any} log
 * @param {any} assembly
 * @param {{ onWaiting?: (block?: string) => void }} context
 */
export function shipRecord(log, assembly, context) {
  const pull = (assembly.pulls ?? []).at(-1);
  const dropped = assembly.dropped;
  return h(
    'section',
    { class: 'station-part ship-record' },
    request(log, context),
    dropped
      ? h('p', { class: 'dropped-pull' }, !pull ? 'Dropped with no pull request.' : dropped.pullClosed ? 'Dropped, and its pull request was closed.' : 'Dropped, and its pull request is still open.')
      : h('section', { class: 'shipping' }, h('h3', {}, 'Shipping'), pull ? pullLine(pull) : h('p', { class: 'empty' }, 'No pull request is recorded yet.'), mergeLine(assembly), publishLine(assembly)),
  );
}
