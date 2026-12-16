// The two documents above every station's record, which the rest of the work answers to: the
// Assembly's intent, in the state it has reached, and once the agent has sent it, the spec diff
// that serves the gate spec approved, with its counts in all and by kind, its blast radius apart, the state
// root and the commit that pin it, and each earlier version with its outcome. Each is a card headed
// by a line of its title, its state, and when and who decided it. A document waiting on the person
// is shown whole, the bar that approves or rejects it in place at its foot; the page starts no work.
// A decided one shows its opening until the person shows the whole of it by the chevron at the end
// of its header, which the page keeps until the next station picked.

import { h, html, markdown } from '../dom.js';
import { count, when, who } from '../format.js';
import * as kept from '../drawing/kept.js';
import { decisionBar } from '../activity/decision-bar.js';
import { icon } from '../drawing/icons.js';
import { gatedBlock, sentOf, specDiffShown, specDiffVersion, standingOf, versionsFor } from './records.js';
import { KIND_NAMES, KIND_PLURALS } from '../diagrams/spec-graph.js';
import { loftView, named, slotted, tag } from '../loft/index.js';

/**
 * @typedef {import('../activity/log.js').LogContext & { station?: string }} DocumentContext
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
 * Folds the intent and the spec diff to their openings again, as a station the person picks on the
 * line does: whichever of them the person showed whole since the last pick is forgotten.
 * @param {any} log
 */
export function foldDocuments(log) {
  const path = picksPath(log);
  if (!path) return;
  kept.set(path, kept.get(path, 0) + 1, 0);
  // The pick is the person's own act, so the documents fold although they lie whole on the screen.
  kept.close(...DOCUMENTS.map((name) => documentFold(log, name).path ?? ''));
}

/**
 * Has the next draw show the spec diff whole, as the person who picks a node of it asks.
 * @param {any} log
 */
export function showSpecDiff(log) {
  const { path, open, basis } = documentFold(log, 'spec-diff');
  if (path) kept.set(path, true, open, basis);
}

/**
 * The fold of the document `name`: to its opening until the person shows it whole, which the page
 * keeps until the next station picked.
 * @param {any} log
 * @param {string} name
 * @returns {{ path: string | null, open: boolean, basis?: string }}
 */
function documentFold(log, name) {
  const key = log?.yardLog?.key;
  if (!key) return { path: null, open: false };
  const picks = picksPath(log);
  return { path: `${key}/${name}`, open: false, basis: `pick-${picks ? kept.get(picks, 0) : 0}` };
}

/**
 * @typedef {{
 *   name: string,
 *   what: string,
 *   standing: string,
 *   state: any[],
 *   decided?: any,
 *   words: any[],
 *   whole?: any[],
 *   bar?: HTMLElement | null,
 * }} Card
 */

/**
 * A document as a card: a header line of its title, its state, and when and who decided it; its
 * opening, `words`; and the rest of it, `whole`. While it waits it is whole with its bar at its
 * foot; once decided its header ends in the control that shows the whole of it or only its opening.
 * @param {any} log
 * @param {Card} card
 */
function documentCard(log, { name, what, standing, state, decided, words, whole = [], bar = null }) {
  const head = h(
    'header',
    { class: 'document-head' },
    h('h2', { class: 'document-title' }, `The ${what}`),
    h('span', { class: 'document-state' }, state),
    decided ? h('span', { class: 'document-who' }, icon('person'), who(decided.act.by)) : null,
  );
  const body = h('div', { class: 'document-body', id: `document-${name}`, parts: true }, words, h('div', { class: 'document-whole', parts: true }, whole));
  const section = h('section', { class: ['document', name, `is-${standing}`], id: name, parts: true }, head, body);
  if (standing === 'waiting') {
    showWhole(section, true);
    if (bar) section.append(bar);
    return section;
  }
  const toggle = wholeToggle(documentFold(log, name), what, body.id);
  head.append(toggle);
  showWhole(section, isWhole(toggle));
  return section;
}

