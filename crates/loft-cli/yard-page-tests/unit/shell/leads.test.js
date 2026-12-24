// Where the controls of the Yard Log shown lead: each from the address and the Yard Log as they
// are when the person uses it, so that a control a change left in place leads as one drawn now.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as prefs from '../../../yard-page/prefs.js';
import { format, parse } from '../../../yard-page/route.js';
import { leadsOf } from '../../../yard-page/leads.js';
import { delivered } from '../assembly/delivered.js';
import { block, log, stage } from '../fixtures.js';

const shown = { tree: '/work/shelf', branch: 'feat/shelf' };

beforeEach(() => {
  forget();
  prefs.set('view', 'timeline');
  location.hash = '';
});

/** The controls of the Yard Log `held` gives, with what they asked the page to draw. */
function leading(held) {
  /** @type {string[]} */
  const asked = [];
  return { asked, leads: leadsOf({ log: held, shown, draw: () => asked.push('draw'), again: () => asked.push('again') }) };
}

test('a block chosen by a control drawn at another station opens at the station and the cycle the page shows now', () => {
  const { log: assembled, assembly, blocks } = delivered();
  location.hash = format({ assembly: assembly.key, station: 'build', cycle: 'c5' });
  const { leads } = leading(() => assembled);
  location.hash = format({ assembly: assembly.key, station: 'qa', cycle: 'c8' });
  leads.onChoose('qa', blocks.review.id);
  assert.deepEqual(parse(location.hash), { assembly: assembly.key, station: 'qa', cycle: 'c8', node: undefined, stage: 'qa', block: blocks.review.id });
});

test('a task leads to where the Yard Log holds it now, in the last cycle that worked on it', () => {
  const { log: assembled, assembly, blocks } = delivered();
  const { leads } = leading(() => assembled);
  const at = () => {
    leads.onTask(blocks.store.key);
    const { station, cycle, stage: held, block: id } = parse(location.hash) ?? {};
    return { station, cycle, stage: held, block: id };
  };
  assert.deepEqual(at(), { station: 'build', cycle: 'c5', stage: 'build', block: 'store' });
  blocks.store.version.act.at = '2026-01-01T13:20:00Z';
  assert.equal(at().cycle, 'c5', 'written again since with no execution, it stays where it was worked on');
  blocks.store.executions.push({ started: '2026-01-01T13:15:00Z', ended: '2026-01-01T13:20:00Z' });
  assert.equal(at().cycle, 'c7', 'worked on again since the control was drawn');
});

test('a plain Yard Log’s control keeps its tree and its branch, whatever it leads to', () => {
  const note = block('note', 'why', { title: 'Why' });
  const { leads } = leading(() => log([stage('now', 'Now', 'active', [note])]));
  leads.onPick('why');
  assert.deepEqual(parse(location.hash), { ...shown, stage: 'now', block: 'why' });
  leads.onPick('now');
  assert.deepEqual(parse(location.hash), { ...shown, stage: 'now', block: undefined });
});

test('a place led to again, whose address is already the page’s, is come to again, and a station picked again is drawn again', () => {
  const { log: assembled, assembly } = delivered();
  location.hash = format({ assembly: assembly.key });
  const { leads, asked } = leading(() => assembled);
  leads.onNode('n1');
  assert.deepEqual(asked, [], 'the new address draws the page');
  leads.onNode('n1');
  leads.onStation('build');
  leads.onStation('build');
  assert.deepEqual(asked, ['again', 'draw']);
});

test('the costs of a cycle open in the view of the tokens, at that cycle', () => {
  const { log: assembled, assembly } = delivered();
  location.hash = format({ assembly: assembly.key, station: 'build' });
  const { leads, asked } = leading(() => assembled);
  leads.onCosts('c5');
  assert.deepEqual([prefs.view(), parse(location.hash)?.cycle, asked], ['tokens', 'c5', ['draw']]);
});
