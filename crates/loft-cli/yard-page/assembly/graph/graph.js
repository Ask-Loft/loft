// An Assembly as a graph in action: each station a column along the line with its gates between
// them, and in each column the stages that ran there with a card for each thing worked on. It is
// drawn on a canvas, which holds an Assembly of hundreds of cards and moves them on every change,
// and it keeps its cards from one draw of the page to the next, so that the page's live stream
// shows the work moving. `model.js` says what it shows at a time, `layout.js` where each thing
// lies, `scene.js` how it gets there and `draw.js` how it looks.

import { h } from '../../dom.js';
import { chart } from '../../activity/lanes.js';
import { draw, pageColors } from './draw.js';
import { graphKey } from './key.js';
import { lay } from './layout.js';
import { modelOf, spanOf } from './model.js';
import { advance, live, replayControls } from './replay.js';
import { emptyScene, hit, hover, place, step } from './scene.js';
import { headWords, tipOf } from './tips.js';

/**
 * @typedef {{ log: any, assembly: any, onPick: (id: string) => void }} Shown
 * `onPick` opens the timeline at the stage or the block whose id it is given.
 */

/** The least height the graph takes, and the room it leaves beneath it. */
const HEIGHT = { least: 220, beneath: 24 };
/** The room a graph is laid out in before the page gives it one. */
const ASSUMED = { width: 960, height: 560 };
/** How often a replay lays the graph out again, in milliseconds. */
const REPLAYED = 90;

/** The graph drawn last, kept while its Yard Log is the one shown. @type {ReturnType<typeof openGraph> | null} */
let open = null;

// The graph reads its colors as it is laid out, and fills the window's height.
globalThis.matchMedia?.('(prefers-color-scheme: dark)').addEventListener?.('change', () => open?.refresh());
window.addEventListener('resize', () => open?.wake());

/**
 * The graph of the Assembly `shown` holds, with the bar that replays it and its key.
 * @param {Shown} shown
 * @returns {HTMLElement}
 */
export function graphView(shown) {
  const key = String(shown.log.yardLog?.key);
  if (open?.key !== key) {
    open?.close();
    open = openGraph(key);
  }
  open.show(shown);
  return open.panel;
}

/** The height the window leaves beneath where `holder` starts. @param {HTMLElement} holder */
function heightFor(holder) {
  const main = holder.closest('main');
  if (!main) return HEIGHT.least;
  const top = holder.getBoundingClientRect().top - main.getBoundingClientRect().top + main.scrollTop;
  return Math.max(HEIGHT.least, Math.floor(main.clientHeight - top - HEIGHT.beneath));
}

/** Puts `tip` in the window beside the pointer, on the side that has room for it. @param {HTMLElement} tip @param {MouseEvent} event */
function beside(tip, event) {
  const right = event.clientX + 14;
  const below = event.clientY + 16;
  const left = right + tip.offsetWidth > window.innerWidth - 8 ? event.clientX - tip.offsetWidth - 14 : right;
  const top = below + tip.offsetHeight > window.innerHeight - 8 ? event.clientY - tip.offsetHeight - 12 : below;
  tip.style.left = `${Math.max(8, left)}px`;
  tip.style.top = `${Math.max(8, top)}px`;
}

