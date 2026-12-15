// The Yard page: the list of Yard Logs the page server serves and, at its own address, one
// branch's Yard Log or one Assembly, kept up with every change through the page server's stream.

import * as api from './answers/api.js';
import { h, replace } from './dom.js';
import { drawAll } from './diagrams/diagrams.js';
import { latest } from './shell/latest.js';
import * as prefs from './prefs.js';
import { format, parse } from './route.js';
import { held as sideHeld, edge as sideEdge } from './shell/side-width.js';
import { assemblyOf } from './assembly/assembly.js';
import { servesOtherFiles, wantedBy } from './shell/change.js';
import { listedAssembly } from './shell/listing.js';
import { foldDocuments } from './assembly/documents.js';
import { assemblyHead } from './assembly/head.js';
import { assemblyView, placeOfBlock } from './assembly/record.js';
import { blocksByKey } from './activity/yard-log.js';
import { settle } from './activity/gantt.js';
import { failedLog, logHead, logView } from './activity/log.js';
import { tick } from './shell/repositories.js';
import { sidebar, title, welcome } from './shell/trees.js';
import { openWaiting, waitingModal } from './activity/waiting.js';

const state = {
  /** @type {any} */ listing: null,
  /** @type {any} */ log: null,
  /** @type {number} */ logStatus: 0,
  /** What the page server said of itself as this page first connected. @type {import('./shell/change.js').Hello | null} */
  hello: null,
  /** The revision each Yard Log was at when this visit began, by its key. @type {Map<string, number | null>} */
  visits: new Map(),
  notice: '',
};

/** How often the times of the running Yard Logs grow, in milliseconds. */
const TICK = 10_000;

/** The revision of the last visit to a Yard Log, as this visit began; recorded once. */
function lastVisit(log) {
  const key = log?.yardLog?.key;
  if (!key) return null;
  const visits = prefs.getJson('visits', {});
  if (!state.visits.has(key)) state.visits.set(key, typeof visits[key] === 'number' ? visits[key] : null);
  if (visits[key] !== log.revision) prefs.setJson('visits', { ...visits, [key]: log.revision });
  return state.visits.get(key) ?? null;
}

// Loads overlap, as a change and a new address each begin one: only the latest read of each is
// applied, so a Yard Log read for an address the page has left never shows under the new one.
const readListing = latest();
const readLog = latest();

/**
 * Loads what `wanted` names, the listing or the Yard Log shown, and draws the page again: on a
 * change only where either changed, and always when the page is opened or its address changes.
 * @param {{ listing: boolean, log: boolean }} wanted
 * @param {boolean} [always]
 */
async function load(wanted = { listing: true, log: true }, always = true) {
  const route = parse(location.hash);
  // An Assembly's address leads through the list to the tree and the branch that hold it, so the
  // list is read first where the list the page holds does not lead there, and not again below.
  let listed = false;
  if (route?.assembly && !logOf(route)) {
    const listing = await readListing(api.trees());
    // A later load read the list meanwhile, and goes on from it to the Yard Log it leads to.
    if (!listing) return;
    state.listing = listing.body;
    listed = true;
  }
  const shown = logOf(route);
  const [listing, log] = await Promise.all([
    wanted.listing && !listed ? readListing(api.trees()) : Promise.resolve(null),
    // What a change wants is told before the list leads to the Yard Log, so the Yard Log the list
    // was read to find is read whatever the change wanted.
    wanted.log || listed ? readLog(shown ? api.log(shown.tree, shown.branch) : Promise.resolve({ status: 0, body: null })) : Promise.resolve(null),
  ]);
  const before = JSON.stringify([state.listing, state.log, state.logStatus]);
  if (listing) state.listing = listing.body;
  if (log) {
    state.log = log.body ?? null;
    state.logStatus = log.status ?? 0;
  }
  if (always || JSON.stringify([state.listing, state.log, state.logStatus]) !== before) render();
}

let pending = null;
/** @type {{ listing: boolean, log: boolean }} */
let wanting = { listing: false, log: false };
/**
 * Loads again soon, once, however many changes arrive together: what each of them asks for.
 * @param {import('./shell/change.js').Change} [change]
 */
function refresh(change = { all: true }) {
  const wanted = wantedBy(change, logOf(parse(location.hash)));
  wanting = { listing: wanting.listing || wanted.listing, log: wanting.log || wanted.log };
  if (pending || !(wanting.listing || wanting.log)) return;
  pending = setTimeout(() => {
    pending = null;
    const loading = wanting;
    wanting = { listing: false, log: false };
    void load(loading, false);
  }, 120);
}

/** @param {string} text */
function notify(text) {
  state.notice = text;
  const region = document.getElementById('notice');
  if (region) region.textContent = text;
}