/**
 * Shows the whole of the document `card`, or only its opening, the rest then out of reach.
 * @param {HTMLElement} card
 * @param {boolean} shown
 */
function showWhole(card, shown) {
  card.classList.toggle('is-whole', shown);
  for (const part of card.querySelectorAll('.document-whole, .document-more')) part.toggleAttribute('inert', !shown);
}

/** Whether the control `toggle` says its document is shown whole. @param {HTMLElement} toggle */
function isWhole(toggle) {
  return toggle.getAttribute('aria-expanded') === 'true';
}

/**
 * The control that shows the whole of the document it lies in, or only its opening: a chevron that
 * turns over, its words given on hover and to a reader, kept at `fold`. Left in place by a change,
 * it folds the document that holds it then, and is kept where the last draw keeps it.
 * @param {{ path: string | null, open: boolean, basis?: string }} fold
 * @param {string} what
 * @param {string} body the id of what it opens
 */
function wholeToggle({ path, open, basis = '' }, what, body) {
  const wordsFor = (/** @type {boolean} */ shown) => (shown ? 'Show only its opening' : `Show the whole ${what}`);
  const whole = path ? kept.opened(path, open, basis) : open;
  const words = h('span', { class: 'sr-only' }, wordsFor(whole));
  const button = h(
    'button',
    {
      type: 'button',
      class: 'document-toggle',
      title: wordsFor(whole),
      'aria-expanded': String(whole),
      'aria-controls': body,
      onclick: () => {
        const shown = !isWhole(button);
        button.setAttribute('aria-expanded', String(shown));
        button.title = wordsFor(shown);
        words.textContent = button.title;
        const card = /** @type {HTMLElement | null} */ (button.closest('.document'));
        if (card) showWhole(card, shown);
        kept.keep(button);
      },
    },
    icon('chevron'),
    words,
  );
  if (path) kept.track(button, { path, open, basis });
  return button;
}

/**
 * The state a decided document's header names, `agreed` the word for an approval, and when.
 * @param {any} decided
 * @param {string} agreed
 */
function decidedState(decided, agreed) {
  return [decided.verdict === 'approved' ? `${agreed} ` : 'Rejected ', h('time', { datetime: decided.act.at }, when(decided.act.at))];
}

/**
 * The reason of a rejected document, where it has one.
 * @param {any} decided
 */
