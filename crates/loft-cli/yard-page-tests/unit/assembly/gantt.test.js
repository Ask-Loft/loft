// An Assembly's Gantt chart: the whole Assembly along time, every station in every cycle, beneath
// its line, whichever station is picked; a pick in it opens the timeline where the pick lies.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { assemblyView } from '../../../yard-page/assembly/record.js';
import { delivered, drawing } from './delivered.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'gantt');
});

/** The Assembly's view with the Gantt chart chosen, at `station` where one is picked, and what was picked in it. */
function view(made, station) {
  /** @type {[string, object][]} */
  const picks = [];
  const { context } = drawing({ station, onPick: (/** @type {string} */ id, /** @type {object} */ at) => picks.push([id, at]) });
  return { shown: assemblyView(made.log, made.assembly, context), picks };
}

test('with the Gantt chart chosen, an Assembly’s view draws the stages of every station that has one in one chart, whichever station is picked', () => {
  const made = delivered();
  for (const station of [undefined, 'build', 'ship']) {
    const charts = view(made, station).shown.querySelectorAll('.gantt');
    assert.equal(charts.length, 1, String(station));
    const stages = [...charts[0].querySelectorAll('.stage-name')].map((name) => name.textContent);
    assert.deepEqual([...new Set(stages)].sort(), ['Build', 'Intent', 'QA', 'Ship', 'Specify'], String(station));
  }
});

test('with the Gantt chart chosen, an Assembly’s view draws no station record, intent or spec diff beneath its line', () => {
  const { shown } = view(delivered(), 'build');
  // Elements are asserted as present or absent, never compared: a failure would print the whole document.
  assert.ok(shown.querySelector('.assembly-line'), 'its line');
  for (const part of ['.station-record', '.document.intent', '.document.spec-diff']) assert.ok(!shown.querySelector(part), part);
});

test('choosing a stage, a task or a submission in an Assembly’s Gantt chart opens the timeline at it, in the record of its station and of the cycle it lies in', () => {
  const made = delivered();
  const { shown, picks } = view(made, 'ship');
  /** @type {HTMLElement} */ (shown.querySelector('.gantt .task-name[title="Store the shelf"]')).click();
  /** @type {HTMLElement} */ (shown.querySelector('.gantt .stage-name[title="Specify"]')).click();
  assert.deepEqual(picks, [
    [made.blocks.store.id, { station: 'build', cycle: 'c5' }],
    [made.stages.specify.id, { station: 'specify' }],
  ]);
});
