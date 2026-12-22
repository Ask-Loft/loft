// A change drawn into the page: only what it alters is drawn anew. A view is drawn whole, as it
// reads now, and held against what the page shows: each part that says the same stays the very
// element it was, with its diagrams drawn, the text selected in it, the focus and what the person
// typed; each other part takes the place of the one before it, and one no longer held leaves. A
// part is a child of an element whose children are parts (`isParted`), so a view says itself how
// finely it is drawn again. A part that stays keeps the listeners it was first drawn with, so what
// a view draws names in its markup whatever its listeners act on, or they look it up when used.

import { add, drawnFrom, isParted } from '../dom.js';
import * as kept from './kept.js';

/** @typedef {[HTMLElement, HTMLElement]} Pair a fold on the page, and the same fold drawn again */

/** What a field holds, which its properties say and not its markup. */
const HELD = ['checked', 'value'];

/** The children of `node`, but the empty texts, which say nothing. @param {Node} node */
function childrenOf(node) {
  return /** @type {ChildNode[]} */ ([...node.childNodes]).filter((child) => child.nodeType !== 3 || child.nodeValue);
}

/**
 * What `node` was drawn from, where the page alters it once it is drawn; a diagram not drawn yet
 * is drawn from its source, as the diagram that takes its place is.
 * @param {Element} node
 */
function sourceOf(node) {
  return drawnFrom(node) ?? (node.tagName === 'PRE' ? node.querySelector(':scope > code.language-mermaid')?.textContent : undefined) ?? undefined;
}

/**
 * Whether what `live` and `fresh` say apart in the attribute `name` is no change: what the page
 * placed beside the pointer or made focusable itself, how a fold that is kept nowhere stands, and
 * what a field holds, which its properties say.
 * @param {Element} live
 * @param {Element} fresh
 * @param {string} name
 */
function isOwn(live, fresh, name) {
  if (name === 'style' || name === 'tabindex') return !fresh.hasAttribute(name);
  if (name === 'open') return live.tagName === 'DETAILS' && !kept.isFold(fresh);
  return live.tagName === 'INPUT' && HELD.includes(name);
}

/**
 * The attributes in which `fresh` differs from `live`.
 * @param {Element} live
 * @param {Element} fresh
 */
function changedIn(live, fresh) {
  return [...new Set([...live.getAttributeNames(), ...fresh.getAttributeNames()])].filter(
    (name) => live.getAttribute(name) !== fresh.getAttribute(name) && !isOwn(live, fresh, name),
  );
}

/** Whether two elements, where they are fields, hold the same. @param {any} live @param {any} fresh */
function holdsTheSame(live, fresh) {
  if (live.tagName === 'TEXTAREA') return live.value === fresh.value;
  return live.tagName !== 'INPUT' || HELD.every((name) => live[name] === fresh[name]);
}

/**
 * Whether `live`, on the page, says what `fresh`, drawn again, says. Each fold of the two goes to
 * `folds`.
 * @param {Node} live
 * @param {Node} fresh
 * @param {Pair[]} folds
 * @returns {boolean}
 */
function isSame(live, fresh, folds) {
  if (live.nodeType !== fresh.nodeType) return false;
  if (live.nodeType !== 1) return live.nodeValue === fresh.nodeValue;
  const [shown, drawn] = /** @type {HTMLElement[]} */ ([live, fresh]);
  const [was, is] = [sourceOf(shown), sourceOf(drawn)];
  if (was !== undefined || is !== undefined) return was === is;
  if (shown.tagName !== drawn.tagName || changedIn(shown, drawn).length || !holdsTheSame(shown, drawn)) return false;
  if (kept.isFold(drawn)) folds.push([shown, drawn]);
  const [before, now] = [childrenOf(shown), childrenOf(drawn)];
  return before.length === now.length && before.every((child, index) => isSame(child, now[index], folds));
}

/**
 * What a part is known by among those beside it: its tag with its id, its record's key or else its
 * first class.
 * @param {Node} node
 */
function nameOf(node) {
  if (node.nodeType !== 1) return node.nodeName;
  const part = /** @type {Element} */ (node);
  return `${part.tagName} ${part.id || part.getAttribute('data-key') || part.getAttribute('class')?.split(' ')[0]}`;
}

/**
 * The children of an element on the page that are not matched yet with one drawn again.
 * @param {HTMLElement} live
 */
function unmatched(live) {
  /** @type {Map<string, ChildNode[]>} */
  const byName = new Map();
  for (const child of live.childNodes) {
    const name = nameOf(child);
    const named = byName.get(name);
    if (named) named.push(child);
    else byName.set(name, [child]);
  }
  return {
    /**
     * Takes the first child named as `next` is that `isIt` finds, where there is one.
     * @param {ChildNode} next
     * @param {(child: ChildNode) => boolean} isIt
     */
    take: (next, isIt) => {
      const named = byName.get(nameOf(next)) ?? [];
      const at = named.findIndex(isIt);
      return at < 0 ? null : named.splice(at, 1)[0];
    },
    /** Those no one took. */
    rest: () => [...byName.values()].flat(),
  };
}

/**
 * Has `live`, which stays on the page, say of itself what `fresh` says of itself.
 * @param {HTMLElement} live
 * @param {HTMLElement} fresh
 */
function dress(live, fresh) {
  for (const name of changedIn(live, fresh)) {
    const value = fresh.getAttribute(name);
    if (value === null) live.removeAttribute(name);
    else live.setAttribute(name, value);
  }
  kept.adopt(live, fresh);
}

/**
 * Brings the children of `live` in line with those of `fresh`: one that says the same stays, one
 * that changed and whose children are parts stays with its own brought in line, and each other is
 * the new one.
 * @param {HTMLElement} live
 * @param {HTMLElement} fresh
 */
function settle(live, fresh) {
  const wanted = childrenOf(fresh);
  const left = unmatched(live);
  /** What stays on the page in place of each child drawn again. @type {Map<ChildNode, ChildNode>} */
  const stays = new Map();
  for (const next of wanted) {
    /** @type {Pair[]} */
    let folds = [];
    const same = left.take(next, (child) => isSame(child, next, (folds = [])));
    if (!same) continue;
    stays.set(next, same);
    for (const [shown, drawn] of folds) kept.adopt(shown, drawn);
  }
  for (const next of wanted) {
    const changed = !stays.has(next) && isParted(next) ? left.take(next, isParted) : null;
    if (!changed) continue;
    stays.set(next, changed);
    const [shown, drawn] = /** @type {HTMLElement[]} */ ([changed, next]);
    dress(shown, drawn);
    settle(shown, drawn);
  }
  for (const child of left.rest()) child.remove();
  // What stays is moved only where the order changed, since a move takes the focus from it.
  let at = live.firstChild;
  for (const next of wanted) {
    const child = stays.get(next) ?? next;
    if (child === at) at = at.nextSibling;
    else live.insertBefore(child, at);
  }
}

/**
 * Draws `children` into `live`, where each part of them that says the same as on the page stays.
 * @param {HTMLElement} live
 * @param {...(import('../dom.js').Child | import('../dom.js').Child[])} children
 */
export function repaint(live, ...children) {
  const fresh = document.createElement('div');
  add(fresh, ...children);
  settle(live, fresh);
}