/** What the sidebar was last drawn from: the listing, the Yard Log chosen, the view shown and the sidebar's fold. */
let drawnSide = '';

function render() {
  const route = parse(location.hash);
  document.title = title(state.listing, route && state.logStatus === 200 ? state.log : null);
  const focused = /** @type {HTMLInputElement | null} */ (document.activeElement);
  const focus = focused?.id ? { id: focused.id, start: focused.selectionStart, end: focused.selectionEnd } : null;
  const main = document.getElementById('log');
  const side = document.getElementById('side-content');
  const head = document.getElementById('head');
  if (!main || !side || !head) return;
  // The sidebar is drawn again only when what it shows changed, not at each change of the Yard Log.
  const chosen = logOf(route);
  const drawn = JSON.stringify([state.listing, chosen, prefs.folded()]);
  if (drawn !== drawnSide) {
    drawnSide = drawn;
    replace(
      side,
      sidebar(state.listing, chosen, prefs.folded(), {
        onToggle: (folded) => {
          prefs.set('list', folded ? 'folded' : 'open');
          render();
        },
      }),
    );
  }
  document.body.classList.toggle('is-folded', prefs.folded());
  if (!route) {
    replace(head);
    replace(main, welcome(state.listing));
    waitingModal(null, { tree: '', branch: '', refresh, notify });
  } else if (!chosen) {
    replace(head);
    replace(main, unlisted());
    waitingModal(null, { tree: '', branch: '', refresh, notify });
  } else if (state.logStatus !== 200) {
    replace(head);
    replace(main, failedLog(state.logStatus, state.log, chosen.tree));
    waitingModal(null, { tree: chosen.tree, branch: chosen.branch, refresh, notify });
  } else {
    drawLog(route, chosen, head, main);
  }
  if (focus) {
    const again = /** @type {HTMLInputElement | null} */ (document.getElementById(focus.id));
    if (again) {
      again.focus();
      if (typeof focus.start === 'number' && 'setSelectionRange' in again) {
        try {
          again.setSelectionRange(focus.start, focus.end ?? focus.start);
        } catch {
          // An input that holds no text selection.
        }
      }
    }
  }
}

/**
 * What the page shows for an Assembly's address that no Assembly listed holds.
 */
function unlisted() {
  return h(
    'section',
    { class: 'welcome' },
    h('h2', {}, 'This Assembly is not listed'),
    h('p', {}, 'No tree the page server serves holds it. Choose an Assembly or a Yard Log from the list.'),
  );
}

/**
 * Draws the Yard Log `shown`, which `route` names, in `head` and `main`: as an Assembly where it
 * holds one, with the station and the cycle picked on its line, else as a plain Yard Log.
 * @param {import('./route.js').Route} route
 * @param {{ tree: string, branch: string }} shown
 * @param {HTMLElement} head
 * @param {HTMLElement} main
 */
