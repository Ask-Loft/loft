// The two documents above every station's record, which the rest of the work answers to: the
// Assembly's intent, in the state it has reached, and once the agent has sent it, the spec diff
// that serves the gate spec approved, with its answer to the intent, its impact and its scope, the
// state root and the commit that pin it, and each earlier version with its outcome. Each is a card
// headed by a line of its title, its state, and when and who decided it, the spec diff's also by
// what its flag calls for where its measure flags it. A document waiting on the
// person is shown whole, the bar that approves or rejects it in place at its foot; the page starts
// no work. A decided one shows its opening until the person shows the whole of it by the chevron at
// the end of its header, which the page keeps until the next station picked. A sub-assembly's
// intent and spec diff are what it took from its main, from its start: each reads as accepted in
// the main, with who decided it there and when, beside a link to it.

import { h, html, markdown } from '../dom.js';
import { count, when } from '../format.js';
import * as kept from '../drawing/kept.js';
import { decisionBar } from '../activity/decision-bar.js';
import { flagLine } from './build/measure.js';
import { aims, keepsAndLeaves } from './build/points.js';
import { actor } from '../agents.js';
import { icon } from '../drawing/icons.js';
import { acceptedInMain, gatedBlock, sentOf, specDiffShown, specDiffVersion, standingOf, versionsFor } from './records.js';
import { recordedLine, slotted } from '../loft/index.js';
import { specDrawing } from '../loft/spec-change.js';
import { format } from '../route.js';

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
 *   title: string,
 *   what: string,
 *   standing: string,
 *   state: any[],
 *   decided?: any,
 *   flag?: HTMLElement | null,
 *   words: any[],
 *   whole?: any[],
 *   bar?: HTMLElement | null,
 * }} Card
 */

/**
 * A document as a card: a header line of its title, its state, when and who decided it, and what
 * its flag calls for where it is flagged; its opening, `words`; and the rest of it, `whole`. While
 * it waits it is whole with its bar at its foot; once decided its header ends in the control that
 * shows the whole of it or only its opening.
 * @param {any} log
 * @param {Card} card
 */
