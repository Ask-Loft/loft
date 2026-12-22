// What the page keeps of each Yard Log in this browser: each fold the person opened or closed, by
// a record's key and a name (`<record key>/<name>`), the Feature Group open in each spec-change
// view, and where its Gantt chart was scrolled. A fold is kept only while it differs from its
// default, and a stage's only while its status is the one it was set under; what a Yard Log no
// longer holds is forgotten as it is drawn, and so are all but the 30 Yard Logs opened last. A
// write waits a moment, so that a scroll does not rewrite storage at every frame, and is made at
// once when the page is hidden; it takes up what another tab wrote of the other Yard Logs.
//
// Only the person folds what is open: a fold the page drew open stays open when it is drawn
// again, whatever its default has become, and is kept so as though the person had opened it. A
// fold that yields is the exception: one the person never opened folds with its default.

import { h } from '../dom.js';
import { getJson, setJson } from '../prefs.js';

const NAME = 'kept';
/** How many Yard Logs the browser keeps. */
const LOGS = 30;
/** How long a write waits, in milliseconds. */
const WAIT = 150;

/**
 * @typedef {{ value: any, basis?: string }} Entry
 * @typedef {{ at: number, folds: Record<string, Entry>, gantt?: { left: number, top: number } }} Kept
 * @typedef {{ path: string | null, open: boolean, basis?: string, yields?: boolean }} Fold
 */

/** @type {Record<string, Kept> | null} */
let all = null;
/** The key of the Yard Log drawn. */
let current = '';
/** What is kept while no Yard Log is drawn, in memory only. @type {Kept} */
let loose = { at: 0, folds: {} };
/** The Yard Logs changed since the last write. */
const dirty = new Set();
/** @type {ReturnType<typeof setTimeout> | null} */
let pending = null;
/**
 * The folds of the current draw: each `<details>`, and each button that opens and folds what it
 * controls, as its `aria-expanded` says.
 * @type {Map<HTMLElement, Fold & { path: string }>}
 */
const drawn = new Map();
/** The paths of the folds the last draw of the Yard Log drawn left open on the screen. */
let shown = new Set();

/** @param {HTMLElement} node */
function isOpen(node) {
  return node.tagName === 'DETAILS' ? /** @type {HTMLDetailsElement} */ (node).open : node.getAttribute('aria-expanded') === 'true';
}

/** @returns {Record<string, Kept>} */
function store() {
  all ??= getJson(NAME, {});
  return /** @type {Record<string, Kept>} */ (all);
}

/** @returns {Kept} */
function mine() {
  if (!current) return loose;
  const logs = store();
  logs[current] ??= { at: 0, folds: {} };
  return logs[current];
}

/**
 * All but the `LOGS` Yard Logs opened last, which the browser forgets.
 * @param {Record<string, Kept>} logs
 */
function bound(logs) {
  const newest = Object.entries(logs).sort(([, a], [, b]) => (b.at ?? 0) - (a.at ?? 0));
  for (const [key] of newest.slice(LOGS)) delete logs[key];
}

function save() {
  if (!current) return;
  dirty.add(current);
  if (!pending) pending = setTimeout(flush, WAIT);
}

/**
 * Keeps how `node` stands where it is not as it was drawn, which is the person's act: a browser
 * also tells of each fold drawn open. One that yields, opened by the person, is kept though its
 * default is open too, since that default folds later.
 * @param {HTMLElement} node
 */
export function keep(node) {
  const fold = drawn.get(node);
  const open = isOpen(node);
  if (!fold || get(fold.path, fold.open, fold.basis) === open) return;
  set(fold.path, open, fold.yields && open ? false : fold.open, fold.basis);
}

// Native toggle events are deferred: navigation or another draw can arrive before them.
function captureFolds() {
  for (const node of drawn.keys()) if (node.isConnected) keep(node);
}

/** Writes what changed now, over what another tab wrote of the other Yard Logs. */
export function flush() {
  captureFolds();
  if (pending) clearTimeout(pending);
  pending = null;
  if (!dirty.size || !all) return;
  /** @type {Record<string, Kept>} */
  const fresh = getJson(NAME, {});
  for (const key of dirty) {
    if (all[key]) fresh[key] = all[key];
    else delete fresh[key];
  }
  bound(fresh);
  dirty.clear();
  setJson(NAME, fresh);
  all = fresh;
}

/** Forgets what is held in memory, as a page loaded again does; for the tests. */
export function reset() {
  if (pending) clearTimeout(pending);
  pending = null;
  all = null;
  current = '';
  loose = { at: 0, folds: {} };
  dirty.clear();
  drawn.clear();
  shown = new Set();
}

/**
 * Makes `log` the Yard Log drawn: the newest opened, holding no fold of a block it no longer holds.
 * @param {any} log
 */
