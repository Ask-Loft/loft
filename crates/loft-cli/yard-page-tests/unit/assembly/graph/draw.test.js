// How an Assembly's graph is drawn: its heads, gates and returns, the bar of each stage, the color
// of each card, the lines that tie a card to those of its subagents, and how a change moves what
// is on the canvas already.

import '../../dom.js';

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { colorOf, draw } from '../../../../yard-page/assembly/graph/draw.js';
import { lay } from '../../../../yard-page/assembly/graph/layout.js';
import { RINGED, emptyScene, gatePoint, hover, place, step } from '../../../../yard-page/assembly/graph/scene.js';
import { ROOM, busy, drawnOn, graphOf, recorder, setGate, stageOf, stopAt, wordsOn } from './busy.js';

/** Each color by its own name, so that what is drawn tells which it took. @type {any} */
const COLORS = Object.fromEntries(
  ['ink', 'body', 'muted', 'line', 'rail', 'canvas', 'soft', 'bar', 'done', 'warn', 'danger', 'font', 'task', 'fix', 'loft', 'wait', 'work', 'subagent'].map((name) => [name, name]),
);

/** The scene of the graph of `made`, laid out at once. */
function sceneOf(made) {
  const scene = emptyScene();
  place(scene, lay(graphOf(made), ROOM), 0, true);
  return scene;
}

/** What drawing `scene` at `time` calls. */
function drawn(scene, time = 0, still = false) {
  const ctx = recorder();
  draw(ctx, scene, { colors: COLORS, time, still });
  return ctx;
}

/** The thing of `scene` titled `title`, with where it is drawn. */
function card(scene, title) {
  const found = [...scene.cards.values()].find((each) => each.thing.title === title);
  assert.ok(found, title);
  return found;
}

test('each column of the graph is headed by its station’s name, where it stands as the line says it, and its cycles where it took more than one', () => {
  const words = wordsOn(drawn(sceneOf(stopAt(busy(), 'build', 'c5', 'waits on you'))));
  for (const [title, state] of [['Intent', 'done in 30 min'], ['Build', 'waits on you · 2 cycles'], ['QA', 'not reached']]) {
    assert.equal(words[words.indexOf(title) + 1], state, title);
  }
  const specify = words[words.indexOf('Specify') + 1];
  assert.match(specify, /^done in .*(2 cycles|…)$/);
});

test('each column’s head counts its subagents by where they stand, in words where it has room for them', () => {
  const words = wordsOn(drawn(sceneOf(busy())));
  assert.ok(words.includes('2 finished') && words.includes('1 running') && words.includes('1 stopped'), words.join(' | '));
  const made = busy();
  const narrow = emptyScene();
  place(narrow, lay(graphOf(made), { width: 420, height: 560 }), 0, true);
  const numbers = wordsOn(drawn(narrow));
  assert.ok(!numbers.includes('2 finished') && numbers.includes('2'), 'and by their number alone where it has none');
});

test('each gate of the graph is drawn between its columns, filled in ink once passed, in the color of a wait while it waits on the person, and hollow while not reached', () => {
  const made = busy();
  setGate(made, 'intent-agreed', 'passed', '10:30');
  setGate(made, 'spec-approved', 'waits on you');
  setGate(made, 'ship-approved', 'not reached');
  const scene = sceneOf(made);
  const heads = new Map([...scene.boxes.values()].filter(({ thing }) => thing.kind === 'head').map(({ thing, at }) => [/** @type {any} */ (thing).station.id, at]));
  const fills = drawnOn(drawn(scene)).filter((call) => call.name === 'fill' || call.name === 'moveTo');
  for (const [id, left, right, fill] of [['intent-agreed', 'order', 'specify', 'ink'], ['spec-approved', 'specify', 'build', 'warn'], ['ship-approved', 'qa', 'ship', 'canvas']]) {
    const mark = scene.layout?.gates.find((each) => each.gate.id === id);
    const point = mark && gatePoint(scene, mark);
    const before = heads.get(left);
    const after = heads.get(right);
    assert.ok(point && before && after && point.x > before.x + before.w && point.x < after.x, `${id} lies between ${left} and ${right}`);
    const from = fills.findIndex((call) => call.name === 'moveTo' && call.args[0] === point.x);
    assert.equal(fills.slice(from).find((call) => call.name === 'fill')?.fillStyle, fill, id);
  }
});

