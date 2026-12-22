// The list of the sidebar: the Yard Logs the page server serves, in a fold for each repository,
// folded until the person opens it. Folded or open, the fold's head names the repository, says
// where it lies and counts the Yard Logs with a running session and what waits on the person in
// them. Opened, it lists the repository's Assemblies and its trees' current Yard Logs together, the
// running ones first and the latest started first, each with its station and its total time at its
// right, and a sub-assembly marked as one with a link to its main; the Yard Logs carried from other
// branches lie in a fold of their own (`inherited.js`).

import { h } from '../dom.js';
import { base, ms, span } from '../format.js';
import * as prefs from '../prefs.js';
import { format } from '../route.js';
import { inheritedFold } from '../answers/inherited.js';
import { assembliesOf } from './listing.js';

/**
 * A Yard Log of the list, with the tree it opens in.
 * @typedef {{ tree: string, entry: any }} Listed
 * @typedef {{ tree: string, branch: string } | null} Shown
 */

/** The browser's name for the repositories whose folds are open. */
const OPEN = 'repositories';

/**
 * What draws the fold of each repository's inherited Yard Logs as the list was drawn last, by the
 * repository's path, so that a repository a change left in place opens them as they are now.
 * @type {Map<string, () => HTMLElement | null>}
 */
const carried = new Map();

/**
 * How an Assembly is named: by its label before its name once it has one, else by its name and
 * the short form of its key.
 * @param {{ name: string, short: string, label?: string }} assembly
 */
export function assemblyName(assembly) {
  return assembly.label ? `${assembly.label} ${assembly.name}` : `${assembly.name} ${assembly.short}`;
}

/**
 * A sub-assembly's main as the list names it: by its label before its name once it has one,
 * else by its name, which is the short form of its key where the list holds no main.
 * @param {{ name: string, label?: string }} main
 */
export function mainName(main) {
  return main.label ? `${main.label} ${main.name}` : main.name;
}

/** What paused an Assembly, in words, by the cause of its pause. @type {Record<string, string>} */
export const PAUSED_BY = { person: 'you', interruption: 'an interruption', main: "its main Assembly's return" };

/**
 * The state of an Assembly of the list in words; a paused one says what paused it.
 * @param {{ state: string, pausedBy?: string }} assembly
 */
export function stateWords(assembly) {
  if (assembly.state !== 'paused' || !assembly.pausedBy) return assembly.state;
  return `paused by ${PAUSED_BY[assembly.pausedBy] ?? 'you'}`;
}

/** When the work of `entry` was started. @param {any} entry */
function startOf(entry) {
  return ms(entry.assembly?.startedAt ?? entry.openedAt);
}

/** How many of `entry`'s blocks wait on an answer the page can take. @param {any} entry */
function waitingOf(entry) {
  return entry.inherited ? 0 : entry.assembly?.waiting ?? entry.waiting ?? 0;
}

/**
 * The Yard Logs of `repository`'s list, but the inherited ones: those with a running session first,
 * and the latest started first in each part.
 * @param {any} repository
 * @returns {Listed[]}
 */
function listedIn(repository) {
  const plain = (repository.trees ?? []).flatMap((/** @type {any} */ { tree, logs }) => (logs ?? []).map((/** @type {any} */ entry) => ({ tree, entry })));
  return [...assembliesOf(repository), ...plain].sort(
    (one, other) => Number(Boolean(other.entry.running)) - Number(Boolean(one.entry.running)) || (startOf(other.entry) || 0) - (startOf(one.entry) || 0),
  );
}

/** The repositories of `listing` whose trees hold a Yard Log. @param {any} listing @returns {any[]} */
export function repositoriesOf(listing) {
  return (listing?.repositories ?? []).filter(
    (/** @type {any} */ repository) => repository.inherited || (repository.trees ?? []).some((/** @type {any} */ { logs, assemblies }) => logs?.length || assemblies?.length),
  );
}

/**
 * The total time of a Yard Log since it was started: to now while a session of it runs, when it
 * keeps its start, which `tick` takes it on from and which alone it is drawn from, and else to when
 * its work ended.
 * @param {any} entry
 * @param {number} now
 */
function total(entry, now) {
  const start = startOf(entry);
  const end = entry.running ? now : ms(entry.lastAt);
  if (Number.isNaN(start) || Number.isNaN(end)) return null;
  const running = entry.running ? { dataset: { start }, from: start } : {};
  return h('span', { class: 'total', title: 'Total time since it was started', ...running }, span(end - start));
}

/**
 * Takes the times of the running Yard Logs in `list` on to `now`, in the text each stands in.
 * @param {ParentNode} list
 * @param {number} now
 */
export function tick(list, now) {
  for (const time of list.querySelectorAll('.total[data-start]')) {
    const text = /** @type {ChildNode} */ (time.firstChild);
    const shown = span(now - Number(/** @type {HTMLElement} */ (time).dataset.start));
    if (text.nodeValue !== shown) text.nodeValue = shown;
  }
}

/** A dot that says a session runs. */
function runningDot() {
  return h('span', { class: 'running-dot', role: 'img', 'aria-label': 'Running', title: 'A session of it is running' });
}

/**
 * The mark of a sub-assembly of the list beneath its row: the link to its main, named.
 * @param {{ key: string, name: string, label?: string }} main
 */
function subMark(main) {
  const name = mainName(main);
  return h('a', { class: 'sub-mark', href: format({ assembly: main.key }), title: `Its main Assembly: ${name}` }, 'Sub-assembly of ', h('span', { class: 'sub-main' }, name));
}