function rejectedFor(decided) {
  return decided?.verdict === 'rejected' && decided.reason ? h('p', { class: 'document-reason' }, 'Rejected: ', h('q', {}, decided.reason)) : null;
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
 * Each version sent to reach `gate` before the current one, the latest first, with its outcome,
 * whichever block it stood in.
 * @param {any} log
 * @param {string} gate
 * @param {string} what
 */
function earlierVersions(log, gate, what) {
  const earlier = versionsFor(log, gate).slice(1);
  if (!earlier.length) return null;
  return kept.details(
    { path: `${gatedBlock(log, gate)?.key}/earlier`, open: false },
    { class: 'fold earlier-versions' },
    h('summary', {}, `${count(earlier.length, `earlier version`)} of the ${what}`),
    h(
      'ol',
      {},
      earlier.map(({ number, version, decided, withdrawn }) =>
        h('li', {}, h('span', { class: 'version-head' }, `Version ${number}, sent ${when(version.act.at)}: `), withdrawn ? h('span', { class: 'verdict is-none' }, 'withdrawn by the agent') : verdictLine(decided)),
      ),
    ),
  );
}

/**
 * The words of `block` split at the end of their first part, the opening a card shows: what comes
 * up to and with the first part that is not a heading, and the rest, `null` where nothing follows.
 * @param {any} block
 * @param {string} [className] the opening's class beside `prose`
 * @returns {{ opening: HTMLElement, rest: HTMLElement | null }}
 */
function splitAtFirstPart(block, className = '') {
  const opening = html(block.version.body.html ?? '', ['prose', className].filter(Boolean).join(' '));
  const parts = [...opening.children];
  const first = parts.findIndex((part) => !/^H[1-6]$/.test(part.tagName));
  const after = first < 0 ? [] : parts.slice(first + 1);
  if (!after.length) return { opening, rest: null };
  const rest = h('div', { class: 'prose' });
  for (const part of after) rest.append(part);
  return { opening, rest };
}

/**
 * The state of a document that waits on the person, with when it was sent.
 * @param {any} log
 * @param {any} block
 */
function waitingState(log, block) {
  const sent = sentOf(log, block);
  return [h('span', { class: 'is-waiting' }, 'Waits on your approval'), sent ? h('span', { class: 'document-fact' }, 'Sent at ', h('time', { datetime: sent.at }, when(sent.at))) : null];
}

/**
 * The intent of the Assembly whose Yard Log is `log`: not written yet until it is sent, then
 * waiting on the person with when it was sent, or agreed with when and who agreed it.
 * @param {any} log
 * @param {DocumentContext} context
 */
export function intentPanel(log, context) {
  const block = gatedBlock(log, 'intent-agreed');
  const standing = standingOf(log, block);
  if (!block || standing === 'drafted') {
    return h(
      'section',
      { class: 'document intent is-unwritten' },
      h('header', { class: 'document-head' }, h('h2', { class: 'document-title' }, 'The intent'), h('span', { class: 'document-state' }, 'Not written yet')),
      h('p', { class: 'document-body' }, 'You and the agent are still discussing it. The agent writes the intent from the discussion and sends it here for your approval.'),
    );
  }
  const decided = standing === 'waiting' ? null : block.outcome;
  const { opening, rest } = splitAtFirstPart(block);
  return documentCard(log, {
    name: 'intent',
    what: 'intent',
    standing,
    state: decided ? decidedState(decided, 'Agreed') : waitingState(log, block),
    decided,
    words: [rejectedFor(decided), h('h3', { class: 'document-name' }, block.version.body.title), opening],
    whole: [rest, earlierVersions(log, 'intent-agreed', 'intent')],
    bar: decided ? null : decisionBar(log, block, context),
  });
}

/**
 * A node of the specification as a list item: its kind, its label and its name, which `name` draws
 * with the slot for a label it has not got yet.
 * @param {{ key: string, kind?: string, label?: string | null, name?: string }} node
 * @param {typeof slotted} [name]
 */
function nodeItem(node, name = slotted) {
  return h('li', { dataset: { key: node.key } }, node.kind ? h('span', { class: 'kind' }, node.kind) : null, ' ', name(node));
}

/**
 * The blast radius of a spec diff: what of the base revision it changes, removes, supersedes and
 * retires, each apart.
 * @param {{ changed: any[], removed: any[], superseded: any[], retired: any[] }} radius
 */
function blastRadius(radius) {
  const groups = [
    ['Changes', radius.changed.map((node) => nodeItem(node))],
    ['Removes', radius.removed.map((node) => nodeItem(node, named))],
    [
      'Supersedes',
      radius.superseded.map((decision) =>
        h('li', { dataset: { key: decision.key } }, named(decision), ', superseded by ', decision.by.label ? tag(decision.by.label) : h('code', {}, decision.by.key), decision.by.name ? ` ${decision.by.name}` : null),
      ),
    ],
    ['Retires', radius.retired.map((node) => nodeItem(node))],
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
      h('li', {}, `Approved again at ${String(diff.stateRoot).slice(0, 10)}, holding ${count(diff.grew?.length ?? 0, 'node')} the first did not`, diff.grew?.length ? h('ul', {}, diff.grew.map((/** @type {any} */ node) => nodeItem(node))) : null),
    ),
  );
}

/**
 * What pins an approved spec diff: its state root and, where it was committed, its commit.
 * @param {any} diff
 */
function pinned(diff) {
  return h(
    'p',
    { class: 'document-pin' },
    'Pinned at the state root ',
    h('code', {}, String(diff.stateRoot).slice(0, 12)),
    diff.commit ? [' and the commit ', h('code', {}, String(diff.commit).slice(0, 10))] : null,
    '.',
  );
}

