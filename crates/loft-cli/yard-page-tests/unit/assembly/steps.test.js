// The steps of a task: the bar and the shares above them, each step with what it took and did, and
// the same steps beneath the task's sum in the Assembly's costs.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { T, counts, delivered, view } from './delivered.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

/** A step of `kind` that took `total` tokens, as the page server gives it. */
function step(kind, hhmm, seconds, requests, tokens, total, more = {}) {
  return { kind, host: 'claude-code', session: 's1', started: T(hhmm), ended: T(hhmm), seconds, requests, tokens, total, tools: [], programs: [], ...more };
}

/** The steps of the fixture's first task, which come to the tokens counted for it: 7,200. */
function storing() {
  const made = delivered();
  const steps = [
    step('study', '12:05', 120, 4, counts(200, 3000, 300, 100), 3600, { tools: [{ tool: 'Grep', calls: 2 }, { tool: 'Read', calls: 9 }] }),
    step('change', '12:08', 300, 5, counts(900, 1500, 100, 400), 2900, { tools: [{ tool: 'Edit', calls: 3 }] }),
    step('check', '12:15', 60, 2, counts(100, 500, 0, 100), 700, { tools: [{ tool: 'Bash', calls: 1 }], programs: ['cargo', 'npm'] }),
  ];
  const work = steps.map(({ kind, tokens, total, seconds, requests }) => ({ kind, tokens, total, seconds, requests }));
  made.log.taskSteps = [{ task: made.blocks.store.key, tokens: counts(1200, 5000, 400, 600), total: 7200, seconds: 480, requests: 11, work, steps }];
  return made;
}

/** The steps as the row of the fixture's first task shows them. */
function shownSteps(made) {
  return view(made, 'build', 'c5').shown.querySelector(`#block-${made.blocks.store.id} .task-steps`);
}

/** The words of each cell of `row`. */
const cells = (row) => [...row.cells].map((cell) => cell.textContent);

test('a task shows its steps in the order they began, each with its kind, when it began, its time at work, its requests and its four counts', () => {
  const steps = shownSteps(storing());
  assert.equal(steps.querySelector('.steps-fold > summary').textContent, '3 steps, 8 min at work, 11 requests');
  assert.deepEqual(cells(steps.querySelector('thead tr')), ['Step', 'Began', 'At work', 'Requests', 'Input', 'Cache read', 'Cache write', 'Output']);
  const rows = [...steps.querySelectorAll('tbody tr')];
  assert.deepEqual(rows.map((row) => row.dataset.kind), ['study', 'change', 'check']);
  assert.equal(rows[1].querySelector('time').getAttribute('datetime'), T('12:08'));
  assert.deepEqual(cells(rows[1]).slice(2), ['5 min', '5', '900', '1.5k', '100', '400']);
});

test('above its steps a task shows one bar with a segment for each step, as long as its share and colored by its kind, and the share of each kind in words', () => {
  const steps = shownSteps(storing());
  const bar = steps.querySelector('.segments');
  assert.deepEqual([...bar.children].map((segment) => [segment.className, segment.style.flexGrow]), [
    ['segment segment--study', '3600'],
    ['segment segment--change', '2900'],
    ['segment segment--check', '700'],
  ]);
  const words = ['Study 50%, 2 min', 'Changes 40%, 5 min', 'Checks 10%, 1 min'];
  assert.deepEqual([...steps.querySelectorAll('.segment-key > li')].map((item) => item.textContent), words);
  assert.equal(bar.getAttribute('aria-label'), `Its steps by their share of its tokens: ${words.join('; ')}`);
});

test('a step shows the tools it called with the number of calls of each, the most called first, and the programs its checks ran', () => {
  const rows = [...shownSteps(storing()).querySelectorAll('tbody tr')];
  assert.deepEqual(rows.map((row) => row.querySelector('.step-tools').textContent), ['Read 9, Grep 2', 'Edit 3', 'Bash 1; ran cargo, npm']);
});