function drawLog(route, shown, head, main) {
  const scrolled = scrollOf(main);
  const assembly = assemblyOf(state.log);
  // An Assembly keeps its own address, whichever address opened it.
  const at = assembly ? { assembly: assembly.key, station: route.station, cycle: route.cycle } : { tree: shown.tree, branch: shown.branch };
  const go = (/** @type {import('./route.js').Route} */ more) => {
    location.hash = format({ ...at, ...more });
  };
  // Leads to a place in the timeline; where its address is the one already shown, as when the
  // person scrolled away from it, the page comes to it again.
  const follow = (/** @type {import('./route.js').Route} */ more) => {
    prefs.set('view', 'timeline');
    const before = location.hash;
    go(more);
    if (location.hash !== before) return;
    aimed = '';
    render();
  };
  // A change drawn again leaves the list and the pane where they were scrolled; only a stage, a
  // block or a spec node chosen anew, or another view or Yard Log, moves them.
  const aim = JSON.stringify([shown.tree, shown.branch, route.station ?? null, route.stage ?? null, route.block ?? null, route.node ?? null, prefs.view(Boolean(assembly))]);
  const arriving = aim !== aimed;
  const context = {
    tree: shown.tree,
    branch: shown.branch,
    last: lastVisit(state.log),
    now: Date.now(),
    width: contentWidth(main) || 960,
    refresh,
    notify,
    onView: render,
    // A pick in an Assembly's Gantt chart names the station and the cycle it lies in as well, the
    // cycle shown before never carried to it.
    onPick: (/** @type {string} */ id, /** @type {{ station?: string, cycle?: string }} */ at = {}) => {
      prefs.set('view', 'timeline');
      go({ cycle: undefined, ...at, stage: stageOf(state.log, id), block: blockOf(state.log, id) });
    },
    chosen: { stage: route.stage, block: route.block },
    onChoose: (/** @type {string} */ stage, /** @type {string | undefined} */ block) => go({ stage, block }),
    onWaiting: openWaiting,
    place: placeOf(state.listing, shown.tree),
    isAssembly: Boolean(assembly),
    station: route.station,
    cycle: route.cycle,
    // Each station picked folds the intent and the spec diff again. The pick of the station
    // already shown leaves the address as it is, so the page draws itself.
    onStation: (/** @type {string} */ station) => {
      foldDocuments(state.log);
      const before = location.hash;
      go({ station, cycle: undefined });
      if (location.hash === before) render();
    },
    onCycle: (/** @type {string} */ cycle) => go({ cycle }),
    // A cycle's tokens lead to the Assembly's costs, opened at that cycle.
    onCosts: (/** @type {string} */ cycle) => {
      prefs.set('view', 'tokens');
      go({ cycle });
      render();
    },
    node: route.node,
    arriving,
    // A spec node leads to its row of the spec diff, and a task to its row of Build's record.
    onNode: (/** @type {string} */ node) => follow({ node }),
    onTask: (/** @type {string} */ key) => {
      const id = blocksByKey(state.log).get(key)?.id;
      if (id) follow({ cycle: undefined, ...placeOfBlock(state.log, assembly, key), stage: stageOf(state.log, id), block: id });
    },
  };
  const notice = h('p', { id: 'notice', class: 'notice', role: 'status', 'aria-live': 'polite' }, state.notice);
  if (assembly) {
    replace(head, assemblyHead(state.log, assembly, context));
    replace(main, notice, assemblyView(state.log, assembly, context));
  } else {
    replace(head, logHead(state.log, context));
    replace(main, notice, logView(state.log, context));
  }
  // What waits on the person lies in the modal, outside what is drawn again at each change; an
  // Assembly's record answers it in place, at the station where it waits.
  const show = assembly
    ? (/** @type {string} */ key) => {
        prefs.set('view', 'timeline');
        const before = location.hash;
        go({ cycle: undefined, ...placeOfBlock(state.log, assembly, key), stage: undefined, block: undefined });
        if (location.hash === before) render();
      }
    : undefined;
  waitingModal(state.log, { tree: shown.tree, branch: shown.branch, refresh, notify, show });
  drawAll(main);
  settle(main);
  const sameLog = scrolled.log === JSON.stringify([shown.tree, shown.branch]);
  const isTimeline = prefs.view(Boolean(assembly)) === 'timeline';
  if (route.block && isTimeline) pick(route.block, arriving);
  if (sameLog) restoreScroll(main, scrolled, !arriving);
  if (arriving && isTimeline) {
    if (route.node) reveal(`node-${route.node}`);
    if (route.block) reveal(`block-${route.block}`);
  }
  // The costs opened at a cycle bring its row into view.
  if (assembly && route.cycle && prefs.view() === 'tokens') document.getElementById(`costs-cycle-${route.cycle}`)?.scrollIntoView({ block: 'center' });
  aimed = aim;
  drawnLog = JSON.stringify([shown.tree, shown.branch]);
}

/**
 * The width within `element`'s padding, which a view drawn in it has.
 * @param {HTMLElement} element
 */
function contentWidth(element) {
  const style = getComputedStyle(element);
  return element.clientWidth - parseFloat(style.paddingLeft || '0') - parseFloat(style.paddingRight || '0');
}

/**
 * The repository a tree belongs to in the listing, and whether it is the repository's main
 * worktree; none for a tree the listing does not hold.
 * @param {any} listing
 * @param {string} tree
 */
function placeOf(listing, tree) {
  for (const repository of listing?.repositories ?? []) {
    const found = (repository.trees ?? []).find((each) => each.tree === tree);
    if (found) return { repository: repository.repository, main: Boolean(found.main) };
  }
  return undefined;
}

/**
 * The id of the stage `id` names, itself or the stage that holds the block `id`.
 * @param {any} log
 * @param {string} id
 */
function stageOf(log, id) {
  for (const stage of log?.stages ?? []) {
    if (stage.id === id || (stage.blocks ?? []).some((block) => block.id === id)) return stage.id;
  }
  return undefined;
}

/**
 * The block `id` names, where it is a block and not a stage.
 * @param {any} log
 * @param {string} id
 */
function blockOf(log, id) {
  return (log?.stages ?? []).some((stage) => stage.id === id) ? undefined : id;
}

/** The stage, block, spec node, view and Yard Log the panes were last brought to, as JSON. */
let aimed = '';
/** The Yard Log drawn last, as JSON. */
let drawnLog = '';