/**
 * A Yard Log of the list, at its own address, with `current` marked: its name and where it stands,
 * and at its right its station while it is an Assembly under way, above its total time. One whose
 * branch its tree is not on names that branch, and gives no number of answers, since the page takes
 * none for it there. A sub-assembly is marked as one beneath its row, by a link of its own to its
 * main.
 * @param {Listed} listed
 * @param {Shown} current
 * @param {number} now
 */
function item({ tree, entry }, current, now) {
  const { assembly, branch } = entry;
  const here = current?.tree === tree && current.branch === branch;
  const name = assembly ? assemblyName(assembly) : entry.title || branch;
  const waiting = waitingOf(entry);
  const isUnderWay = assembly && assembly.state !== 'shipped' && assembly.state !== 'dropped';
  const state = assembly ? stateWords(assembly) : entry.running ? 'running' : null;
  const standing = assembly && entry.inherited ? `${state} on ${branch}` : state;
  const marks = [here ? 'is-current' : null, entry.running ? 'is-running' : null, entry.inherited ? 'is-inherited' : null];
  return h(
    'li',
    { class: [assembly ? 'assembly-item' : 'log-item', assembly ? `state--${assembly.state.replaceAll(' ', '-')}` : null, ...marks] },
    h(
      'a',
      {
        href: assembly ? format({ assembly: entry.key }) : format({ tree, branch }),
        'aria-current': here ? 'page' : null,
        title: [...new Set([name, branch, tree])].join('\n'),
      },
      h(
        'span',
        { class: 'item-text' },
        h('span', { class: ['item-name', name === branch ? 'branch' : null] }, entry.running ? runningDot() : null, name),
        standing ? h('span', { class: 'standing' }, standing) : null,
        !assembly && entry.inherited && name !== branch ? h('span', { class: 'branch' }, branch) : null,
        assembly ? null : tags(entry),
      ),
      h(
        'span',
        { class: 'item-side' },
        waiting ? h('span', { class: 'waiting-count', title: `${waiting} wait on you` }, String(waiting)) : null,
        isUnderWay && assembly.stationTitle ? h('span', { class: 'item-station' }, assembly.stationTitle) : null,
        total(entry, now),
      ),
    ),
    assembly?.main ? subMark(assembly.main) : null,
  );
}

/** What sets a plain Yard Log apart: closed, inherited, of a newer format, or not read. @param {any} entry */
function tags(entry) {
  const found = [
    entry.closed ? h('span', { class: 'tag' }, 'closed') : null,
    entry.inherited ? h('span', { class: 'tag' }, 'inherited') : null,
    entry.newer ? h('span', { class: 'tag tag--warning' }, `newer format ${entry.format}`) : null,
    entry.error ? h('span', { class: 'tag tag--danger' }, 'does not read') : null,
  ].filter(Boolean);
  return found.length ? h('span', { class: 'tags' }, found) : null;
}

/**
 * The fold of `repository`, the one at `index`, marked where it holds the Yard Log shown.
 * @param {any} repository
 * @param {number} index
 * @param {Shown} current
 * @param {number} now
 */
function repositoryFold(repository, index, current, now) {
  const path = repository.repository;
  const listed = listedIn(repository);
  const running = listed.filter(({ entry }) => entry.running).length;
  const waiting = listed.reduce((sum, { entry }) => sum + waitingOf(entry), 0);
  const here = (repository.trees ?? []).some((/** @type {any} */ { tree }) => tree === current?.tree);
  const isOpen = prefs.isOpen(OPEN, path);
  // The inherited Yard Logs are fetched each time their fold is drawn, so only where it is in view.
  carried.set(path, () => (repository.inherited ? inheritedFold(repository, index, (entry) => item({ tree: entry.tree, entry }, current, Date.now())) : null));
  return h(
    'details',
    {
      class: ['repository', here ? 'is-current' : null],
      dataset: { key: path },
      open: isOpen,
      parts: true,
      ontoggle: (/** @type {Event} */ event) => {
        const fold = /** @type {HTMLDetailsElement} */ (event.currentTarget);
        prefs.keepOpen(OPEN, path, fold.open);
        if (fold.open && !fold.querySelector('.inherited')) fold.append(carried.get(path)?.() ?? '');
      },
    },
    h(
      'summary',
      { title: path, 'aria-current': here ? 'true' : null },
      h('h2', {}, base(path)),
      h(
        'span',
        { class: 'repository-counts' },
        running ? h('span', { class: 'running-count' }, `${running} running`) : null,
        waiting ? h('span', { class: 'waiting-count', title: `${waiting} wait on you` }, String(waiting)) : null,
      ),
      h('span', { class: 'repository-place' }, path.slice(0, path.lastIndexOf('/')) || '/'),
    ),
    h('ul', { class: 'logs', parts: true }, listed.map((each) => item(each, current, now))),
    isOpen ? carried.get(path)?.() : null,
  );
}

/**
 * The list of Yard Logs, with `current` marked, as it reads at `now`.
 * @param {any} listing
 * @param {Shown} current
 * @param {number} [now]
 */
export function repositoryList(listing, current, now = Date.now()) {
  if (!listing) return h('section', { class: 'trees empty' }, loading());
  const repositories = repositoriesOf(listing);
  if (!repositories.length) {
    return h(
      'section',
      { class: 'trees empty' },
      h('h2', {}, 'No Yard Log yet'),
      h('p', {}, 'A worktree is listed here once an agent in it writes its branch’s Yard Log.'),
    );
  }
  return h(
    'nav',
    { class: 'trees', 'aria-label': 'Yard Logs', parts: true },
    repositories.map((repository, index) => repositoryFold(repository, index, current, now)),
  );
}

/** What the page says until the page server has answered with the list. */
export function loading() {
  return h('p', { class: 'loading' }, 'Loading the Yard Logs…');
}