test('a step names its agent where more than one worked on the task', () => {
  const made = storing();
  assert.ok(!shownSteps(made).querySelector('.step-agent'), 'one agent did them all');
  made.log.taskSteps[0].steps[0].agent = { id: 'a1', type: 'Explore' };
  assert.deepEqual([...shownSteps(made).querySelectorAll('.step-agent')].map((agent) => agent.textContent), ['Explore a1', 'Main agent', 'Main agent']);
});

test('a count the host did not report of a step reads as not reported', () => {
  const made = storing();
  delete made.log.taskSteps[0].steps[0].tokens.cacheWrite;
  assert.equal(shownSteps(made).querySelector('tbody tr').cells[6].textContent, 'Not reported');
});

test('a step whose host did not say how many requests it counted together shows at least those known, or that none were reported', () => {
  const made = storing();
  const [taken] = made.log.taskSteps;
  for (const each of [taken, taken.steps[0], taken.steps[2]]) each.requestsPartial = true;
  taken.steps[2].requests = 0;
  const shown = () => {
    const steps = shownSteps(made);
    return [steps.querySelector('.steps-fold > summary').textContent, ...[...steps.querySelectorAll('tbody tr')].map((row) => row.cells[3].textContent)];
  };
  assert.deepEqual(shown(), ['3 steps, 8 min at work, at least 11 requests', 'at least 4', '5', 'Not reported']);
  taken.requests = 0;
  assert.equal(shown()[0], '3 steps, 8 min at work, requests not reported');
});

test('a task whose tokens were counted on another machine, all or some of them, says that its steps are kept only on the machine its agent worked on', () => {
  const made = storing();
  assert.ok(!shownSteps(made).querySelector('.steps-elsewhere'), 'its steps are all here');
  made.log.taskSteps[0].tokens = counts(1000, 4000, 400, 500);
  assert.equal(
    shownSteps(made).querySelector('.steps-elsewhere').textContent,
    'The steps of a task are kept only on the machine its agent worked on, and some of its tokens were counted on another.',
  );
  made.log.taskSteps = [];
  const row = view(made, 'build', 'c5').shown.querySelector(`#block-${made.blocks.store.id}`);
  assert.equal(row.querySelector('.steps-elsewhere').textContent, 'The steps of a task are kept only on the machine its agent worked on.');
  assert.ok(!row.querySelector('.task-steps'));
  made.log.tokenSums.tasks = [];
  assert.ok(!view(made, 'build', 'c5').shown.querySelector('.steps-elsewhere'), 'a task with no tokens counted has no steps to keep');
});

test("the Assembly's costs show the same steps beneath the task's sum, folded, and say how many tasks have theirs on another machine", () => {
  prefs.set('view', 'tokens');
  const made = storing();
  const costs = () => view(made).shown.querySelector('#costs');
  const [task, beneath] = costs().querySelectorAll('tbody[data-by="task"] tr:not(.group)');
  assert.deepEqual(cells(task).slice(0, 2), ['Store the shelf', '1.2k']);
  assert.equal(beneath.cells[0].getAttribute('colspan'), '5');
  const fold = beneath.querySelector('.task-steps > details.steps-fold');
  assert.deepEqual([fold.open, fold.querySelectorAll('tbody tr').length], [false, 3]);
  assert.ok(!costs().querySelector('.steps-elsewhere'));
  made.log.taskSteps = [];
  assert.ok(!costs().querySelector('.task-steps'));
  assert.equal(costs().querySelector('.steps-elsewhere').textContent, 'The steps of a task are kept only on the machine its agent worked on: 1 task above shows none.');
});

test('the steps and the shares are drawn from the sums the page server gives, and none is worked out again', () => {
  const made = storing();
  const [taken] = made.log.taskSteps;
  Object.assign(taken, { seconds: 60, requests: 99 });
  taken.work[0].total = 7200;
  const steps = shownSteps(made);
  assert.equal(steps.querySelector('.steps-fold > summary').textContent, '3 steps, 1 min at work, 99 requests');
  assert.equal(steps.querySelector('.segment-key > li').textContent, 'Study 100%, 2 min');
});