function documentCard(log, { name, title, what, standing, state, decided, flag = null, words, whole = [], bar = null }) {
  const head = h(
    'header',
    { class: 'document-head' },
    h('h2', { class: 'document-title' }, title),
    h('span', { class: 'document-state' }, state),
    decided ? actor(decided.act.by) : null,
    flag,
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
 * The state of a sub-assembly's document that its main accepted, and when the person did.
 * @param {{ act: any }} accepted
 */
function acceptedState({ act }) {
  return ['Accepted in the main ', h('time', { datetime: act.at }, when(act.at))];
}

/**
 * The line beside a sub-assembly's document that names its main Assembly, whose link shows the
 * main's `what` at its `station`.
 * @param {{ main: string, name: string }} accepted
 * @param {string} station
 * @param {string} what
 */
function takenFrom({ main, name }, station, what) {
  return h('p', { class: 'document-from' }, 'Taken from the main Assembly ', h('a', { class: 'document-main', href: format({ assembly: main, station }), title: `Show the main's ${what}` }, name), '.');
}

/**
 * Each part of its main's spec diff that the sub-assembly `assembly` held before the one it holds
 * now, the latest first, with when it was accepted and the state root that pinned it.
 * @param {any} assembly
 */
function earlierParts(assembly) {
  const earlier = (assembly.pins ?? []).filter((/** @type {any} */ pin) => pin.view !== assembly.specDiff?.view).reverse();
  if (!earlier.length) return null;
  return kept.details(
    { path: `${assembly.key}/parts/earlier`, open: false },
    { class: 'fold earlier-versions' },
    h('summary', {}, `${count(earlier.length, 'earlier version')} of the specification`),
    h(
      'ol',
      {},
      earlier.map((/** @type {any} */ pin) => h('li', {}, h('span', { class: 'version-head' }, 'Part accepted '), h('time', { datetime: pin.act.at }, when(pin.act.at)), ', pinned at ', h('code', {}, String(pin.stateRoot).slice(0, 10)))),
    ),
  );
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
    `${word} by `,
    actor(decided.act.by),
    ' ',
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
 * The words `rendered` split at the end of their first part, the opening a card shows: what comes
 * up to and with the first part that is not a heading, and the rest, `null` where nothing follows.
 * @param {string | undefined} rendered
 * @param {string} [className] the opening's class beside `prose`
 * @returns {{ opening: HTMLElement, rest: HTMLElement | null }}
 */
function splitAtFirstPart(rendered, className = '') {
  const opening = html(rendered ?? '', ['prose', className].filter(Boolean).join(' '));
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
 * waiting on the person with when it was sent, or agreed with when and who agreed it. A
 * sub-assembly's, which its start copied from its main, reads as accepted in the main, with who
 * agreed the main's intent and when, and a link to it.
 * @param {any} log
 * @param {DocumentContext} context
 */
export function intentPanel(log, context) {
  const block = gatedBlock(log, 'intent-agreed');
  const inMain = acceptedInMain(log, 'intent-agreed');
  const standing = inMain ? 'approved' : standingOf(log, block);
  if (!block || standing === 'drafted') {
    return h(
      'section',
      { class: 'document intent is-unwritten' },
      h('header', { class: 'document-head' }, h('h2', { class: 'document-title' }, 'The intent'), h('span', { class: 'document-state' }, 'Not written yet')),
      h('p', { class: 'document-body' }, 'You and the agent are still discussing it. The agent writes the intent from the discussion and sends it here for your approval.'),
    );
  }
  const decided = inMain ? { verdict: 'approved', act: inMain.act } : standing === 'waiting' ? null : block.outcome;
  const { body } = block.version;
  const { opening, rest } = splitAtFirstPart(body.html);
  return documentCard(log, {
    name: 'intent',
    title: 'The intent',
    what: 'intent',
    standing,
    state: inMain ? acceptedState(inMain) : decided ? decidedState(decided, 'Agreed') : waitingState(log, block),
    decided,
    words: [rejectedFor(decided), h('h3', { class: 'document-name' }, body.title), inMain ? takenFrom(inMain, 'order', 'intent') : null, opening],
    whole: [rest, aims(body), keepsAndLeaves(body), inMain ? null : earlierVersions(log, 'intent-agreed', 'intent')],
    bar: decided ? null : decisionBar(log, block, context),
  });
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
      h('li', {}, `Approved again at ${String(diff.stateRoot).slice(0, 10)}, holding ${count(diff.grew?.length ?? 0, 'node')} the first did not`, diff.grew?.length ? h('ul', { class: 'node-list' }, diff.grew.map((/** @type {any} */ node) => h('li', { dataset: { key: node.key } }, slotted(node)))) : null),
    ),
  );
}

/**
 * What pins an approved spec diff: its state root and the commit of the branch that holds it, or
 * that no commit of the branch holds it yet.
 * @param {any} diff
 */
function pinned(diff) {
  return h('p', { class: 'document-pin' }, 'Pinned at the state root ', h('code', {}, String(diff.stateRoot).slice(0, 12)), heldBy(diff), '.');
}

/**
 * The commit of the branch that holds a pinned spec diff's state root, or that none holds it yet.
 * @param {any} diff
 */
export function heldBy(diff) {
  if (diff.commit) return [', which the commit ', h('code', {}, String(diff.commit).slice(0, 10)), ' holds'];
  return diff.committed === false ? ', which no commit of the branch holds yet' : null;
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

/**
 * What opens the spec diff's card: its title and what it is compared with where `approval` answers
 * the intent; else the words the agent sent it with, whose first part opens the card and whose rest
 * follows once the whole is shown, then what it is compared with and the agent's note on its view.
 * @param {any} approval the approval's body
 * @param {any} view the view's body
 */
function sentWith(approval, view) {
  if (approval.answers) return [h('h3', { class: 'document-name' }, approval.title), compared(view)];
  const sent = approval.html ? splitAtFirstPart(approval.html, 'document-words') : null;
  sent?.rest?.classList.add('document-more');
  return [sent?.opening, sent?.rest, compared(view), view ? markdown(view.noteHtml, view.note, 'document-note') : null];
}

/** The kinds whose changes the diagram shows better than the list: what connects to what. */
const CONNECTED = new Set(['component', 'interface']);

/**
 * The diagram of a spec diff, in a fold, where it adds, changes or removes a Component or an
 * Interface; none where it changes neither, as the list says as much. Choosing a box gives its
 * node's key to `show`.
 * @param {any} graph
 * @param {string} view the key of the view it was recorded in
 * @param {(key: string) => void} show
 */
function connections(graph, view, show) {
  if (!(graph?.nodes ?? []).some((/** @type {any} */ node) => node.change && CONNECTED.has(node.kind))) return null;
  return kept.details({ path: `${view}/connects`, open: false }, { class: 'fold card-panel connects', parts: true }, h('summary', {}, 'How it connects'), specDrawing(graph, { key: view, show }));
}

/**
 * The spec diff of `assembly`, once the agent has sent it for the gate spec approved: opened to its
 * title and what it is compared with; then how it answers the intent, its impact and its scope, which lists every change with the tasks that build it, how it
 * connects, how it grew and its earlier versions.
 * @param {any} log
 * @param {any} assembly
 * @param {DocumentContext & { links: import('./build/criteria.js').Links }} context
 */
export function specDiffPanel(log, assembly, context) {
  const approval = gatedBlock(log, 'spec-approved');
  if (!approval || !specDiffShown(log, assembly)) return null;
  const { links } = context;
  const inMain = acceptedInMain(log, 'spec-approved');
  const standing = standingOf(log, approval);
  const diff = assembly.specDiff;
  const version = specDiffVersion(log, assembly);
  const decided = standing === 'waiting' ? null : approval.outcome;
  const earlier = inMain ? earlierParts(assembly) : earlierVersions(log, 'spec-approved', 'specification');
  earlier?.classList.add('card-panel');
  return documentCard(log, {
    name: 'spec-diff',
    title: 'Specification',
    what: 'specification',
    standing,
    state: inMain ? acceptedState(inMain) : decided ? decidedState(decided, 'Approved') : waitingState(log, approval),
    decided,
    flag: flagLine(diff.flag),
    words: [
      rejectedFor(decided),
      ...sentWith(approval.version.body, version?.body),
      inMain ? takenFrom(inMain, 'specify', 'spec diff') : null,
      standing === 'approved' && diff.pinned ? pinned(diff) : null,
      diff.unchanged ? h('p', { class: 'clean' }, 'It adds, changes and removes nothing.') : null,
    ],
    whole: [
      links.answered(),
      // Once tasks build it, how far they are comes first; before the plan, the change itself.
      links.tasked ? links.list() : null,
      links.impact(diff.blastRadius),
      links.tasked ? null : links.list(),
      version ? connections(version.body.report?.graph, diff.view, links.show) : null,
      growth(assembly),
      earlier,
      version?.body?.recorded ? recordedLine(version.body.recorded) : null,
    ],
    bar: decided ? null : decisionBar(log, approval, context),
  });
}
