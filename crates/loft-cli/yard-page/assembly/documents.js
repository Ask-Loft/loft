// The two documents above every station's record, which the rest of the work answers to: the
// Assembly's intent, in the state it has reached, and once the agent has sent it, the spec diff
// that serves the gate spec approved, with its counts by kind, its blast radius apart, the state
// root and the commit that pin it, and each earlier version with its outcome. A document waiting
// on the person offers the control that opens it to approve or reject; the page starts no work.
// Each document is a fold whose summary holds its title and its state: open while no station is
// picked, and folded by each station the person picks, until they open it again.

import { h, html } from '../dom.js';
import { count, when, who } from '../format.js';
import * as kept from '../kept.js';
import { answerable, blocksByKey, decidedVersions } from '../activity/yard-log.js';
import { gatedBlock, sentOf, standingOf } from './records.js';
import { loftView, named, tag } from '../loft/index.js';

/**
 * @typedef {import('../activity/log.js').LogContext & { station?: string, onWaiting?: (block?: string) => void }} DocumentContext
 */

/**
 * Where the page keeps how many stations the person picked on the line of the Assembly whose
 * Yard Log is `log`, or `null` where the Yard Log has no key.
 * @param {any} log
 */
function picksPath(log) {
  const key = log?.yardLog?.key;
  return key ? `${key}/picks` : null;
}

/** The names the documents' folds are kept by. */
const DOCUMENTS = ['intent', 'spec-diff'];

/**
 * Folds the intent and the spec diff again, as a station the person picks on the line does:
 * whatever of them the person opened since the last pick is forgotten.
 * @param {any} log
 */
export function foldDocuments(log) {
  const path = picksPath(log);
  if (!path) return;
  kept.set(path, kept.get(path, 0) + 1, 0);
  // The pick is the person's own act, so the documents fold although they lie open on the screen.
  kept.close(...DOCUMENTS.map((name) => documentFold(log, name, true).path ?? ''));
}

/**
 * The fold of the document `name`: open while no station is picked, else folded until the person
 * opens it, which the page keeps until the next station picked.
 * @param {any} log
 * @param {string} name
 * @param {boolean} picked
 * @returns {{ path: string | null, open: boolean, basis?: string }}
 */
function documentFold(log, name, picked) {
  const key = log?.yardLog?.key;
  if (!key) return { path: null, open: !picked };
  if (!picked) return { path: `${key}/${name}`, open: true };
  const picks = picksPath(log);
  return { path: `${key}/${name}/picked`, open: false, basis: `pick-${picks ? kept.get(picks, 0) : 0}` };
}

/**
 * A document as a fold, its title and its state in the summary and the rest beneath.
 * @param {{ path: string | null, open: boolean, basis?: string }} fold
 * @param {string[]} classes
 * @param {string} title
 * @param {any[]} state
 * @param {...any} rest
 */
function documentPanel(fold, classes, title, state, ...rest) {
  return kept.details(
    fold,
    { class: ['document', ...classes] },
    h('summary', { class: 'document-head' }, h('h2', { class: 'document-title' }, title), h('span', { class: 'document-state' }, state)),
    ...rest,
  );
}

/**
 * A verdict and who gave it, when, with a rejection's reason.
 * @param {any} decided
 */
export function verdictLine(decided) {
  if (!decided) return h('span', { class: 'verdict is-none' }, 'not decided');
  const word = decided.verdict === 'approved' ? 'Approved' : 'Rejected';
  return h(
    'span',
    { class: ['verdict', `verdict--${decided.verdict}`] },
    `${word} by ${who(decided.act.by)}, `,
    h('time', { datetime: decided.act.at }, when(decided.act.at)),
    decided.reason ? [': ', h('q', {}, decided.reason)] : null,
  );
}

/**
 * Each version of `block` before its current one, the latest first, with its outcome.
 * @param {any} block
 * @param {string} what
 */
