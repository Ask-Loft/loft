// What an Assembly's graph says in full of the thing the pointer rests on.

import '../../dom.js';

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { when } from '../../../../yard-page/format.js';
import { lay } from '../../../../yard-page/assembly/graph/layout.js';
import { tipOf } from '../../../../yard-page/assembly/graph/tips.js';
import { EXPLORE } from '../../fixtures.js';
import { T } from '../delivered.js';
import { ROOM, busy, graphOf, setGate } from './busy.js';

/**
 * What the graph of `made` says of the first thing `is` finds among all it draws, in full.
 * @param {any} made
 * @param {(thing: any) => boolean} is
 * @param {string} [narrowed]
 */
function tip(made, is, narrowed) {
  const model = graphOf(made);
  const layout = lay(model, ROOM, narrowed);
  const thing = [...layout.items, ...layout.gates, ...layout.heads, ...layout.frames].find(is);
  assert.ok(thing, 'the graph draws it');
  const titles = new Map(model.stations.map((station) => [station.id, station.title]));
  const tasks = model.stages.flatMap((stage) => stage.cards).filter((card) => card.type === 'task');
  return tipOf(thing, { narrowed, titles, tasks });
}

const titled = (/** @type {string} */ title) => (/** @type {any} */ thing) => thing.kind === 'card' && thing.title === title;

test('resting on a task’s card gives its whole title, where it stands, who it is assigned to or else who worked on it, how long it was worked on and its stage', () => {
  const made = busy();
  assert.deepEqual(tip(made, titled('Store the shelf')), [
    'Store the shelf',
    'task · done',
    'Assigned to claude-code / s1 / main',
    `Listed ${when(T('12:02'))}; at work 15 min over 1 execution; done ${when(T('12:20'))}`,
    'Build, at Build',
  ]);
  const fix = tip(made, titled('Import a shelf'));
  assert.equal(fix[1], 'task, a fix · active');
  assert.match(fix[2], /^Assigned to .*Explore/);
  assert.match(fix[3], /at work 4 min over 1 execution$/);
  const { importing } = made.blocks;
  delete importing.version.body.assignee;
  importing.executions = [{ started: T('12:21'), ended: T('12:25'), by: EXPLORE }];
  assert.equal(tip(made, titled('Import a shelf'))[2], 'Worked on by claude-code / s1 / a1 (Explore)');
  delete importing.executions;
  assert.equal(tip(made, titled('Import a shelf'))[2], 'Assigned to no one');
});

test('resting on a dropped task’s card gives the reason the task was dropped', () => {
  const lines = tip(busy(), titled('Sync shelves'));
  assert.equal(lines[1], 'task · dropped');
  assert.ok(lines.includes('Dropped: Another Assembly syncs shelves.'));
  assert.ok(lines.some((line) => line.endsWith('not worked on')));
});

test('resting on a card of subagents gives for each where it stands, how often and how long it ran, and the tasks assigned to it', () => {
  const made = busy();
  assert.deepEqual(tip(made, titled('2 Explore')), [
    '2 Explore subagents',
    'For this stage: 3 runs, 7 min',
    'a1: finished, 2 runs, 5 min; on Import a shelf',
    'a2: finished, 1 run, 2 min',
    'Build, at Build',
  ]);
  const plan = tip(made, titled('Plan plan0000'));
  assert.equal(plan[0], 'Plan subagent');
  assert.match(plan[2], /^plan0000: stopped, 1 run, /);
});

test('resting on the card of a wait gives how long the person was waited on, or is waited on so far', () => {
  const made = busy();
  assert.deepEqual(tip(made, titled('Shelf')), ['Shelf', `Waited on you 10 min, from ${when(T('10:20'))}`, 'Intent, at Intent']);
  assert.match(tip(made, titled('CSV header'))[1], /^Waits on you, for .+ so far$/);
});

test('resting on the card of Loft runs and views gives each command with how often it ran and failed, and the views', () => {
  const made = busy();
  assert.deepEqual(tip(made, titled('3 Loft runs')), ['3 Loft runs', 'loft check: 2 runs, 2 min, 1 failed', 'loft fmt: 1 run, 1 min', 'Build, at Build']);
  assert.deepEqual(tip(made, titled('1 Loft view')).slice(0, 2), ['1 Loft view', 'Views: spec-change']);
});

test('resting on a stage’s title gives the length and the share of each part of its bar', () => {
  const lines = tip(busy(), (thing) => thing.kind === 'frame' && thing.stage.id === 'order');
  assert.equal(lines[0], 'Intent');
  assert.equal(lines[1], `done, from ${when(T('10:00'))} for 30 min, at Intent`);
  assert.deepEqual(lines.slice(2), ['Waits on you: 10 min, 33%', 'Agent work: 20 min, 67%']);
});

test('resting on a station’s head gives each return to it, with the station it came from and the reason', () => {
  const made = busy();
  const head = (/** @type {string} */ id) => (/** @type {any} */ thing) => thing.kind === 'head' && thing.station.id === id;
  const specify = tip(made, head('specify'));
  assert.equal(specify[0], 'Specify');
  assert.match(specify[1], / · 2 cycles$/);
  assert.equal(specify[2], 'Sent back from Build: The spec misses the import.');
  assert.deepEqual(specify.slice(3), ['Subagents: 1 stopped', 'Pick it to see Specify alone']);
  assert.ok(tip(made, head('build')).includes('Sent back from QA: Fix the failing tests.'));
  assert.ok(!tip(made, head('order')).some((line) => line.startsWith('Sent back')));
  assert.equal(tip(made, head('build'), 'build').at(-1), 'Pick it again to see the whole Assembly');
});

test('resting on a passed gate gives who passed it and when, and on another where it stands', () => {
  const made = busy();
  setGate(made, 'plan-approved', 'passed', '12:00');
  setGate(made, 'ship-approved', 'waits on you');
  const gate = (/** @type {string} */ id) => (/** @type {any} */ thing) => thing.kind === 'gate' && thing.gate.id === id;
  assert.deepEqual(tip(made, gate('plan-approved')), ['Gate: plan approved', `passed ${when(T('12:00'))} by Ada Reader`]);
  assert.deepEqual(tip(made, gate('ship-approved')), ['Gate: ship approved', 'waits on you']);
});
