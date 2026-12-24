// What an Assembly's graph has on its canvas from one draw to the next. Each change of the layout
// gives a thing a new place, and the thing slides there: a card slides and takes its new size, a
// new one grows in, one whose state changed is ringed for a moment, and one that is gone fades.

import { GATE, TITLE } from './layout.js';

/**
 * @typedef {import('./layout.js').Layout} Layout
 * @typedef {import('./layout.js').Item} Item
 * @typedef {import('./layout.js').Head} Head
 * @typedef {import('./layout.js').Frame} Frame
 * @typedef {import('./layout.js').GateMark} GateMark
 * @typedef {{ x: number, y: number, w: number, h: number }} Box
 * @typedef {{ thing: Item, at: Box, scale: number, alpha: number, ringed: number, gone: boolean }} CardNode
 * @typedef {{ thing: Head | Frame, at: Box }} BoxNode
 * @typedef {Item | Head | Frame | GateMark} Thing
 * @typedef {{ layout: Layout | null, cards: Map<string, CardNode>, boxes: Map<string, BoxNode>, hovered: Thing | null, tied: Set<string> }} Scene
 * `at` is where a thing is drawn now, on its way to the place its layout gives it.
 */

/** How long a new or changed card is ringed, in milliseconds. */
export const RINGED = 900;

/** The states of a card that pulses, and the status of a stage whose mark does. */
const LIVE = new Set(['active', 'running', 'waiting']);

/** @returns {Scene} */
export function emptyScene() {
  return { layout: null, cards: new Map(), boxes: new Map(), hovered: null, tied: new Set() };
}

/** @param {Box} place @returns {Box} */
function box({ x, y, w, h }) {
  return { x, y, w, h };
}

/**
 * Puts `layout` on `scene` at the time `now`. What is on it already slides to its new place, or
 * lies there at once where `still`.
 * @param {Scene} scene
 * @param {Layout} layout
 * @param {number} now
 * @param {boolean} still
 */
export function place(scene, layout, now, still) {
  scene.layout = layout;
  const gone = new Set(scene.cards.keys());
  for (const item of layout.items) {
    gone.delete(item.key);
    const card = scene.cards.get(item.key);
    if (!card || still) {
      scene.cards.set(item.key, { thing: item, at: box(item), scale: still ? 1 : 0, alpha: 1, ringed: still ? -Infinity : now, gone: false });
      continue;
    }
    if (card.thing.state !== item.state) card.ringed = now;
    Object.assign(card, { thing: item, alpha: 1, gone: false });
  }
  for (const key of gone) {
    if (still) scene.cards.delete(key);
    else /** @type {CardNode} */ (scene.cards.get(key)).gone = true;
  }
  const boxes = [...layout.heads, ...layout.frames].map((thing) => /** @type {[string, BoxNode]} */ ([thing.key, { thing, at: still ? box(thing) : scene.boxes.get(thing.key)?.at ?? box(thing) }]));
  scene.boxes = new Map(boxes);
  if (scene.hovered) hover(scene, everything(scene).find((thing) => thing.key === scene.hovered?.key) ?? null);
}

/** @param {Box} at @param {Box} to @param {number} rate */
function slide(at, to, rate) {
  let moving = false;
  for (const side of /** @type {const} */ (['x', 'y', 'w', 'h'])) {
    const left = to[side] - at[side];
    if (Math.abs(left) < 0.5) at[side] = to[side];
    else {
      at[side] += left * rate;
      moving = true;
    }
  }
  return moving;
}

/**
 * Moves everything on `scene` one frame toward its place. Gives whether anything in it moves or
 * pulses still, and so is to be drawn again.
 * @param {Scene} scene
 * @param {number} now
 */
export function step(scene, now) {
  let moving = false;
  for (const [key, card] of scene.cards) {
    moving = slide(card.at, card.thing, 0.18) || moving;
    card.scale = card.scale > 0.99 ? 1 : card.scale + (1 - card.scale) * 0.14;
    if (card.gone) card.alpha -= 0.07;
    if (card.alpha <= 0) scene.cards.delete(key);
    moving ||= card.scale < 1 || card.gone || now - card.ringed < RINGED || LIVE.has(card.thing.state);
  }
  for (const { thing, at } of scene.boxes.values()) {
    moving = slide(at, thing, 0.18) || moving;
    moving ||= thing.kind === 'frame' && LIVE.has(thing.stage.status);
  }
  return moving;
}

/** Whether a card or a stage in `state` pulses. @param {string} state */
export function isLive(state) {
  return LIVE.has(state);
}

/**
 * Where a gate is drawn: in the gap beside its station's head.
 * @param {Scene} scene
 * @param {GateMark} gate
 */
export function gatePoint(scene, gate) {
  const head = scene.boxes.get(`head:${gate.station}`)?.at;
  if (!head) return null;
  const off = gate.shared ? GATE / 4 : GATE / 2;
  return { x: gate.side === 'opens' ? head.x - off : head.x + head.w + off, y: head.y + 2 };
}

/** Everything of the layout the pointer may rest on. @param {Scene} scene @returns {Thing[]} */
function everything(scene) {
  const layout = scene.layout;
  return layout ? [...layout.items, ...layout.gates, ...layout.heads, ...layout.frames] : [];
}

/** @param {Box} at @param {number} x @param {number} y @param {number} [margin] */
function holds(at, x, y, margin = 0) {
  return x >= at.x - margin && x <= at.x + at.w + margin && y >= at.y - margin && y <= at.y + at.h + margin;
}

/**
 * What lies on `scene` at `x` and `y`: a card, a gate, a station's head or a stage's title.
 * @param {Scene} scene
 * @param {number} x
 * @param {number} y
 * @returns {Thing | null}
 */
export function hit(scene, x, y) {
  for (const card of scene.cards.values()) if (!card.gone && holds(card.at, x, y, 1)) return card.thing;
  for (const gate of scene.layout?.gates ?? []) {
    const point = gatePoint(scene, gate);
    if (point && holds({ ...point, w: 0, h: 0 }, x, y, 8)) return gate;
  }
  for (const { thing, at } of scene.boxes.values()) if (holds(thing.kind === 'frame' ? { ...at, h: TITLE } : at, x, y)) return thing;
  return null;
}

/**
 * Rests the pointer on `thing`, or on nothing, and ties to a card the others its subagents worked
 * on: a task's subagent wherever it ran, or a subagent's tasks.
 * @param {Scene} scene
 * @param {Thing | null} thing
 */
export function hover(scene, thing) {
  scene.hovered = thing;
  const mine = thing?.kind === 'card' ? thing.agents : new Set();
  scene.tied = new Set((scene.layout?.items ?? []).filter((item) => item.key !== thing?.key && [...item.agents].some((agent) => mine.has(agent))).map((item) => item.key));
}
