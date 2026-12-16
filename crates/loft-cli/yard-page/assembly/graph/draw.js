// Draws an Assembly's graph on its canvas, as its scene has it at this moment: the heads of the
// stations with the gates and the returns between them, the frames of the stages with the bar of
// where each one's time went, the lines that tie the card the pointer rests on to others, and the
// cards. Each color is one of the page's own, so that the graph reads as the Gantt chart does.

import { length } from '../../format.js';
import { headWords } from './tips.js';
import { BESIDE, LINE } from './layout.js';
import { PARTS } from './model.js';
import { RINGED, gatePoint, isLive } from './scene.js';
import { CREW_STATES } from './subagents.js';
import { clip, wrap } from './text.js';

/**
 * @typedef {import('./scene.js').Scene} Scene
 * @typedef {import('./scene.js').CardNode} CardNode
 * @typedef {import('./scene.js').Box} Box
 * @typedef {CanvasRenderingContext2D} Context
 * @typedef {Record<keyof typeof NAMES, string>} Colors
 * @typedef {{ colors: Colors, time: number, still: boolean, narrowed?: string }} Look
 */

/** The page's custom property each color of the graph is read from. */
const NAMES = {
  ink: '--ink',
  body: '--body',
  muted: '--muted',
  line: '--line',
  rail: '--rail',
  canvas: '--canvas',
  soft: '--surface-2',
  bar: '--bar',
  done: '--done',
  warn: '--wait',
  danger: '--danger',
  font: '--font',
  task: '--series-task',
  fix: '--series-fix',
  loft: '--series-loft',
  wait: '--series-wait',
  work: '--series-work',
  subagent: '--series-subagent',
};

/** The colors and the font of the page in the scheme it is drawn in now. @returns {Colors} */
export function pageColors() {
  const style = window.getComputedStyle(document.documentElement);
  return /** @type {Colors} */ (Object.fromEntries(Object.entries(NAMES).map(([name, property]) => [name, style.getPropertyValue(property).trim()])));
}

/** The least width in which the line beneath a title says anything; the title takes a narrower one. */
const SUB = 64;

/** The color of where a subagent stands. */
const CREW = /** @type {const} */ ({ running: 'subagent', finished: 'done', stopped: 'warn' });

/**
 * The color of a card: that of its kind in the Gantt chart, or of where it stands.
 * @param {import('./model.js').Card} card
 * @param {Colors} colors
 */
export function colorOf({ type, state, fix }, colors) {
  switch (type) {
    case 'crew':
      return state === 'stopped' ? colors.warn : colors.subagent;
    case 'wait':
      return colors.wait;
    case 'loft':
      return state === 'failed' ? colors.danger : colors.loft;
    default:
      if (state === 'done') return colors.done;
      if (state === 'dropped') return colors.muted;
      if (fix) return colors.fix;
      return state === 'active' ? colors.task : colors.body;
  }
}

/** Whether a card is tinted faintly: it waits for its turn, or is over and tells nothing to do. @param {string} state */
function isFaint(state) {
  return state === 'open' || state === 'dropped' || state === 'finished' || state === 'waited';
}

/** How strongly what is live is drawn at `time`, so that it pulses. @param {Look} look */
function pulse(look) {
  return look.still ? 1 : 0.55 + 0.45 * Math.sin(look.time / 260);
}

/**
 * Draws `scene` on `ctx` as `look` has it.
 * @param {Context} ctx
 * @param {Scene} scene
 * @param {Look} look
 */
export function draw(ctx, scene, look) {
  const layout = scene.layout;
  if (!layout) return;
  ctx.clearRect(0, 0, layout.width, layout.height);
  ctx.textBaseline = 'middle';
  for (const { thing, at } of scene.boxes.values()) {
    const rested = scene.hovered?.key === thing.key;
    if (thing.kind === 'head') drawHead(ctx, thing.station, at, look, rested);
    else drawFrame(ctx, thing.stage, at, look, rested);
  }
  for (const gate of layout.gates) drawGate(ctx, scene, gate, look);
  drawReturns(ctx, scene, look);
  drawTies(ctx, scene, look);
  const rested = scene.hovered ? scene.cards.get(scene.hovered.key) : undefined;
  for (const card of scene.cards.values()) {
    if (card !== rested) drawCard(ctx, card, look, scene.tied.size && !scene.tied.has(card.thing.key) ? 0.3 : 1, false);
  }
  // The card the pointer rests on lies over the lines that tie it to the others.
  if (rested) drawCard(ctx, rested, look, 1, true);
}