export function earlierVersions(block, what) {
  const earlier = decidedVersions(block).slice(1);
  if (!earlier.length) return null;
  return kept.details(
    { path: `${block.key}/earlier`, open: false },
    { class: 'fold earlier-versions' },
    h('summary', {}, `${count(earlier.length, `earlier version`)} of the ${what}`),
    h(
      'ol',
      {},
      earlier.map(({ version, decided }) =>
        h('li', {}, h('span', { class: 'version-head' }, `Version ${version.number}, sent ${when(version.act.at)}: `), verdictLine(decided)),
      ),
    ),
  );
}

/**
 * The control that opens a block waiting on the person, to approve or reject it; none where the
 * page takes no answer for `log`, as where its worktree is on another branch.
 * @param {any} log
 * @param {any} block
 * @param {{ onWaiting?: (block?: string) => void }} context
 */
export function decideControl(log, block, context) {
  if (!context.onWaiting || !answerable(log)) return null;
  return h('button', { type: 'button', class: 'primary decide', onclick: () => context.onWaiting?.(block.key) }, 'Approve or reject');
}

/**
 * The words of `block` opened to their first part, the rest folded beneath it.
 * @param {any} block
 */
function firstPartOpen(block) {
  const prose = html(block.version.body.html ?? '', 'prose');
  const parts = [...prose.children];
  if (parts.length < 2) return prose;
  const rest = kept.details({ path: `${block.key}/rest`, open: false }, { class: 'fold document-rest' }, h('summary', {}, 'The rest'));
  for (const part of parts.slice(1)) rest.append(part);
  prose.append(rest);
  return prose;
}

/**
 * The intent of the Assembly whose Yard Log is `log`: not written yet until it is sent, then
 * waiting on the person with when it was sent, or agreed with who agreed it and when.
 * @param {any} log
 * @param {DocumentContext} context
 */
export function intentPanel(log, context) {
  const block = gatedBlock(log, 'intent-agreed');
  const standing = standingOf(log, block);
  const head = h('h2', { class: 'document-title' }, 'Intent');
  if (!block || standing === 'drafted') {
    return h('section', { class: 'document intent is-unwritten' }, head, h('p', { class: 'document-state' }, 'Not written yet.'));
  }
  const body = block.version.body;
  /** @type {any[]} */
  let state;
  if (standing === 'waiting') {
    const sent = sentOf(log, block);
    state = ['Waits on your approval, sent ', h('time', { datetime: sent?.at }, when(sent?.at)), '. ', decideControl(log, block, context)];
  } else if (standing === 'approved') {
    state = [`Agreed by ${who(block.outcome.act.by)}, `, h('time', { datetime: block.outcome.act.at }, when(block.outcome.act.at))];
  } else {
    state = [verdictLine(block.outcome)];
  }
  return documentPanel(
    documentFold(log, 'intent', Boolean(context.station)),
    ['intent', `is-${standing}`],
    'Intent',
    state,
    h('h3', { class: 'document-name' }, body.title),
    standing === 'approved' ? firstPartOpen(block) : html(body.html ?? '', 'prose'),
    earlierVersions(block, 'intent'),
  );
}

/**
 * The counts by kind of a spec diff, as a table of what it adds, changes and removes.
 * @param {{ kind: string, added: number, changed: number, removed: number }[]} counts
 */
function countsTable(counts) {
  if (!counts.length) return null;
  return h(
    'table',
    { class: 'spec-counts' },
    h('thead', {}, h('tr', {}, h('th', { scope: 'col' }, 'Kind'), ['Added', 'Changed', 'Removed'].map((word) => h('th', { scope: 'col', class: 'number' }, word)))),
    h(
      'tbody',
      {},
      counts.map((row) =>
        h('tr', {}, h('th', { scope: 'row' }, row.kind), [row.added, row.changed, row.removed].map((n) => h('td', { class: 'number' }, String(n)))),
      ),
    ),
  );
}

/**
 * A node of the specification as a list item: its kind, its label and its name.
 * @param {{ key: string, kind?: string, label?: string | null, name?: string }} node
 */
