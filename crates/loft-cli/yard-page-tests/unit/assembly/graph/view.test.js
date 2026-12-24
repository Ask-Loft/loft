// An Assembly's graph on the page: its tab among the views of an Assembly, what stands around it,
// what a pick in it opens, how it is narrowed to a station and replayed, its key, and when it
// draws.

import { forget, root } from '../../dom.js';

import assert from 'node:assert/strict';
import { afterEach, beforeEach, test } from 'node:test';

import * as kept from '../../../../yard-page/drawing/kept.js';
import * as prefs from '../../../../yard-page/prefs.js';
import { logHead, logView } from '../../../../yard-page/activity/log.js';
import { assemblyView } from '../../../../yard-page/assembly/record.js';
import { GATE, lay } from '../../../../yard-page/assembly/graph/layout.js';
import { when } from '../../../../yard-page/format.js';
import { T, drawing } from '../delivered.js';
import { log, stage } from '../../fixtures.js';
import { ROOM, busy, drawnOn, frames, graphOf, recorder, stopAt, wordsOn } from './busy.js';

/** @type {ReturnType<typeof frames>} */ let shown;
/** @type {any} */ let ctx;
let isReduced = false;

globalThis.matchMedia = /** @type {any} */ ((/** @type {string} */ query) => ({ matches: query.includes('reduced-motion') && isReduced, addEventListener() {} }));

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'graph');
  prefs.set('graph-key', null);
  isReduced = false;
  shown = frames();
  ctx = recorder();
  /** @type {any} */ (document.createElement('canvas').constructor).prototype.getContext = () => ctx;
});

// The graph draws on while something in it moves and it is on the page.
afterEach(() => void root());

/** The page with `made` on it, what was picked in it and the stations asked for. */
function page(made) {
  /** @type {[string, object][]} */
  const picks = [];
  const { context, asked } = drawing({ onPick: (/** @type {string} */ id, /** @type {object} */ at) => picks.push([id, at]) });
  const at = root();
  const show = () => at.replaceChildren(assemblyView(made.log, made.assembly, context));
  show();
  shown.run();
  return { at, show, picks, asked, model: graphOf(made), part: (/** @type {string} */ selector) => /** @type {HTMLElement} */ (at.querySelector(selector)) };
}

/** The middle of the first thing `is` finds in the graph of `model`, narrowed to `station` where one is given. */
function middle(model, is, station) {
  const layout = lay(model, ROOM, station);
  const thing = [...layout.items, ...layout.heads, ...layout.frames].find(is);
  assert.ok(thing, 'the graph draws it');
  return { x: thing.x + thing.w / 2, y: thing.y + (thing.kind === 'frame' ? 10 : thing.h / 2) };
}

const card = (/** @type {string} */ title) => (/** @type {any} */ thing) => thing.title === title && thing.kind === 'card';
const title = (/** @type {string} */ id) => (/** @type {any} */ thing) => thing.kind === 'frame' && thing.stage.id === id;
const head = (/** @type {string} */ id) => (/** @type {any} */ thing) => thing.kind === 'head' && thing.station.id === id;

/** Moves the pointer over the graph, or clicks, at `point`. */
function point(drawn, type, { x, y }) {
  drawn.part('canvas').dispatchEvent(new MouseEvent(type, { clientX: x, clientY: y, bubbles: true }));
}

test('the head of an Assembly holds the tab Graph between Timeline and Gantt chart, and that of a plain Yard Log holds none', () => {
  const { context } = drawing();
  const tabs = (/** @type {any} */ of, /** @type {boolean} */ isAssembly) => {
    const at = root();
    for (const part of [logHead(of, { ...context, isAssembly })].flat(3)) if (part instanceof Node) at.append(part);
    assert.ok([...at.querySelectorAll('.view-tabs .view-tab')].every((tab) => tab.querySelector('svg')), 'each tab has its icon');
    return [...at.querySelectorAll('.view-tabs .view-tab')].map((tab) => [tab.textContent, tab.getAttribute('aria-current')]);
  };
  assert.deepEqual(tabs(busy().log, true), [['Timeline', null], ['Graph', 'page'], ['Gantt chart', null], ['Tokens', null], ['Consultation', null]]);
  // A browser where the person chose the graph last shows a plain Yard Log's timeline.
  const plain = log([stage('s', 'S', 'active', [])]);
  assert.deepEqual(tabs(plain, false), [['Timeline', 'page'], ['Gantt chart', null], ['Tokens', null], ['Consultation', null]]);
  assert.ok(logView(plain, context).querySelector('.timeline'));
});

test('with the graph chosen, an Assembly’s view draws no line, station record, intent or spec diff beneath its head', () => {
  const drawn = page(busy());
  assert.ok(drawn.part('.graph-panel canvas'));
  for (const part of ['.assembly-line', '.station-record', '.document.intent', '.document.spec-diff', '.gantt', '.timeline']) assert.ok(!drawn.part(part), part);
  assert.ok(wordsOn(ctx).includes('Specify'), 'and the graph is drawn');
});