/**
 * A station's head: its name, where it stands, and the subagents that worked for its stages.
 * @param {Context} ctx
 * @param {import('./model.js').GraphStation} station
 * @param {Box} at
 * @param {Look} look
 * @param {boolean} rested
 */
function drawHead(ctx, station, at, look, rested) {
  const c = look.colors;
  const narrowed = look.narrowed === station.id;
  ctx.fillStyle = narrowed || rested ? c.soft : c.canvas;
  ctx.fillRect(at.x, at.y, at.w, at.h);
  ctx.fillStyle = station.current ? c.bar : station.state === 'done' ? c.ink : c.line;
  ctx.fillRect(at.x, at.y, at.w, 3);
  if (narrowed) {
    ctx.fillStyle = c.ink;
    ctx.fillRect(at.x, at.y + at.h - 2, at.w, 2);
  }
  ctx.font = `600 13px ${c.font}`;
  ctx.fillStyle = station.state === 'not reached' ? c.muted : c.ink;
  ctx.fillText(clip(ctx, station.title, at.w - 12), at.x + 6, at.y + 15);
  ctx.font = `400 11px ${c.font}`;
  const held = station.state === 'waits on you' || station.state === 'paused';
  ctx.fillStyle = held ? c.warn : station.current ? c.bar : c.muted;
  ctx.fillText(clip(ctx, headWords(station), at.w - 12), at.x + 6, at.y + 30);
  drawCrew(ctx, station.crew, at, c);
}

/**
 * The subagents of a station, counted by where they stand: in words where the head has room for
 * them, else by their numbers alone.
 * @param {Context} ctx
 * @param {import('./model.js').GraphStation['crew']} crew
 * @param {Box} at
 * @param {Colors} colors
 */