/** The graph of the Yard Log `key`. @param {string} key */
function openGraph(key) {
  const scene = emptyScene();
  const replay = live();
  const canvas = /** @type {HTMLCanvasElement} */ (h('canvas', { class: 'graph-canvas', role: 'img' }));
  const tip = h('div', { class: 'graph-tip', hidden: true });
  const holder = h('div', { class: 'graph-holder' }, canvas, tip);
  const scope = h('p', { class: 'graph-scope', hidden: true });
  const replaying = replayControls(replay, () => refresh());
  const words = graphKey(() => wake());
  const panel = h('section', { class: 'graph-panel', 'aria-label': 'The Assembly as a graph' }, scope, h('div', { class: 'graph-bar' }, replaying.controls, words.button), words.key, holder);
  const observer = globalThis.ResizeObserver ? new ResizeObserver(() => wake()) : null;
  observer?.observe(holder);

  /** @type {Shown | null} */ let shown = null;
  /** @type {any} */ let gantt = null;
  /** @type {import('./model.js').Model} */ let model = { stations: [], stages: [] };
  /** @type {string | undefined} */ let narrowed;
  let colors = pageColors();
  let room = ASSUMED;
  // Nothing slides until it has once been laid out in the room the page gives it.
  let settled = false;
  let frame = 0;
  let last = 0;
  let laid = 0;

  const isStill = () => globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;

  /** Lays the graph out again: for a change of the data, of the room or of the time drawn. */
  function layOut() {
    if (!shown) return;
    laid = performance.now();
    model = modelOf(gantt, shown.log, shown.assembly, replay.at);
    const layout = lay(model, room, narrowed);
    place(scene, layout, laid, !settled || isStill());
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.round(layout.width * ratio);
    canvas.height = Math.round(layout.height * ratio);
    canvas.style.width = `${layout.width}px`;
    canvas.style.height = `${layout.height}px`;
    canvas.setAttribute('aria-label', model.stations.map((station) => `${station.title}: ${headWords(station)}`).join('; '));
    const alone = model.stations.find((station) => station.id === narrowed);
    scope.hidden = !alone;
    scope.textContent = alone ? `${alone.title} alone. Pick its head again to see the whole Assembly.` : '';
    colors = pageColors();
    replaying.show();
    tell();
  }

  function refresh() {
    layOut();
    wake();
  }

  /** Says what the pointer rests on. */
  function tell() {
    const thing = scene.hovered;
    tip.hidden = !thing;
    if (!thing) return;
    const titles = new Map(model.stations.map((station) => [station.id, station.title]));
    tip.replaceChildren(...tipOf(thing, { narrowed, titles, tasks: tasks() }).map((line, index) => h(index ? 'span' : 'strong', {}, line)));
  }

  /** The cards of every task, whichever station the graph is narrowed to. */
  function tasks() {
    return model.stages.flatMap((stage) => stage.cards).filter((card) => card.type === 'task');
  }

  /** Asks for the next frame, where none is asked for yet. */
  function wake() {
    if (!frame) frame = window.requestAnimationFrame(tick);
  }

  /** Takes the room the page gives the graph now; gives whether it changed. */
  function measure() {
    const height = heightFor(holder);
    if (holder.offsetHeight !== height) holder.style.height = `${height}px`;
    const { clientWidth, clientHeight } = holder;
    if (!clientWidth || (clientWidth === room.width && clientHeight === room.height)) return false;
    room = { width: clientWidth, height: clientHeight };
    return true;
  }

  /** Draws one frame, and asks for the next while anything moves. */
  function tick() {
    frame = 0;
    if (!canvas.isConnected) return;
    const now = performance.now();
    const passed = Math.min(100, now - last);
    last = now;
    const played = replay.playing;
    advance(replay, passed);
    if (measure() || (played && (now - laid > REPLAYED || !replay.playing))) layOut();
    settled = true;
    const moves = step(scene, now) && !isStill();
    const ctx = canvas.getContext('2d');
    if (ctx) {
      const ratio = window.devicePixelRatio || 1;
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      draw(ctx, scene, { colors, time: now, still: isStill(), narrowed });
    }
    if (moves || replay.playing) wake();
  }

  /** @param {MouseEvent} event */
  function under(event) {
    const rect = canvas.getBoundingClientRect();
    return hit(scene, event.clientX - rect.left, event.clientY - rect.top);
  }

  /** The stage or the block a pick of `thing` opens in the timeline. @param {import('./scene.js').Thing | null} thing */
  function opens(thing) {
    if (thing?.kind === 'frame') return thing.stage.id;
    if (thing?.kind !== 'card') return null;
    if (thing.type !== 'crew') return thing.id;
    const own = tasks().find((task) => [...task.agents].some((agent) => thing.agents.has(agent)));
    return own?.id ?? thing.stage.id;
  }

  canvas.addEventListener('mousemove', (event) => {
    const thing = under(event);
    if (thing?.key !== scene.hovered?.key) {
      hover(scene, thing);
      tell();
      canvas.style.cursor = thing?.kind === 'head' || opens(thing) ? 'pointer' : 'default';
      wake();
    }
    if (thing) beside(tip, event);
  });
  canvas.addEventListener('mouseleave', () => {
    hover(scene, null);
    tell();
    wake();
  });
  canvas.addEventListener('click', (event) => {
    const thing = under(event);
    if (thing?.kind === 'head') {
      narrowed = narrowed === thing.station.id ? undefined : thing.station.id;
      refresh();
      return;
    }
    const id = opens(thing);
    if (id) shown?.onPick(id);
  });

  return {
    key,
    panel,
    refresh,
    wake,
    /** Shows `next`, sliding what changed where the graph is on the page already. @param {Shown} next */
    show(next) {
      if (shown?.log !== next.log) gantt = chart(next.log, Date.now());
      shown = next;
      settled = settled && canvas.isConnected;
      Object.assign(replay, spanOf(next.log, next.assembly));
      refresh();
    },
    close() {
      observer?.disconnect();
      window.cancelAnimationFrame(frame);
    },
  };
}