test('the graph gives a screen reader each station’s name and where it stands', () => {
  const canvas = page(stopAt(busy(), 'build', 'c5', 'waits on you')).part('canvas');
  assert.equal(canvas.getAttribute('role'), 'img');
  assert.match(canvas.getAttribute('aria-label') ?? '', /^Intent: done in 30 min; Specify: done in .+ · 2 cycles; Build: waits on you · 2 cycles; QA: not reached; Ship: not reached$/);
});

test('resting the pointer on the graph says beside it what it rests on, and nothing once it leaves', () => {
  const drawn = page(busy());
  const tip = drawn.part('.graph-tip');
  assert.equal(tip.hidden, true);
  point(drawn, 'mousemove', middle(drawn.model, card('Sync shelves')));
  assert.equal(tip.hidden, false);
  assert.equal(tip.querySelector('strong')?.textContent, 'Sync shelves');
  assert.ok(tip.textContent?.includes('Dropped: Another Assembly syncs shelves.'));
  const order = lay(drawn.model, ROOM).heads[0];
  point(drawn, 'mousemove', { x: order.x + order.w + GATE / 2, y: order.y + 2 });
  assert.equal(tip.querySelector('strong')?.textContent, 'Gate: intent agreed');
  point(drawn, 'mouseleave', { x: 0, y: 0 });
  assert.equal(tip.hidden, true);
});

test('picking a task’s card or the card of a wait opens the timeline at the task or at the block that was sent, in the cycle it lies in', () => {
  const made = busy();
  const drawn = page(made);
  point(drawn, 'click', middle(drawn.model, card('Store the shelf')));
  point(drawn, 'click', middle(drawn.model, card('Shelf')));
  assert.deepEqual(drawn.picks, [
    [made.blocks.store.id, { station: 'build', cycle: 'c5' }],
    [made.blocks.intent.id, { station: 'order', cycle: 'c1' }],
  ]);
});

test('picking a card of subagents opens the timeline at the first task assigned to one of them, or at their stage where none is', () => {
  const made = busy();
  const drawn = page(made);
  point(drawn, 'click', middle(drawn.model, card('2 Explore')));
  point(drawn, 'click', middle(drawn.model, card('Plan plan0000')));
  assert.deepEqual(drawn.picks, [
    [made.blocks.importing.id, { station: 'build', cycle: 'c5' }],
    [made.stages.specify.id, { station: 'specify' }],
  ]);
});

test('picking a stage’s title or its card of Loft runs and views opens the timeline at the stage', () => {
  const made = busy();
  const drawn = page(made);
  point(drawn, 'click', middle(drawn.model, title('qa')));
  point(drawn, 'click', middle(drawn.model, card('3 Loft runs')));
  assert.deepEqual(drawn.picks, [
    [made.stages.check.id, { station: 'qa' }],
    [made.stages.build.id, { station: 'build' }],
  ]);
});

test('picking a station’s head narrows the graph to that station, named above it, and picking it again draws every station', () => {
  const drawn = page(busy());
  const scope = drawn.part('.graph-scope');
  assert.equal(scope.hidden, true);
  point(drawn, 'click', middle(drawn.model, head('build')));
  shown.run();
  assert.equal(scope.hidden, false);
  assert.match(scope.textContent ?? '', /^Build alone\./);
  let words = wordsOn(ctx);
  assert.ok(words.includes('Build') && !words.includes('Intent') && !words.includes('Ship'), words.join(' | '));
  assert.ok(!words.includes('sent back'), 'a return reaches a column that is not drawn');
  point(drawn, 'click', middle(drawn.model, head('build'), 'build'));
  shown.run();
  assert.equal(scope.hidden, true);
  words = wordsOn(ctx);
  assert.ok(words.includes('Intent') && words.includes('Ship'));
});

test('narrowing the graph leaves the station whose record the timeline shows as it was', () => {
  const drawn = page(busy());
  point(drawn, 'click', middle(drawn.model, head('order')));
  assert.deepEqual([drawn.asked.stations, drawn.picks], [[], []]);
  prefs.set('view', 'timeline');
  drawn.show();
  assert.match(drawn.part('.station-record-title').textContent ?? '', /Ship/);
});

test('the graph stays the one on the page as Yard Log changes, narrowed as it was', () => {
  const made = busy();
  const drawn = page(made);
  const panel = drawn.part('.graph-panel');
  point(drawn, 'click', middle(drawn.model, head('build')));
  made.log = { ...made.log };
  drawn.show();
  assert.ok(drawn.part('.graph-panel') === panel);
  assert.equal(drawn.part('.graph-scope').hidden, false);
  const other = page(busy());
  assert.ok(other.part('.graph-panel') !== panel, 'and another Assembly has its own');
  assert.equal(other.part('.graph-scope').hidden, true);
});

/** `made` with nothing left at work: no wait open and no subagent running. */
function quiet(made) {
  made.log.sent.pop();
  made.log.activity.pop();
  made.blocks.importing.version.body.state = 'done';
  return made;
}