function drawCrew(ctx, crew, at, colors) {
  const states = CREW_STATES.filter((state) => crew[state]).reverse();
  const words = states.map((state) => `${crew[state]} ${state}`);
  const roomy = words.reduce((all, text) => all + 19 + ctx.measureText(text).width, 6) <= at.w;
  let x = at.x + 6;
  states.forEach((state, index) => {
    const text = roomy ? words[index] : String(crew[state]);
    ctx.fillStyle = colors[CREW[state]];
    ctx.beginPath();
    ctx.arc(x + 4, at.y + 44, 3.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillText(text, x + 11, at.y + 44.5);
    x += 19 + ctx.measureText(text).width;
  });
}

/**
 * A stage's frame: its title, how long it ran and the bar of where its time went, with a line
 * around its cards.
 * @param {Context} ctx
 * @param {import('./model.js').GraphStage} stage
 * @param {Box} at
 * @param {Look} look
 * @param {boolean} rested
 */
function drawFrame(ctx, stage, at, look, rested) {
  const c = look.colors;
  ctx.strokeStyle = rested ? c.body : c.line;
  ctx.lineWidth = 1;
  outline(ctx, { x: at.x + 0.5, y: at.y + 0.5, w: at.w - 1, h: at.h - 1 }, 4);
  ctx.stroke();
  const live = isLive(stage.status);
  ctx.globalAlpha = live ? pulse(look) : 1;
  ctx.fillStyle = live ? c.bar : stage.status === 'done' ? c.done : c.muted;
  ctx.beginPath();
  ctx.arc(at.x + 9, at.y + 11, 3, 0, Math.PI * 2);
  ctx.fill();
  ctx.globalAlpha = 1;
  ctx.font = `500 11px ${c.font}`;
  const took = length(stage.to - stage.from);
  const beside = ctx.measureText(took).width + 8;
  const roomy = at.w > beside + 52;
  ctx.fillStyle = c.ink;
  ctx.fillText(clip(ctx, stage.title, at.w - 22 - (roomy ? beside : 0)), at.x + 16, at.y + 11.5);
  if (roomy) {
    ctx.fillStyle = c.muted;
    ctx.fillText(took, at.x + at.w - beside + 2, at.y + 11.5);
  }
  drawSplit(ctx, stage.split, { x: at.x + 6, y: at.y + 20, w: at.w - 12, h: 4 }, c);
}

/** The bar of where a stage's time went. @param {Context} ctx @param {import('./model.js').GraphStage['split']} split @param {Box} at @param {Colors} colors */
function drawSplit(ctx, split, at, colors) {
  const total = PARTS.reduce((all, [part]) => all + split[part], 0);
  ctx.fillStyle = colors.line;
  ctx.fillRect(at.x, at.y, at.w, at.h);
  let x = at.x;
  for (const [part] of PARTS) {
    if (!split[part]) continue;
    const w = (split[part] / total) * at.w;
    ctx.fillStyle = colors[part];
    ctx.fillRect(x, at.y, w, at.h);
    x += w;
  }
}

/** A gate, as the diamond the line draws: filled once passed, and hollow while not reached. @param {Context} ctx @param {Scene} scene @param {import('./layout.js').GateMark} mark @param {Look} look */
function drawGate(ctx, scene, mark, look) {
  const point = gatePoint(scene, mark);
  if (!point) return;
  const c = look.colors;
  const { state } = mark.gate;
  const reached = state !== 'not reached';
  ctx.beginPath();
  diamond(ctx, point.x, point.y, scene.hovered?.key === mark.key ? 9 : 7);
  ctx.fillStyle = state === 'passed' ? c.ink : reached ? c.warn : c.canvas;
  ctx.strokeStyle = reached ? ctx.fillStyle : c.rail;
  ctx.lineWidth = 2;
  ctx.fill();
  ctx.stroke();
}

/** Each return, as an arc over the heads from the station it left to the one it went to. @param {Context} ctx @param {Scene} scene @param {Look} look */
function drawReturns(ctx, scene, look) {
  const center = (/** @type {string} */ station) => {
    const head = scene.boxes.get(`head:${station}`)?.at;
    return head && head.x + head.w / 2;
  };
  const base = (scene.layout?.top ?? 0) - 2;
  ctx.strokeStyle = look.colors.warn;
  ctx.fillStyle = look.colors.warn;
  ctx.lineWidth = 1.5;
  ctx.font = `500 10.5px ${look.colors.font}`;
  for (const { station } of scene.layout?.heads ?? []) {
    for (const back of station.returns) {
      const from = center(back.from);
      const to = center(back.to);
      if (from === undefined || to === undefined) continue;
      ctx.beginPath();
      ctx.moveTo(from, base);
      ctx.quadraticCurveTo((from + to) / 2, -6, to, base);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(to, base + 1);
      ctx.lineTo(to - 4, base - 7);
      ctx.lineTo(to + 5, base - 5);
      ctx.fill();
      // The words stand on the arc, on ground cleared of it.
      const words = 'sent back';
      const wide = ctx.measureText(words).width;
      const left = (from + to - wide) / 2;
      ctx.fillStyle = look.colors.canvas;
      ctx.fillRect(left - 5, 2, wide + 10, 15);
      ctx.fillStyle = look.colors.warn;
      ctx.fillText(words, left, 9.5);
    }
  }
}

/** The lines from the card the pointer rests on to those tied to it. @param {Context} ctx @param {Scene} scene @param {Look} look */
function drawTies(ctx, scene, look) {
  const from = scene.hovered ? scene.cards.get(scene.hovered.key) : undefined;
  if (!from || !scene.tied.size) return;
  const middle = (/** @type {Box} */ at) => ({ x: at.x + at.w / 2, y: at.y + at.h / 2 });
  const a = middle(from.at);
  ctx.globalAlpha = 0.8;
  ctx.strokeStyle = look.colors.subagent;
  ctx.lineWidth = 1.5;
  for (const key of scene.tied) {
    const card = scene.cards.get(key);
    if (!card) continue;
    const b = middle(card.at);
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.bezierCurveTo((a.x + b.x) / 2, a.y, (a.x + b.x) / 2, b.y, b.x, b.y);
    ctx.stroke();
  }
  ctx.globalAlpha = 1;
}

/**
 * A card, tinted by its color: the mark of its kind, its title and, where a line is left, who did
 * it or how long it took; or where it has no line of text, the shape of its kind alone.
 * @param {Context} ctx
 * @param {CardNode} card
 * @param {Look} look
 * @param {number} emphasis
 * @param {boolean} rested
 */
function drawCard(ctx, card, look, emphasis, rested) {
  const { thing } = card;
  const color = colorOf(thing, look.colors);
  const w = card.at.w * card.scale;
  const h = card.at.h * card.scale;
  const at = { x: card.at.x + (card.at.w - w) / 2, y: card.at.y + (card.at.h - h) / 2, w, h };
  const alpha = Math.max(0, card.alpha) * emphasis;
  const live = isLive(thing.state) ? pulse(look) : 1;
  ctx.fillStyle = color;
  ctx.strokeStyle = color;
  drawRing(ctx, card, look, alpha);
  if (!thing.lines) {
    ctx.globalAlpha = alpha * live;
    ctx.lineWidth = rested ? 2.5 : 1.5;
    shape(ctx, thing, at.x + w / 2, at.y + h / 2, Math.min(w, h) / 2);
    ctx.globalAlpha = 1;
    return;
  }
  ctx.globalAlpha = alpha;
  outline(ctx, at, thing.type === 'crew' ? 7 : 3);
  ctx.fillStyle = look.colors.canvas;
  ctx.fill();
  ctx.globalAlpha = alpha * (isFaint(thing.state) ? 0.05 : 0.15);
  ctx.fillStyle = color;
  ctx.fill();
  ctx.globalAlpha = alpha * (rested ? 1 : live);
  ctx.lineWidth = rested ? 2 : 1;
  ctx.stroke();
  ctx.globalAlpha = alpha;
  drawWords(ctx, thing, at, look, color);
  ctx.globalAlpha = 1;
}

/** A card's mark, its title and the line beneath it, where each fits. @param {Context} ctx @param {CardNode['thing']} thing @param {Box} at @param {Look} look @param {string} color */
function drawWords(ctx, thing, at, look, color) {
  const width = at.w - BESIDE;
  ctx.font = `400 11px ${look.colors.font}`;
  const sub = thing.lines > 1 && width >= SUB ? clip(ctx, thing.sub, width) : '';
  const title = wrap(ctx, thing.title ?? '', width, thing.lines - (sub ? 1 : 0));
  const words = sub ? [...title, sub] : title;
  const first = at.y + (at.h - (words.length - 1) * LINE) / 2;
  ctx.fillStyle = color;
  shape(ctx, thing, at.x + 10, words.length ? first : at.y + at.h / 2, 3.5);
  const beneath = thing.subagent ? look.colors.subagent : look.colors.muted;
  words.forEach((line, index) => {
    ctx.fillStyle = sub && index === words.length - 1 ? beneath : thing.state === 'open' || thing.state === 'dropped' ? look.colors.body : look.colors.ink;
    ctx.fillText(line, at.x + 18, first + index * LINE + 0.5);
  });
}

/**
 * The shape of a card's kind around `x` and `y`, hollow where the work has not started: a square
 * for a task, a circle for subagents, two bars for a wait and a diamond for Loft.
 * @param {Context} ctx
 * @param {CardNode['thing']} thing
 * @param {number} x
 * @param {number} y
 * @param {number} r
 */
function shape(ctx, thing, x, y, r) {
  ctx.beginPath();
  if (thing.type === 'crew') ctx.arc(x, y, r, 0, Math.PI * 2);
  else if (thing.type === 'loft') diamond(ctx, x, y, r * 1.2);
  else if (thing.type === 'wait') {
    ctx.rect(x - r, y - r, r * 0.65, r * 2);
    ctx.rect(x + r * 0.35, y - r, r * 0.65, r * 2);
  } else ctx.rect(x - r, y - r, r * 2, r * 2);
  if (thing.state === 'open' || thing.state === 'dropped') ctx.stroke();
  else ctx.fill();
}

/** The ring that grows from a card new or changed, and fades. @param {Context} ctx @param {CardNode} card @param {Look} look @param {number} alpha */
function drawRing(ctx, card, look, alpha) {
  const grown = (look.time - card.ringed) / RINGED;
  if (look.still || grown < 0 || grown > 1) return;
  const { x, y, w, h } = card.at;
  ctx.globalAlpha = alpha * (1 - grown) * 0.7;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.arc(x + w / 2, y + h / 2, Math.min(w, h) / 2 + 2 + grown * 14, 0, Math.PI * 2);
  ctx.stroke();
}

/** A path around `at` with its corners rounded. @param {Context} ctx @param {Box} at @param {number} radius */
function outline(ctx, at, radius) {
  ctx.beginPath();
  ctx.roundRect(at.x, at.y, Math.max(0, at.w), Math.max(0, at.h), radius);
}

/** @param {Context} ctx @param {number} x @param {number} y @param {number} r */
function diamond(ctx, x, y, r) {
  ctx.moveTo(x, y - r);
  ctx.lineTo(x + r, y);
  ctx.lineTo(x, y + r);
  ctx.lineTo(x - r, y);
  ctx.closePath();
}