export function begin(log) {
  captureFolds();
  const key = log?.yardLog?.key ?? '';
  // A draw made since the last begin says what lies open on the screen; a begin again with
  // nothing drawn between leaves it as it was.
  if (key !== current) shown = new Set();
  else if (drawn.size) shown = new Set([...drawn].filter(([node]) => node.isConnected && isOpen(node)).map(([, fold]) => fold.path));
  drawn.clear();
  current = key;
  if (!current) {
    loose = { at: 0, folds: {} };
    return;
  }
  const logs = store();
  const kept = mine();
  // Written only where it changed, since each change of the Yard Log draws the page again.
  let changed = false;
  const others = Object.entries(logs).filter(([key]) => key !== current);
  const newest = Math.max(0, ...others.map(([, each]) => each.at ?? 0));
  if (kept.at <= newest) {
    kept.at = newest + 1;
    changed = true;
  }
  // A section's folds belong to Yard Log itself; block folds still expire with their blocks.
  const keys = new Set([current]);
  for (const stage of log.stages ?? []) {
    keys.add(stage.key);
    for (const block of stage.blocks ?? []) keys.add(block.key);
  }
  for (const path of Object.keys(kept.folds)) {
    if (!keys.has(path.split('/')[0])) {
      delete kept.folds[path];
      changed = true;
    }
  }
  const held = Object.keys(logs).length;
  bound(logs);
  if (changed || Object.keys(logs).length !== held) save();
}

/**
 * What the person chose at `path`, or `fallback` where they chose nothing under `basis`.
 * @template T
 * @param {string} path
 * @param {T} fallback
 * @param {string} [basis]
 * @returns {T}
 */
export function get(path, fallback, basis = '') {
  const entry = mine().folds[path];
  if (!entry || (entry.basis ?? '') !== basis) return fallback;
  return entry.value;
}

/**
 * Keeps `value` at `path`, under `basis`, or forgets it where it is `fallback`.
 * @param {string} path
 * @param {unknown} value
 * @param {unknown} fallback
 * @param {string} [basis]
 */
export function set(path, value, fallback, basis = '') {
  const folds = mine().folds;
  if (JSON.stringify(value) === JSON.stringify(fallback)) delete folds[path];
  else folds[path] = basis ? { value, basis } : { value };
  save();
}

/**
 * Whether the fold at `path` is drawn open: as the person left it, else as `open` says under
 * `basis`; and open whatever they say where the last draw left it open, which it then keeps.
 * @param {string} path
 * @param {boolean} open
 * @param {string} [basis]
 */
export function opened(path, open, basis = '') {
  const value = get(path, open, basis);
  if (value || !shown.has(path)) return value;
  set(path, true, open, basis);
  return true;
}

/**
 * Takes `node`, drawn for the fold at `path`, among the folds of this draw, whose state the next
 * draw reads.
 * @param {HTMLElement} node
 * @param {Fold & { path: string }} fold
 */
export function track(node, fold) {
  drawn.set(node, fold);
}

/** Whether `node` is among the folds of this draw. @param {Node} node */
export function isFold(node) {
  return drawn.has(/** @type {HTMLElement} */ (node));
}

/**
 * Has `live`, which stays on the page, stand for the fold drawn again as `fresh`, which does not
 * come to it.
 * @param {HTMLElement} live
 * @param {HTMLElement} fresh
 */
export function adopt(live, fresh) {
  const fold = drawn.get(fresh);
  if (!fold) return;
  drawn.delete(fresh);
  drawn.set(live, fold);
}

/**
 * Has the next draw fold each fold at `paths` where its default is folded, as the person's own act
 * asks, whatever the screen shows of it now.
 * @param {...string} paths
 */
export function close(...paths) {
  for (const [node, fold] of drawn) if (paths.includes(fold.path)) drawn.delete(node);
  for (const path of paths) shown.delete(path);
}

/**
 * A `<details>` open as the person left it at `path`, or as `open` says, keeping each toggle.
 * Without a path it is kept nowhere. One that `yields` folds once `open` no longer holds, though
 * the last draw left it open, unless the person opened it.
 * @param {Fold} fold
 * @param {Record<string, any>} attributes
 * @param {...any} children
 */
export function details(fold, attributes, ...children) {
  const { path, open, basis } = fold;
  const draw = fold.yields ? get : opened;
  const node = /** @type {HTMLDetailsElement} */ (h(
    'details',
    {
      ...attributes,
      open: path ? draw(path, open, basis) : open,
      ontoggle: path ? (/** @type {Event} */ event) => keep(/** @type {HTMLElement} */ (event.currentTarget)) : null,
    },
    ...children,
  ));
  if (path) track(node, { ...fold, path });
  return node;
}

/** The folds of the trace view, each folded unless the person opened it. */
export const folds = {
  /** @param {string | null} path */
  open: (path) => Boolean(path && get(path, false)),
  /** @param {string | null} path @param {boolean} open */
  set: (path, open) => {
    if (path) set(path, open, false);
  },
};

/** Where the Gantt chart of the Yard Log drawn was scrolled, or `null` before it was shown. */
export function scroll() {
  return mine().gantt ?? null;
}

/** @param {{ left: number, top: number }} value */
export function setScroll(value) {
  mine().gantt = value;
  save();
}

// Navigation can precede the first deferred toggle event, so saving is ready from the start.
if (typeof globalThis.addEventListener === 'function') globalThis.addEventListener('pagehide', flush);