test('the page stops drawing the graph once nothing in it moves, until it changes again', () => {
  const made = quiet(busy());
  const drawn = page(made);
  assert.ok(shown.run(500) < 100, 'the frames stop');
  assert.equal(shown.isAsked(), false);
  made.blocks.importing.version.body.state = 'dropped';
  made.log = { ...made.log };
  drawn.show();
  const ran = shown.run(500);
  assert.ok(ran > 40 && ran < 500, `a change is drawn over its ring and no longer: ${ran} frames`);
  const live = page(busy());
  assert.equal(shown.run(500), 500, 'a wait pulses as long as it lasts');
  live.at.replaceChildren();
  assert.equal(shown.run(5), 1, 'and nothing is drawn once the graph is off the page');
});

test('in a browser that asks for reduced motion, a change is drawn at once and nothing pulses', () => {
  isReduced = true;
  const made = busy();
  const drawn = page(made);
  assert.equal(shown.run(500), 0, 'one frame draws it');
  made.log = { ...made.log, sent: [] };
  drawn.show();
  assert.equal(shown.run(500), 1);
  const faded = drawnOn(ctx).filter((call) => call.name === 'stroke' && call.globalAlpha !== 1);
  assert.deepEqual(faded, [], 'every card is drawn at its full strength');
  assert.ok(!wordsOn(ctx).some((word) => word.startsWith('CSV')), 'and what is gone is gone');
});

/** The replay's parts on the page. */
function replay(drawn) {
  const range = /** @type {HTMLInputElement} */ (drawn.part('.graph-range'));
  return {
    play: drawn.part('.graph-play'),
    live: /** @type {HTMLButtonElement} */ (drawn.part('.graph-live')),
    time: () => drawn.part('.graph-time').textContent,
    range,
    move(value) {
      range.value = String(value);
      range.dispatchEvent(new Event('input'));
    },
  };
}

test('moving the replay draws the Assembly as it stood at that time, pauses there and gives the date and time drawn, and Live draws it as it stands', () => {
  const drawn = page(quiet(busy()));
  const bar = replay(drawn);
  assert.deepEqual([bar.time(), bar.play.textContent, bar.live.disabled, bar.range.value], ['Live', 'Replay', true, '1000']);
  bar.play.click();
  // A third of the way from 10:00 to 14:30.
  bar.move(333);
  shown.run(200);
  assert.equal(bar.time(), when(new Date(Date.parse(T('10:00')) + (270 * 60_000 * 333) / 1000).toISOString()));
  assert.deepEqual([bar.play.textContent, bar.live.disabled], ['Play', false]);
  const words = wordsOn(ctx);
  assert.ok(words.includes('not reached') && !words.some((word) => word.startsWith('Store')), words.join(' | '));
  bar.live.click();
  shown.run(200);
  assert.deepEqual([bar.time(), bar.play.textContent, bar.live.disabled], ['Live', 'Replay', true]);
  assert.ok(wordsOn(ctx).some((word) => word.startsWith('Store')));
});

test('a replay plays the whole Assembly in 45 seconds, and goes on from where the person paused it', () => {
  const drawn = page(quiet(busy()));
  const bar = replay(drawn);
  bar.play.click();
  assert.equal(bar.play.textContent, 'Pause');
  assert.equal(bar.range.value, '0');
  shown.run(150, 100);
  const third = Number(bar.range.value);
  assert.ok(Math.abs(third - 1000 / 3) < 10, `15 seconds play a third of it: ${third}`);
  bar.play.click();
  assert.equal(bar.play.textContent, 'Play');
  const paused = bar.range.value;
  shown.run(100, 100);
  assert.equal(bar.range.value, paused, 'it stands while paused');
  bar.play.click();
  shown.run(1, 100);
  assert.ok(Number(bar.range.value) >= Number(paused), 'and goes on from there');
  const left = shown.run(1000, 100);
  assert.ok(left > 290, `the rest takes the other 30 seconds: ${left} frames`);
  assert.deepEqual([bar.time(), bar.play.textContent], ['Live', 'Replay'], 'its end is the Assembly as it stands');
});

test('the key to the graph is folded until the person opens it, and stays as they left it in this browser', () => {
  let drawn = page(busy());
  const button = drawn.part('.graph-key-toggle');
  assert.deepEqual([drawn.part('.graph-key').hidden, button.getAttribute('aria-expanded')], [true, 'false']);
  button.click();
  assert.deepEqual([drawn.part('.graph-key').hidden, button.getAttribute('aria-expanded')], [false, 'true']);
  drawn = page(busy());
  assert.equal(drawn.part('.graph-key').hidden, false, 'another Assembly’s graph opens with it');
  const words = [...drawn.at.querySelectorAll('.graph-mark')].map((mark) => mark.textContent);
  for (const named of ['task', 'subagents', 'wait on you', 'a fix', 'dropped', 'failed', 'Loft runs', 'Agent work']) assert.ok(words.includes(named), named);
  drawn.part('.graph-key-toggle').click();
  assert.equal(page(busy()).part('.graph-key').hidden, true);
});