/**
 * The base revision and commit the spec diff's view compares with.
 * @param {any} body the view's body
 */
function compared(body) {
  const base = body?.report?.status?.base ?? {};
  const revision = base.revision ?? body?.base;
  if (!revision) return null;
  return h('p', { class: 'document-compared' }, `Compared with ${revision}`, base.commit ? [' at ', h('code', {}, String(base.commit).slice(0, 10))] : null, '.');
}

/** The kinds in the order a count names them, from the widest to a decision. */
const KIND_ORDER = Object.keys(KIND_NAMES);

/**
 * How many nodes the spec diff adds, changes and removes, each a mark of its own: in all, then for
 * each kind. The marks take the colors of the diagram beneath, whose legend they are.
 * @param {any} diff
 */
function tally(diff) {
  if (diff.unchanged) return h('p', { class: 'clean' }, 'It adds, changes and removes nothing.');
  const rows = [...(diff.counts ?? [])].sort((a, b) => KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind));
  const marks = /** @type {const} */ ([
    ['added', 'new'],
    ['changed', 'changed'],
    ['removed', 'removed'],
  ]).flatMap(([change, word]) => {
    const held = rows.filter((row) => row[change]);
    if (!held.length) return [];
    const sum = held.reduce((/** @type {number} */ all, row) => all + row[change], 0);
    const kinds = held.map((row) => count(row[change], kindName(row.kind, KIND_NAMES), kindName(row.kind, KIND_PLURALS))).join(', ');
    return [h('span', { class: ['tally', `tally--${change}`] }, h('strong', {}, `${sum} ${word}`), `: ${kinds}`)];
  });
  return h('p', { class: 'spec-tally' }, marks);
}

/**
 * A kind's name within a sentence, as `names` gives it.
 * @param {string} kind
 * @param {Record<string, string>} names
 */
function kindName(kind, names) {
  return (names[kind] ?? kind).toLowerCase();
}

/**
 * The spec diff of `assembly`, once the agent has sent it for the gate spec approved: opened to the
 * words the agent sent it with, what it is compared with, the agent's note on its view, how many
 * nodes it adds, changes and removes, in all and by kind, and how many criteria are built; then the
 * criteria with the tasks that build them, its blast radius, its view, how it grew and its earlier
 * versions.
 * @param {any} log
 * @param {any} assembly
 * @param {DocumentContext & { links: import('./build/criteria.js').Links }} context
 */
export function specDiffPanel(log, assembly, context) {
  const approval = gatedBlock(log, 'spec-approved');
  if (!approval || !specDiffShown(log, assembly)) return null;
  const { links } = context;
  const standing = standingOf(log, approval);
  const diff = assembly.specDiff;
  const version = specDiffVersion(log, assembly);
  const decided = standing === 'waiting' ? null : approval.outcome;
  // The words the agent sent it with: their first part opens the card, the rest follows them once
  // the whole is shown.
  const sent = approval.version.body.html ? splitAtFirstPart(approval, 'document-words') : null;
  if (sent?.rest) sent.rest.classList.add('document-more');
  return documentCard(log, {
    name: 'spec-diff',
    what: 'spec diff',
    standing,
    state: decided ? decidedState(decided, 'Approved') : waitingState(log, approval),
    decided,
    words: [rejectedFor(decided), sent?.opening, sent?.rest, compared(version?.body), version ? markdown(version.body.noteHtml, version.body.note, 'document-note') : null, standing === 'approved' && diff.pinned ? pinned(diff) : null, tally(diff), links.tally()],
    whole: [
      // Once tasks build it, how far they are comes first; before the plan, the change itself.
      links.tasked ? links.list() : null,
      blastRadius(diff.blastRadius),
      version ? loftView(version.body, { branch: log.yardLog?.branch, key: diff.view, tallied: true, beside: (entry) => links.built(entry.key) }) : null,
      links.tasked ? null : links.list(),
      growth(assembly),
      earlierVersions(log, 'spec-approved', 'spec diff'),
    ],
    bar: decided ? null : decisionBar(log, approval, context),
  });
}