function nodeItem(node) {
  return h('li', { dataset: { key: node.key } }, node.kind ? h('span', { class: 'kind' }, node.kind) : null, ' ', named(node));
}

/**
 * The blast radius of a spec diff: what of the base revision it changes, removes, supersedes and
 * retires, each apart.
 * @param {{ changed: any[], removed: any[], superseded: any[], retired: any[] }} radius
 */
function blastRadius(radius) {
  const groups = [
    ['Changes', radius.changed.map(nodeItem)],
    ['Removes', radius.removed.map(nodeItem)],
    [
      'Supersedes',
      radius.superseded.map((decision) =>
        h('li', { dataset: { key: decision.key } }, named(decision), ', superseded by ', decision.by.label ? tag(decision.by.label) : h('code', {}, decision.by.key), decision.by.name ? ` ${decision.by.name}` : null),
      ),
    ],
    ['Retires', radius.retired.map(nodeItem)],
  ].filter(([, items]) => items.length);
  if (!groups.length) return h('p', { class: 'blast-radius is-empty' }, 'It changes nothing the base revision holds.');
  return h(
    'div',
    { class: 'blast-radius' },
    h('h3', {}, 'Blast radius'),
    groups.map(([title, items]) => h('section', { class: 'radius-group' }, h('h4', {}, title), h('ul', {}, items))),
  );
}

/**
 * Each spec diff the person approved after the first, with the nodes it holds that the first did
 * not.
 * @param {any} assembly
 */
function growth(assembly) {
  const approved = assembly.figures?.specDiffs ?? [];
  const later = approved.slice(1);
  if (!later.length) return null;
  return h(
    'ol',
    { class: 'spec-growth', start: '2' },
    later.map((diff) =>
      h('li', {}, `Approved again at ${String(diff.stateRoot).slice(0, 10)}, holding ${count(diff.grew?.length ?? 0, 'node')} the first did not`, diff.grew?.length ? h('ul', {}, diff.grew.map(nodeItem)) : null),
    ),
  );
}

/**
 * What pins an approved spec diff: its state root and, where it was committed, its commit.
 * @param {any} diff
 * @returns {(string | HTMLElement)[]}
 */
function pinned(diff) {
  const root = ['. Pinned at the state root ', h('code', {}, String(diff.stateRoot).slice(0, 12))];
  return diff.commit ? [...root, ' and the commit ', h('code', {}, String(diff.commit).slice(0, 10))] : root;
}

/**
 * The spec diff of `assembly`, once the agent has sent it for the gate spec approved: its view,
 * its counts by kind and its blast radius, what pins an approved one, and its earlier versions.
 * @param {any} log
 * @param {any} assembly
 * @param {DocumentContext} context
 */
export function specDiffPanel(log, assembly, context) {
  const approval = gatedBlock(log, 'spec-approved');
  const standing = standingOf(log, approval);
  const diff = assembly.specDiff;
  if (!approval || !diff || standing === 'drafted') return null;
  const view = blocksByKey(log).get(diff.view);
  const version = (view?.versions ?? []).find((each) => each.key === diff.version) ?? view?.version;
  const pin = standing === 'approved' && diff.pinned ? pinned(diff) : [];
  const state = standing === 'waiting' ? ['Waits on your approval. ', decideControl(log, approval, context)] : [verdictLine(approval.outcome), ...pin];
  return documentPanel(
    documentFold(log, 'spec-diff', Boolean(context.station)),
    ['spec-diff', `is-${standing}`],
    'Spec diff',
    state,
    diff.unchanged ? h('p', { class: 'clean' }, 'It adds, changes and removes nothing.') : countsTable(diff.counts),
    blastRadius(diff.blastRadius),
    version ? loftView(version.body, { branch: log.yardLog?.branch, key: diff.view }) : null,
    growth(assembly),
    earlierVersions(approval, 'spec diff'),
  );
}