test('each return is drawn as an arc over the heads, from the column of the station it left to that of the station it went to', () => {
  const scene = sceneOf(busy());
  const calls = drawnOn(drawn(scene));
  const center = (/** @type {string} */ id) => {
    const at = scene.boxes.get(`head:${id}`)?.at;
    return at && at.x + at.w / 2;
  };
  const arcs = calls.flatMap((call, index) => (call.name === 'quadraticCurveTo' ? [[calls[index - 1].args[0], call.args[2]]] : []));
  assert.deepEqual(arcs, [
    [center('build'), center('specify')],
    [center('qa'), center('build')],
  ]);
  // Its words stand on ground cleared of the arc, which would else strike them through.
  const words = calls.flatMap((call, index) => (call.name === 'fillText' && call.args[0] === 'sent back' ? [[call, calls[index - 1]]] : []));
  assert.equal(words.length, 2);
  for (const [text, ground] of words) {
    const [x, y, w, h] = ground.args;
    assert.deepEqual([ground.name, ground.fillStyle], ['fillRect', 'canvas']);
    assert.ok(x < text.args[1] && x + w > text.args[1] + 'sent back'.length * 6 && y < text.args[2] && y + h > text.args[2]);
  }
});

test('a card of two lines gives both to its title where it is too narrow to say who worked on it', () => {
  const made = busy();
  const model = graphOf(made);
  const build = stageOf(model, 'build');
  build.cards = [{ ...build.cards[0], title: 'Store the shelf', sub: 'main agent · 15 min' }];
  const layout = lay(model, ROOM);
  const words = (/** @type {number} */ w) => {
    const scene = emptyScene();
    place(scene, { ...layout, items: layout.items.filter((item) => item.station.id === 'build').map((item) => ({ ...item, w, lines: 2 })) }, 0, true);
    return wordsOn(drawn(scene)).slice(-2);
  };
  assert.deepEqual(words(200), ['Store the shelf', 'main agent · 15 min']);
  assert.deepEqual(words(76), ['Store the', 'shelf']);
});

test('a task’s card draws the name of a subagent in the subagents’ color, and that of the main agent muted', () => {
  const made = busy();
  const model = graphOf(made);
  const layout = lay(model, ROOM);
  const scene = emptyScene();
  const tasks = layout.items.filter((item) => item.station.id === 'build' && item.type === 'task');
  place(scene, { ...layout, items: tasks.map((item) => ({ ...item, w: 200, lines: 2 })) }, 0, true);
  const words = drawnOn(drawn(scene)).filter((call) => call.name === 'fillText');
  const color = (/** @type {RegExp} */ name) => words.find((call) => name.test(call.args[0]))?.fillStyle;
  assert.equal(color(/^↳ Explore a1/), 'subagent');
  assert.equal(color(/^main agent/), 'muted');
});

test('a stage of the graph is drawn with its title, how long it ran and a bar of each part of its time, as wide as its share', () => {
  const scene = sceneOf(busy());
  const ctx = drawn(scene);
  const words = wordsOn(ctx);
  assert.equal(words[words.lastIndexOf('Intent') + 1], '30 min');
  const frame = [...scene.boxes.values()].find(({ thing }) => thing.kind === 'frame' && thing.stage.id === 'order');
  assert.ok(frame);
  const bars = drawnOn(ctx).filter((call) => call.name === 'fillRect' && call.args[1] === frame.at.y + 20 && call.args[0] >= frame.at.x && call.args[0] < frame.at.x + frame.at.w);
  const [whole, ...parts] = bars.map((call) => [call.fillStyle, call.args[2]]);
  assert.deepEqual(parts.map(([fill, w]) => [fill, Math.round((w / whole[1]) * 100)]), [['wait', 33], ['work', 67]]);
});

test('a card takes the Gantt chart’s color of its kind or the color of where it stands, a fix apart until it is done', () => {
  const color = (/** @type {string} */ type, /** @type {string} */ state, fix = false) => colorOf(/** @type {any} */ ({ type, state, fix }), COLORS);
  assert.deepEqual([color('task', 'active'), color('task', 'done'), color('task', 'open'), color('task', 'dropped')], ['task', 'done', 'body', 'muted']);
  assert.deepEqual([color('task', 'active', true), color('task', 'open', true), color('task', 'done', true)], ['fix', 'fix', 'done']);
  assert.deepEqual([color('crew', 'running'), color('crew', 'finished'), color('crew', 'stopped')], ['subagent', 'subagent', 'warn']);
  assert.deepEqual([color('wait', 'waiting'), color('wait', 'waited'), color('loft', 'ran'), color('loft', 'failed')], ['wait', 'wait', 'loft', 'danger']);
});

