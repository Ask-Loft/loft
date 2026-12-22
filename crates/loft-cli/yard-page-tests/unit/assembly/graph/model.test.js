// What an Assembly's graph shows: the stages of each station with a card for each thing worked on
// in them, the subagents counted at each station, and all of it as it stood at a time replayed.

import '../../dom.js';

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { chart } from '../../../../yard-page/activity/lanes.js';
import { spanOf } from '../../../../yard-page/assembly/graph/model.js';
import { EXPLORE, MAIN } from '../../fixtures.js';
import { T } from '../delivered.js';
import { at, busy, cardsOf, graphOf, setGate, stageOf } from './busy.js';

/** The station `id` of the graph `model`. */
const station = (model, id) => model.stations.find((each) => each.id === id);

test('a stage of the graph holds a card for each of its tasks, with where the task stands and whether it is a fix', () => {
  const tasks = cardsOf(graphOf(busy()), 'build', 'task');
  assert.deepEqual(
    tasks.map((card) => [card.title, card.state, card.fix]),
    [
      ['Store the shelf', 'done', false],
      ['Import a shelf', 'active', true],
      ['Sync shelves', 'dropped', false],
    ],
  );
});

test('a task’s card names its assignee, or else the agent that last made the task active, and says where that is a subagent', () => {
  const made = busy();
  const { importing } = made.blocks;
  delete importing.version.body.assignee;
  importing.executions = [
    { started: T('12:21'), ended: T('12:23'), by: MAIN },
    { started: T('12:24'), ended: T('12:26'), by: { ...EXPLORE, agent: 'a1234567890' } },
  ];
  const named = (time) => cardsOf(graphOf(made, time), 'build', 'task').map((card) => [card.title, card.sub, card.subagent]);
  assert.deepEqual(named(), [
    ['Store the shelf', 'main agent · 15 min', false],
    ['Import a shelf', '↳ Explore a1234567 · 4 min', true],
    ['Sync shelves', '', false],
  ]);
  assert.deepEqual(named(at('12:23'))[1], ['Import a shelf', 'main agent · 2 min', false], 'before the subagent took it over');
  const [task] = cardsOf(graphOf(made), 'build', 'task').filter((card) => card.title === 'Import a shelf');
  assert.equal(task.agents.size, 1, 'the card ties to the subagent that worked on it');
});

test('a stage of the graph holds one card for each type of subagent that worked for it, which names the one it stands for or gives the number of them', () => {
  const model = graphOf(busy());
  const build = cardsOf(model, 'build', 'crew');
  assert.deepEqual(build.map((card) => [card.title, card.state, card.sub]), [['2 Explore', 'finished', '3 runs · 7 min']]);
  const specify = cardsOf(model, 'specify', 'crew');
  assert.deepEqual(specify.map((card) => [card.title, card.state]), [['Plan plan0000', 'stopped']]);
  assert.deepEqual(cardsOf(model, 'order', 'crew'), []);
});

test('a station of the graph counts the subagents that worked for its stages as running, finished and stopped', () => {
  const model = graphOf(busy());
  assert.deepEqual(
    model.stations.map((each) => [each.id, each.crew]),
    [
      ['order', { finished: 0, stopped: 0, running: 0 }],
      ['specify', { finished: 0, stopped: 1, running: 0 }],
      ['build', { finished: 2, stopped: 0, running: 0 }],
      ['qa', { finished: 0, stopped: 0, running: 1 }],
      ['ship', { finished: 0, stopped: 0, running: 0 }],
    ],
  );
});

test('a stage of the graph holds a card for each of its waits on the person, titled by the block that was sent', () => {
  const model = graphOf(busy());
  assert.deepEqual(cardsOf(model, 'order', 'wait').map((card) => [card.title, card.id, card.state, card.sub]), [['Shelf', 'intent', 'waited', 'waited 10 min']]);
  assert.deepEqual(cardsOf(model, 'build', 'wait').map((card) => [card.title, card.id, card.state]), [['CSV header', 'csv-header', 'waiting']]);
});

test('a stage of the graph holds one card for its Loft runs and its Loft views, which counts each', () => {
  const model = graphOf(busy());
  assert.deepEqual(cardsOf(model, 'build', 'loft').map((card) => [card.title, card.state, card.sub]), [['3 Loft runs', 'failed', '1 failed']]);
  assert.deepEqual(cardsOf(model, 'specify', 'loft').map((card) => [card.title, card.state]), [['1 Loft view', 'ran']]);
  assert.deepEqual(cardsOf(model, 'order', 'loft'), []);
  const made = busy();
  made.log.activity[0].loft.push({ ...made.log.activity[0].loft[0], stage: made.stages.specify.key });
  assert.deepEqual(cardsOf(graphOf(made), 'specify', 'loft').map((card) => card.title), ['1 Loft run, 1 Loft view']);
});

