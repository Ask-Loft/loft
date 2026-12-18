// The Yard page: the list of Yard Logs the page server serves and, at its own address, one
// branch's Yard Log, kept up with every change through the page server's stream.

import * as api from './answers/api.js';
import { h, replace } from './dom.js';
import { drawAll } from './diagrams/diagrams.js';
import { latest } from './shell/latest.js';
import * as prefs from './prefs.js';
import { format, parse } from './route.js';
import { held as sideHeld, edge as sideEdge } from './shell/side-width.js';
import { wantedBy } from './shell/change.js';
import { settle } from './activity/gantt.js';
import { failedLog, logHead, logView } from './activity/log.js';
import { sidebar, title, welcome } from './shell/trees.js';
import { openWaiting, waitingModal } from './activity/waiting.js';

const state = {
  /** @type {any} */ listing: null,
  /** @type {any} */ log: null,
  /** @type {number} */ logStatus: 0,
  /** @type {string | null} */ version: null,
  /** The revision each Yard Log was at when this visit began, by its key. @type {Map<string, number | null>} */
  visits: new Map(),
  notice: '',
};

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
  const [listing, log] = await Promise.all([
    wanted.listing ? readListing(api.trees()) : Promise.resolve(null),
    wanted.log ? readLog(route ? api.log(route.tree, route.branch) : Promise.resolve({ status: 0, body: null })) : Promise.resolve(null),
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
  const wanted = wantedBy(change, parse(location.hash));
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
  document.title = title(state.listing);
  const focused = /** @type {HTMLInputElement | null} */ (document.activeElement);
  const focus = focused?.id ? { id: focused.id, start: focused.selectionStart, end: focused.selectionEnd } : null;
  const main = document.getElementById('log');
  const side = document.getElementById('side-content');
  const head = document.getElementById('head');
  if (!main || !side || !head) return;
  // The sidebar is drawn again only when what it shows changed, not at each change of the Yard Log.
  const chosen = route && { tree: route.tree, branch: route.branch };
  const shown = JSON.stringify([state.listing, chosen, prefs.folded()]);
  if (shown !== drawnSide) {
    drawnSide = shown;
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
  } else if (state.logStatus !== 200) {
    replace(head);
    replace(main, failedLog(state.logStatus, state.log, route.tree));
    waitingModal(null, { tree: route.tree, branch: route.branch, refresh, notify });
  } else {
    const scrolled = scrollOf(main);
    /** @type {import('./activity/log.js').LogContext} */
    const context = {
      tree: route.tree,
      branch: route.branch,
      last: lastVisit(state.log),
      now: Date.now(),
      width: contentWidth(main) || 960,
      refresh,
      notify,
      onView: render,
      onPick: (id) => {
        prefs.set('view', 'timeline');
        location.hash = format({ tree: route.tree, branch: route.branch, stage: stageOf(state.log, id), block: blockOf(state.log, id) });
      },
      chosen: { stage: route.stage, block: route.block },
      onChoose: (stage, block) => {
        location.hash = format({ tree: route.tree, branch: route.branch, stage, block });
      },
      onWaiting: openWaiting,
      place: placeOf(state.listing, route.tree),
    };
    replace(head, logHead(state.log, context));
    replace(
      main,
      h('p', { id: 'notice', class: 'notice', role: 'status', 'aria-live': 'polite' }, state.notice),
      logView(state.log, context),
    );
    // What waits on the person lies in the modal, outside what is drawn again at each change.
    waitingModal(state.log, { tree: route.tree, branch: route.branch, refresh, notify });
    drawAll(main);
    settle(main);
    // A change drawn again leaves the list and the pane where they were scrolled; only a stage or
    // a block chosen anew, or another view or Yard Log, moves them.
    const aim = JSON.stringify([route.tree, route.branch, route.stage ?? null, route.block ?? null, prefs.view()]);
    const sameLog = scrolled.log === JSON.stringify([route.tree, route.branch]);
    if (route.block && prefs.view() === 'timeline') pick(route.block);
    if (sameLog) restoreScroll(main, scrolled, aim === aimed);
    if (aim !== aimed && route.block && prefs.view() === 'timeline') reveal(route.block);
    aimed = aim;
    drawnLog = JSON.stringify([route.tree, route.branch]);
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

/** The stage, block, view and Yard Log the panes were last brought to, as JSON. */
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
 * Marks the block `id` in the pane of its stage as the block chosen, and opens what folds it there.
 * @param {string} id
 */
function pick(id) {
  const target = document.getElementById(`block-${id}`);
  if (!target) return;
  for (let at = target; at; at = at.parentElement) {
    if (at instanceof HTMLDetailsElement) at.open = true;
  }
  target.classList.add('is-picked');
}

/**
 * Brings the block `id` into view in the pane of its stage.
 * @param {string} id
 */
function reveal(id) {
  document.getElementById(`block-${id}`)?.scrollIntoView({ block: 'center' });
}

/**
 * The Yard Log a route names, without the stage and the block chosen in it.
 * @param {import('./route.js').Route | null} route
 */
function logOf(route) {
  return route ? { tree: route.tree, branch: route.branch } : null;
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
  // The sidebar's right edge, and the width the person chose, lie outside what is drawn again at each change.
  document.getElementById('side')?.append(sideEdge(fit));
  api.follow({
    onHello: (protocol) => {
      // A page server of another version took over: the page takes up its files. What the person
      // chose and did not send is kept in the browser, so it outlives the reload.
      if (state.version && protocol.loft && protocol.loft !== state.version) {
        location.reload();
        return;
      }
      state.version ??= protocol.loft ?? null;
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