test('a card that shows text draws its title, and one that has no room for a line draws the shape of its kind alone', () => {
  const made = busy();
  assert.ok(wordsOn(drawn(sceneOf(made))).some((word) => word.startsWith('Store')));
  const scene = emptyScene();
  const model = graphOf(made);
  const build = stageOf(model, 'build');
  build.cards = Array.from({ length: 400 }, (_, index) => ({ ...build.cards[0], key: `t${index}` }));
  place(scene, lay(model, ROOM), 0, true);
  const ctx = drawn(scene);
  assert.ok(!wordsOn(ctx).some((word) => word.startsWith('Store')));
  assert.ok(drawnOn(ctx).filter((call) => call.name === 'rect').length >= 400, 'a square for each task');
});

test('while the pointer rests on a card a subagent worked on, lines join it to the other cards of that subagent and the rest fade', () => {
  const scene = sceneOf(busy());
  const task = card(scene, 'Import a shelf');
  const crew = card(scene, '2 Explore');
  assert.equal(drawnOn(drawn(scene)).filter((call) => call.name === 'bezierCurveTo').length, 0);
  for (const [rested, tied] of [[task, crew], [crew, task]]) {
    hover(scene, rested.thing);
    assert.deepEqual([...scene.tied], [tied.thing.key]);
    const calls = drawnOn(drawn(scene));
    const line = calls.find((call) => call.name === 'bezierCurveTo');
    assert.deepEqual(line?.args.slice(4), [tied.at.x + tied.at.w / 2, tied.at.y + tied.at.h / 2]);
    const strength = (/** @type {any} */ of) => calls.find((call) => call.name === 'roundRect' && call.args[0] === of.at.x && call.args[1] === of.at.y)?.globalAlpha;
    assert.deepEqual([strength(tied), strength(card(scene, 'Store the shelf'))], [1, 0.3]);
  }
  hover(scene, card(scene, 'Store the shelf').thing);
  assert.equal(scene.tied.size, 0, 'a card no subagent worked on ties to none');
});

test('a card that a change moves or resizes slides to its new place and size', () => {
  const scene = sceneOf(busy());
  const store = card(scene, 'Store the shelf');
  const was = { ...store.at };
  const layout = lay(graphOf(busy()), { width: 1400, height: 300 });
  // The keys of a fixture differ from one to the next; the change is of the same cards.
  const items = layout.items.map((item) => ({ ...item, key: card(scene, item.title).thing.key }));
  place(scene, { ...layout, items }, 100, false);
  const to = items.find((item) => item.title === 'Store the shelf');
  assert.ok(to && to.x !== was.x && to.w !== was.w);
  assert.deepEqual(store.at, was, 'it starts from where it was');
  assert.equal(step(scene, 116), true);
  assert.ok(store.at.x > Math.min(was.x, to.x) && store.at.x < Math.max(was.x, to.x), 'it is on its way');
  for (let frame = 0; frame < 120; frame += 1) step(scene, 132 + frame * 16);
  assert.deepEqual(store.at, { x: to.x, y: to.y, w: to.w, h: to.h }, 'and it gets there');
});

test('a card that a change adds, or whose state it changes, is ringed for a moment, and no other', () => {
  const made = busy();
  const scene = emptyScene();
  const model = graphOf(made);
  const build = stageOf(model, 'build');
  const [store, importing, sync] = build.cards;
  build.cards = [store, importing];
  place(scene, lay(model, ROOM), 0, true);
  build.cards = [store, { ...importing, state: 'done' }, sync];
  place(scene, lay(model, ROOM), 1000, false);
  const ringed = (/** @type {number} */ time) => [...scene.cards.values()].filter((each) => time - each.ringed < RINGED).map((each) => each.thing.title);
  assert.deepEqual(ringed(1000), ['Import a shelf', 'Sync shelves']);
  assert.deepEqual(ringed(1000 + RINGED), []);
  // A ring is drawn around the card: an arc wider than any shape a card holds.
  step(scene, 1016);
  const rings = (/** @type {any} */ ctx) => drawnOn(ctx).filter((call) => call.name === 'arc' && call.args[2] > 7).length;
  assert.equal(rings(drawn(scene, 1400)), 2);
  assert.equal(rings(drawn(scene, 1400, true)), 0, 'nor is one drawn where the browser asks for reduced motion');
});

test('a card that is gone fades and then leaves the graph', () => {
  const made = busy();
  const scene = emptyScene();
  const model = graphOf(made);
  const build = stageOf(model, 'build');
  place(scene, lay(model, ROOM), 0, true);
  const [store] = build.cards;
  build.cards = build.cards.slice(1);
  place(scene, lay(model, ROOM), 1000, false);
  step(scene, 1016);
  const gone = scene.cards.get(store.key);
  assert.ok(gone && gone.alpha < 1);
  for (let frame = 0; frame < 30; frame += 1) step(scene, 1032 + frame * 16);
  assert.ok(!scene.cards.has(store.key));
});