test('the bar of a stage in the graph divides its time as the Gantt chart divides it', () => {
  const made = busy();
  const rows = chart(made.log, Date.now()).lanes.flatMap((lane) => lane.rows);
  const model = graphOf(made);
  for (const stage of model.stages) {
    const row = rows.find((each) => each.stage.key === stage.key);
    for (const part of /** @type {const} */ (['task', 'subagent', 'loft', 'wait', 'work'])) {
      const drawn = row?.segments.filter((segment) => segment.kind === part).reduce((all, segment) => all + segment.to - segment.from, 0);
      assert.equal(stage.split[part], drawn, `${stage.title}: ${part}`);
    }
  }
  const { split } = stageOf(model, 'build');
  assert.deepEqual([split.task, split.subagent, split.loft].map((time) => time / 60_000), [12, 5, 3]);
  assert.ok(split.wait > 0 && split.work > 0);
});

test('the stages of the graph are those that started, in the order they started', () => {
  const made = busy();
  made.stages.shipping.times = {};
  assert.deepEqual(graphOf(made).stages.map((stage) => stage.id), ['order', 'specify', 'build', 'qa']);
  assert.deepEqual(graphOf(made, at('10:40')).stages.map((stage) => stage.id), ['order', 'specify']);
});

test('at a time replayed, the graph holds only what had started by then, each as it stood then', () => {
  const made = busy();
  const early = graphOf(made, at('12:08'));
  const build = stageOf(early, 'build');
  assert.equal(build.status, 'active');
  assert.equal(build.to, at('12:08'), 'the stage ran to the time drawn');
  assert.deepEqual(cardsOf(early, 'build', 'task').map((card) => [card.title, card.state]), [
    ['Store the shelf', 'active'],
    ['Import a shelf', 'open'],
    ['Sync shelves', 'open'],
  ]);
  assert.deepEqual(cardsOf(early, 'build', 'crew'), [], 'no subagent worked for it yet');
  assert.deepEqual(cardsOf(early, 'build', 'wait'), [], 'nothing was sent yet');
  assert.deepEqual(cardsOf(early, 'build', 'loft').map((card) => card.title), ['2 Loft runs']);
  assert.equal(stageOf(early, 'specify').status, 'done');
  // The view of the spec diff was recorded at 10:50.
  assert.deepEqual(cardsOf(graphOf(made, at('10:49')), 'specify', 'loft'), []);
  assert.deepEqual(cardsOf(graphOf(made, at('10:50')), 'specify', 'loft').map((card) => card.title), ['1 Loft view']);

  const later = graphOf(made, at('12:23'));
  assert.deepEqual(cardsOf(later, 'build', 'task').map((card) => card.state), ['done', 'active', 'open']);
  assert.deepEqual(cardsOf(later, 'build', 'crew').map((card) => [card.title, card.state]), [['2 Explore', 'running']]);
  assert.equal(station(later, 'build').crew.running, 2);
  const waited = graphOf(made, at('10:25'));
  assert.deepEqual(cardsOf(waited, 'order', 'wait').map((card) => [card.state, card.sub]), [['waiting', 'waits on you · 5 min']]);
  // The execution of the fix ended at 12:25, and no other has begun.
  assert.deepEqual(cardsOf(graphOf(made, at('12:30')), 'build', 'task').map((card) => card.state), ['done', 'open', 'dropped']);
});

test('at a time replayed, each station is at work, done or not reached, each gate passed or not reached, and a return is there only once it was made', () => {
  const made = busy();
  for (const [gate, passed] of [['intent-agreed', '10:30'], ['spec-approved', '11:55'], ['plan-approved', '12:00'], ['ship-approved', '14:00']]) setGate(made, gate, 'passed', passed);
  const states = (model) => model.stations.map((each) => each.state);
  const before = graphOf(made, at('11:10'));
  assert.deepEqual(states(before), ['done', 'done', 'at work', 'not reached', 'not reached']);
  assert.deepEqual(before.stations.flatMap((each) => each.returns), []);
  assert.deepEqual([station(before, 'order').ends?.state, station(before, 'build').opens?.state], ['passed', 'not reached']);
  const back = graphOf(made, at('11:30'));
  assert.deepEqual(states(back), ['done', 'at work', 'not reached', 'not reached', 'not reached'], 'sent back from Build');
  assert.deepEqual(station(back, 'specify').returns.map((each) => each.from), ['build']);
  assert.equal(station(back, 'specify').cycles.length, 2);
  assert.deepEqual(states(graphOf(made)), ['done', 'done', 'done', 'done', 'shipped'], 'and as it stands');
});

test('an Assembly is replayed from the start of its first cycle to its last record', () => {
  const made = busy();
  assert.deepEqual(spanOf(made.log, made.assembly), { from: at('10:00'), to: at('14:30') });
  const { from, to } = spanOf({ stages: [] }, { cycles: [{ started: { at: '2026-01-01T10:00:00Z' } }] });
  assert.ok(to > from, 'one that has only just started has time to replay');
});