/**
 * Where the main column, the list and the pane are scrolled, before they are drawn again.
 * @param {HTMLElement} main
 */
function scrollOf(main) {
  return {
    log: drawnLog,
    main: main.scrollTop,
    list: main.querySelector('.stage-list')?.scrollTop ?? 0,
    pane: main.querySelector('.stage-pane')?.scrollTop ?? 0,
  };
}

/**
 * Scrolls the main column and the list back to where they were, and the pane too where `pane`.
 * @param {HTMLElement} main
 * @param {ReturnType<typeof scrollOf>} was
 * @param {boolean} pane
 */
function restoreScroll(main, was, pane) {
  main.scrollTop = was.main;
  const list = main.querySelector('.stage-list');
  if (list) list.scrollTop = was.list;
  const shown = main.querySelector('.stage-pane');
  if (pane && shown) shown.scrollTop = was.pane;
}

/**
 * Marks the block `id` in the pane of its stage as the block chosen, and opens what folds it there;
 * as the page comes to it, where `arriving`, a block that is a row of a list is opened too, and
 * then left as the person folds it.
 * @param {string} id
 * @param {boolean} arriving
 */
function pick(id, arriving) {
  const target = document.getElementById(`block-${id}`);
  if (!target) return;
  for (let at = target; at; at = at.parentElement) {
    if (at instanceof HTMLDetailsElement) at.open = true;
  }
  const row = arriving ? target.querySelector(':scope > details.row-fold') : null;
  if (row instanceof HTMLDetailsElement) row.open = true;
  target.classList.add('is-picked');
}

/**
 * Brings the element `id` into view where it lies, a row or a group by its head, since what it
 * holds may be taller than the window.
 * @param {string} id
 */
function reveal(id) {
  const target = document.getElementById(id);
  (target?.querySelector(':scope > summary, :scope > h4, :scope > details.row-fold > summary') ?? target)?.scrollIntoView({ block: 'center' });
}

/**
 * The Yard Log a route names, by its tree and its branch, without what is picked and chosen in
 * it: an Assembly's, through the list the page holds; none where the list holds no such
 * Assembly.
 * @param {import('./route.js').Route | null} route
 * @returns {{ tree: string, branch: string } | null}
 */
function logOf(route) {
  if (!route) return null;
  if (route.assembly) {
    const found = listedAssembly(state.listing, route.assembly);
    return found && { tree: found.tree, branch: found.branch };
  }
  return route.tree && route.branch ? { tree: route.tree, branch: route.branch } : null;
}

function start() {
  // The sidebar takes the person's choice before anything is loaded, so a folded one never shows open.
  document.body.classList.toggle('is-folded', prefs.folded());
  let shownLog = JSON.stringify(logOf(parse(location.hash)));
  window.addEventListener('hashchange', () => {
    state.notice = '';
    // A stage or a block chosen in the Yard Log shown is drawn from what the page holds.
    const next = JSON.stringify(logOf(parse(location.hash)));
    const same = next === shownLog && state.log;
    shownLog = next;
    if (same) render();
    else void load();
  });
  // The Gantt chart is drawn again when the room it has changes, and while the person drags the
  // sidebar's edge only once they let it go; the padding that the timeline and the other views
  // give the pane differently is not a change of that room.
  const room = document.getElementById('log') ?? document.body;
  let width = 0;
  const fit = () => {
    const next = room.clientWidth;
    if (next !== width && width && prefs.view() === 'gantt') render();
    width = next;
  };
  new ResizeObserver(() => {
    if (!sideHeld()) fit();
  }).observe(room);
  // The times of the running Yard Logs grow where they stand, between one draw of the list and the next.
  setInterval(() => tick(document, Date.now()), TICK);
  // The sidebar's right edge, and the width the person chose, lie outside what is drawn again at each change.
  document.getElementById('side')?.append(sideEdge(fit));
  api.follow({
    onHello: (hello) => {
      // A page server with other page files took over: the page takes them up. What the person
      // chose and did not send is kept in the browser, so it outlives the reload.
      if (servesOtherFiles(state.hello, hello)) {
        location.reload();
        return;
      }
      if (hello.loft) state.hello ??= hello;
      refresh();
    },
    onChange: refresh,
    onState: (open, stopped) => {
      document.body.classList.toggle('is-offline', !open);
      const words = document.querySelector('.connection-words');
      if (words) words.textContent = open ? 'Live' : stopped
        ? 'Yard was stopped. Run loft yard start to resume. Waiting to reconnect…'
        : 'Reconnecting to the page server…';
    },
  });
  void load();
}

if (typeof window !== 'undefined' && document.getElementById('log')) start();
