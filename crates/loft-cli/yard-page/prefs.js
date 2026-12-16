// What the page keeps in this browser, and only here: the order of the stages, the view chosen,
// whether the sidebar is folded and the graph's key open, which folds of the sidebar's list the
// person opened, the sizes the person dragged, the revision of each Yard Log's last visit, and the
// answers chosen and not sent. Storage may be missing or refuse, as in a private window; the page
// then works with what it holds in memory.

const PREFIX = 'yard.';

/** @type {Map<string, string>} */
const memory = new Map();

/** @returns {Storage | null} */
function storage() {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

/**
 * @param {string} name
 * @returns {string | null}
 */
export function get(name) {
  try {
    const kept = storage()?.getItem(PREFIX + name);
    if (kept !== null && kept !== undefined) return kept;
  } catch {
    // Storage refused; fall back to memory.
  }
  return memory.get(name) ?? null;
}

/**
 * @param {string} name
 * @param {string | null} value
 */
export function set(name, value) {
  if (value === null) memory.delete(name);
  else memory.set(name, value);
  try {
    if (value === null) storage()?.removeItem(PREFIX + name);
    else storage()?.setItem(PREFIX + name, value);
  } catch {
    // Storage refused; memory holds it for this visit.
  }
}

/**
 * A size kept in pixels, or none where none is kept or what is kept is no positive number.
 * @param {string} name
 * @returns {number | null}
 */
export function size(name) {
  const kept = Number(get(name));
  return Number.isFinite(kept) && kept > 0 ? kept : null;
}

/**
 * A kept JSON value, or `fallback`.
 * @template T
 * @param {string} name
 * @param {T} fallback
 * @returns {T}
 */
export function getJson(name, fallback) {
  const kept = get(name);
  if (kept === null) return fallback;
  try {
    return JSON.parse(kept);
  } catch {
    return fallback;
  }
}

/**
 * @param {string} name
 * @param {unknown} value
 */
export function setJson(name, value) {
  set(name, value === null || value === undefined ? null : JSON.stringify(value));
}

/**
 * Whether the person opened the fold `key` of the folds kept under `name`, each folded by default.
 * @param {string} name
 * @param {string} key
 */
export function isOpen(name, key) {
  return Boolean(getJson(name, {})[key]);
}

/**
 * Keeps whether the fold `key` of the folds under `name` is open; only the open ones take room.
 * @param {string} name
 * @param {string} key
 * @param {boolean} open
 */
export function keepOpen(name, key, open) {
  if (isOpen(name, key) === open) return;
  const kept = { ...getJson(name, {}) };
  if (open) kept[key] = true;
  else delete kept[key];
  setJson(name, Object.keys(kept).length ? kept : null);
}

/** The order of the stages: `newest` first unless the person chose `oldest`. */
export function order() {
  return get('order') === 'oldest' ? 'oldest' : 'newest';
}

/**
 * The view of the Yard Log shown: the `timeline` unless the person chose the `gantt` chart, the
 * `tokens` or the `consultation`, or the `graph`, which is an Assembly's alone: a plain Yard Log
 * shows its timeline where the person chose the graph last.
 * @param {boolean} [isAssembly]
 * @returns {'timeline' | 'graph' | 'gantt' | 'tokens' | 'consultation'}
 */
export function view(isAssembly = false) {
  const chosen = get('view');
  if (chosen === 'graph') return isAssembly ? chosen : 'timeline';
  return chosen === 'gantt' || chosen === 'tokens' || chosen === 'consultation' ? chosen : 'timeline';
}

/** Whether the list of Yard Logs is folded: open unless the person folded it. */
export function folded() {
  return get('list') === 'folded';
}
