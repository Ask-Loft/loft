// How the page shows a T3 delegate: a session of its own that another agent launched, as a subagent
// of that agent wherever it tells the two apart.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { withDelegates } from '../../../yard-page/delegates.js';
import { chart } from '../../../yard-page/activity/lanes.js';
import { gantt } from '../../../yard-page/activity/gantt.js';
import { runsAt } from '../../../yard-page/assembly/graph/subagents.js';
import { study } from '../../../yard-page/assembly/marks.js';
import { timeline } from '../../../yard-page/activity/timeline.js';
import { tokensView } from '../../../yard-page/activity/tokens.js';
import { blocksByKey, decisionsByQuestion } from '../../../yard-page/activity/yard-log.js';
import { waitingList } from '../../../yard-page/shell/trees.js';
import { log as fetchLog } from '../../../yard-page/answers/api.js';
import { block, log, stage } from '../fixtures.js';
import { css } from '../stylesheet.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

const T0 = Date.parse('2026-01-01T10:00:00Z');
const at = (/** @type {number} */ n) => new Date(T0 + n * 1000).toISOString();
const NOW = T0 + 100_000;

const LAUNCHER = { host: 'codex', session: 'launcher-session' };
const CHILD = { host: 'claude-code', session: 'delegate-session' };
const REVIEW = { launcher: LAUNCHER, role: 'review' };
const LAUNCHED = 'A subagent, launched by codex session launcher'.replace('codex', 'Codex');

const counts = (/** @type {number} */ input) => ({ input, cacheRead: 0, cacheWrite: 0, output: 0 });

/**
 * A Yard Log whose main agent, in Codex, launched a delegate in Claude Code: the delegate worked
 * from 10 s to 40 s for its launcher's stage, then opened a stage of its own from 50 s on.
 * @param {any} [delegate]
 * @param {any} [more] of the delegate's activity
 */
function worked(delegate = REVIEW, more = {}) {
  const build = stage('build', 'Build', 'active', [], { owner: { ...LAUNCHER }, times: { started: at(0) } });
  const own = stage('look', 'Look', 'active', [block('note', 'found', { title: 'Found', markdown: 'It.' }, { by: { ...CHILD } })], { owner: { ...CHILD }, times: { started: at(50) } });
  return log([build, own], {
    activity: [
      { ...LAUNCHER, turns: [{ started: at(0), ended: at(90), stage: build.key }] },
      {
        ...CHILD,
        delegate,
        turns: [{ started: at(10), ended: at(40), stage: build.key }, { started: at(50), ended: at(80), stage: own.key }],
        plan: [{ started: at(20), ended: at(30) }],
        ...more,
      },
    ],
  });
}

/** What the mark of the subagent in `drawn` says. @param {Element | null} drawn */
function told(drawn) {
  const name = drawn?.matches('.subagent') ? drawn : drawn?.querySelector('.subagent');
  assert.ok(name, 'the name is a subagent’s');
  const mark = name.querySelector('.subagent-mark');
  assert.equal(mark?.getAttribute('aria-label'), name.getAttribute('title'), 'a reader hears what the pointer shows');
  return name.getAttribute('title');
}

test('a T3 delegate’s name carries the mark of a subagent, which names its launcher, and is its role', () => {
  const shown = withDelegates(worked());
  const context = { blocks: blocksByKey(shown), decisions: decisionsByQuestion(shown), marked: new Set(), waiting: new Set(), order: /** @type {const} */ ('oldest'), modes: [], now: NOW, stage: shown.stages[1].id };
  const drawn = timeline(shown, /** @type {any} */ (context));
  const names = [...drawn.querySelectorAll('.owner .subagent, .block-meta .who .subagent')];
  assert.ok(names.length >= 1);
  for (const name of names) {
    assert.match(name.textContent, /^review/);
    assert.equal(told(name), LAUNCHED);
  }
  assert.equal(shown.stages[1].blocks[0].version.act.by.agentType, 'review');
  assert.equal(withDelegates(worked({ launcher: LAUNCHER })).stages[1].owner.agentType, 'delegate', 'a delegate of no known role');
});

test('the agent a task is assigned to names a T3 delegate’s launcher in its mark', () => {
  const made = worked();
  made.stages[0].blocks = [block('task', 'read', { title: 'Read it', state: 'active', type: 'regular', assignee: { ...CHILD } })];
  const drawn = gantt(withDelegates(made), { width: 900, now: NOW, onPick: () => {} });
  assert.equal(told(drawn.querySelector('.task-assignee')), LAUNCHED);
});

test('the mark of a T3 delegate whose launcher is not known says so', () => {
  const [, own] = withDelegates(worked({ launcher: 'unknown' })).stages;
  assert.equal(own.owner.launcher, 'unknown');
  const wait = { repository: '/r', main: true, tree: '/r', branch: 'b', agent: CHILD, delegate: { launcher: 'unknown' }, blocks: ['plan'], sent: { at: at(0) } };
  assert.equal(told(waitingList({ waiting: [wait] }).querySelector('.sent')), 'A subagent, launcher not known');
  assert.equal(told(waitingList({ waiting: [{ ...wait, delegate: REVIEW }] }).querySelector('.sent')), LAUNCHED);
  const plain = waitingList({ waiting: [{ ...wait, delegate: undefined }] });
  assert.equal(plain.querySelector('.subagent'), null);
});

test('a launcher that is a subagent is named by its type and its id', () => {
  const launcher = { ...LAUNCHER, agent: 'a1', agentType: 'Explore' };
  const wait = { repository: '/r', main: true, tree: '/r', branch: 'b', agent: CHILD, delegate: { launcher }, blocks: ['plan'], sent: { at: at(0) } };
  assert.equal(told(waitingList({ waiting: [wait] }).querySelector('.sent')), 'A subagent, launched by Explore a1 in Codex session launcher');
});

test('each turn of a T3 delegate for a stage it does not own is a subagent run in that stage’s bar, and a stage it owns lies in a lane of its own', () => {
  const shown = withDelegates(worked());
  const model = chart(shown, NOW);
  assert.deepEqual(model.lanes.map((lane) => [lane.label, lane.main, lane.rows.map((row) => row.stage.id)]), [['main agent', true, ['build']], ['review', false, ['look']]]);
  const [main, own] = model.lanes;
  assert.deepEqual(main.rows[0].subagents.map((run) => [run.type, (run.from - T0) / 1000, (run.to - T0) / 1000]), [['review', 10, 40]]);
  assert.deepEqual(own.rows[0].subagents, [], 'its turn in its own stage is its own work');
  assert.deepEqual(main.sessions.map((each) => each.number), [1], 'the delegate starts no session of the main agent’s lane');
  const drawn = gantt(shown, { width: 900, now: NOW, onPick: () => {} });
  assert.equal(told(drawn.querySelector('.lane--sub .lane-label')), LAUNCHED);
});

test('a T3 delegate’s stretches of plan and spec mode are drawn across its own work alone', () => {
  const spec = { spec: [{ started: at(32), ended: at(36) }] };
  const model = chart(withDelegates(worked(REVIEW, spec)), NOW);
  assert.deepEqual(model.bands, [], 'none across the chart');
  const [run] = model.lanes[0].rows[0].subagents;
  assert.deepEqual(run.bands.map((band) => [band.mode, (band.from - T0) / 1000, (band.to - T0) / 1000]), [['plan', 20, 30], ['spec', 32, 36]]);
  const plain = worked(REVIEW, spec);
  delete plain.activity[1].delegate;
  assert.equal(chart(withDelegates(plain), NOW).bands.length, 2, 'a main agent’s are drawn across the chart');
});

test('an Assembly’s graph and the study of a station hold a T3 delegate’s runs among the subagents’', () => {
  const shown = withDelegates(worked());
  const runs = runsAt(shown, Infinity);
  assert.deepEqual(runs.map((run) => [run.type, run.id, run.stage]), [['review', CHILD.session, shown.stages[0].key]]);
  const drawn = study(shown, [shown.stages[0]], [], /** @type {any} */ ({ marked: new Set() }));
  const [row, ...others] = drawn.querySelectorAll('.study-run');
  assert.equal(others.length, 0);
  assert.equal(row.querySelector('strong').textContent, 'review');
  assert.match(row.querySelector('.run-what').getAttribute('title'), /delegate-session in Claude Code, launched by Codex session launcher, started/);
});

test('what a T3 delegate ran, broke and did for a task names it, and its subagents keep their own names', () => {
  const given = worked(REVIEW, {
    loft: [{ agent: 'main', commands: ['check'], started: at(12), ended: at(13), stage: 'x' }, { agent: 'a1', commands: ['fmt'], started: at(12), ended: at(13), stage: 'x' }],
    guards: [{ at: at(14), rule: 'r', response: 'told' }],
    subagents: [{ agent: 'a1', type: 'Explore', started: at(11), ended: at(12), stage: 'x' }],
  });
  given.taskSteps = [{ task: 't', steps: [{ ...CHILD, kind: 'study' }, { ...CHILD, agent: { id: 'a1', type: 'Explore' } }, { ...LAUNCHER, kind: 'study' }] }];
  const shown = withDelegates(given);
  const [, own] = shown.activity;
  assert.deepEqual(own.loft.map((run) => run.agent), [CHILD.session, 'a1']);
  assert.deepEqual([own.guards[0].agent, own.guards[0].type], [CHILD.session, 'review']);
  assert.deepEqual(own.subagents.map((run) => run.type), ['Explore', 'review']);
  assert.deepEqual(shown.taskSteps[0].steps.map((step) => step.agent?.type), ['review', 'Explore', undefined]);
});

test('a Yard Log no T3 delegate worked on is shown as the page server gives it', () => {
  const plain = worked();
  delete plain.activity[1].delegate;
  assert.equal(withDelegates(plain), plain);
  assert.equal(withDelegates(null), null);
});

test('the page reads a Yard Log with each T3 delegate as a subagent already', async () => {
  const before = globalThis.fetch;
  globalThis.fetch = /** @type {any} */ (async () => new Response(JSON.stringify(worked())));
  try {
    const { status, body } = await fetchLog('/r', 'b');
    assert.equal(status, 200);
    assert.equal(body.stages[1].owner.agent, CHILD.session);
    assert.equal(body.stages[0].owner.agent, undefined);
  } finally {
    globalThis.fetch = before;
  }
});

/** A row of the sums by agent. @param {any} by @param {string} agent @param {number} input @param {any} [more] */
const apart = (by, agent, input, more = {}) => ({ host: by.host, agent, ...(agent === 'main' ? {} : { session: by.session }), model: 'm', tokens: counts(input), ...more });

/** The tokens view of `sessions`, each with its launch where it is a delegate's, whose agents spent `agents`. */
function tokens(sessions, agents, { activity = [], before = [] } = {}) {
  const tokenSums = {
    all: counts(100),
    noStage: counts(0),
    stages: [],
    submissions: [],
    agents: [],
    agentsApart: agents,
    before,
    sessions: sessions.map(([by, delegate], index) => ({ ...by, ...(delegate ? { delegate } : {}), firstEnded: at(index), lastEnded: at(index + 1), tokens: counts(1) })),
    counted: true,
    partial: false,
  };
  return tokensView(withDelegates(log([], { tokenSums, activity })));
}

/** Each row of the breakdown `by`: its name, how deep it stands and its first count. @param {Element} view @param {string} by */
function rows(view, by) {
  return [...view.querySelectorAll(`tbody[data-by="${by}"] tr:not(.group)`)].map((row) => {
    const deep = Number(/--steps: (\d+)/.exec(row.getAttribute('style') ?? '')?.[1] ?? (row.classList.contains('within') ? 1 : 0));
    return [row.children[0].textContent, deep, row.children[1]?.textContent];
  });
}

const GRAND = { host: 'grok-build', session: 'grandchild-session' };

test('the rows of a T3 delegate stand beneath its launcher’s, whatever their hosts, with its own subagents and delegates a step further in', () => {
  const view = tokens(
    [[CHILD, REVIEW], [GRAND, { launcher: CHILD }], [LAUNCHER]],
    [
      apart(CHILD, CHILD.session, 20, { type: 'review', delegate: REVIEW }),
      apart(CHILD, 'a1', 5, { type: 'Explore' }),
      apart(GRAND, GRAND.session, 7, { type: 'delegate', delegate: { launcher: CHILD } }),
      apart(LAUNCHER, 'main', 50),
      apart(LAUNCHER, 'c1', 3, { type: 'worker' }),
    ],
  );
  assert.deepEqual(rows(view, 'agent'), [
    ['Main agent Codex · m', 0, '50'],
    ['review delegate-session Claude Code · m', 1, '20'],
    ['Explore a1 Claude Code · m', 2, '5'],
    ['delegate grandchild-session grok-build · m', 2, '7'],
    ['worker c1 Codex · m', 1, '3'],
  ]);
  assert.match(css, /\.tokens-table \.is-deeper th \{ padding-left: calc\(12px \+ 16px \* var\(--steps\)\); \}/);
  const [, delegate] = view.querySelectorAll('tbody[data-by="agent"] tr:not(.group)');
  assert.equal(told(delegate), LAUNCHED);
  assert.ok(delegate.classList.contains('is-subagent'));
});

test('a T3 delegate’s session stands beneath its launcher’s session, with the mark of a subagent', () => {
  const view = tokens([[CHILD, REVIEW], [GRAND, { launcher: CHILD }], [LAUNCHER]], [apart(LAUNCHER, 'main', 1)]);
  assert.deepEqual(rows(view, 'session').map(([name, deep]) => [/** @type {string} */ (name).split(' · ')[0], deep]), [['codex', 0], ['review claude-code', 1], ['delegate grok-build', 2]]);
  const [launcher, delegate] = view.querySelectorAll('tbody[data-by="session"] tr:not(.group)');
  assert.equal(launcher.querySelector('.subagent'), null);
  assert.equal(told(delegate), LAUNCHED);
});

test('a launcher whose host reports no tokens has a row that says so, with its T3 delegates’ beneath it', () => {
  const view = tokens([[CHILD, REVIEW]], [apart(CHILD, CHILD.session, 20, { type: 'review', delegate: REVIEW })], { activity: [{ ...LAUNCHER }] });
  assert.deepEqual(rows(view, 'agent'), [['Main agent Codex', 0, 'Not reported'], ['review delegate-session Claude Code · m', 1, '20']]);
  const sessions = rows(view, 'session');
  assert.deepEqual(sessions.map(([, deep, count]) => [deep, count]), [[0, 'Not reported'], [1, '1']]);
  assert.equal(sessions[0][0], 'codex · launcher');
});

test('a T3 delegate whose launcher did not work on the Yard Log stands after the other rows, beneath its launcher’s host and session, and one whose launcher is not known after those', () => {
  const other = { host: 'claude-code', session: 'other-session' };
  const view = tokens(
    [[other, { launcher: 'unknown' }], [CHILD, REVIEW], [{ host: 'claude-code', session: 'main-session' }]],
    [
      apart(other, other.session, 9, { type: 'delegate', delegate: { launcher: 'unknown' } }),
      apart(CHILD, CHILD.session, 20, { type: 'review', delegate: REVIEW }),
      apart({ host: 'claude-code' }, 'main', 50),
    ],
  );
  assert.deepEqual(rows(view, 'agent'), [
    ['Main agent Claude Code · m', 0, '50'],
    ['Launched by Codex session launcher, which did not work on this Yard Log', 0, undefined],
    ['review delegate-session Claude Code · m', 1, '20'],
    ['launcher not known', 0, undefined],
    ['delegate other-session Claude Code · m', 1, '9'],
  ]);
  const names = rows(view, 'session').map(([name]) => name);
  assert.match(String(names[0]), /main-ses/);
  assert.match(String(names[1]), /^Launched by Codex session launcher/);
  assert.equal(names[3], 'launcher not known');
});

test('two T3 delegates that name each other as launcher are each listed once', () => {
  const view = tokens(
    [[CHILD, { launcher: GRAND }], [GRAND, { launcher: CHILD }]],
    [apart(CHILD, CHILD.session, 1, { type: 'delegate' }), apart(GRAND, GRAND.session, 2, { type: 'delegate' })],
  );
  assert.deepEqual(rows(view, 'agent').map(([, , count]) => count).sort(), ['1', '2']);
  assert.equal(rows(view, 'session').length, 2);
});

test('two absent launchers whose sessions’ ids open alike stand apart, each over its own T3 delegates', () => {
  const [one, two] = ['01a2a0f6-aaaa', '01a2a0f6-bbbb'].map((session) => ({ host: 'codex', session }));
  const view = tokens(
    [[CHILD, { launcher: one }], [GRAND, { launcher: two }]],
    [apart(CHILD, CHILD.session, 1, { type: 'delegate' }), apart(GRAND, GRAND.session, 2, { type: 'delegate' })],
  );
  assert.deepEqual(rows(view, 'agent').map(([, deep]) => deep), [0, 1, 0, 1]);
});

test('a launcher whose host reports tokens, and which spent none before, has a row that gives no counts', () => {
  const before = [apart(CHILD, CHILD.session, 20, { type: 'review', delegate: REVIEW })];
  const view = tokens([[CHILD, REVIEW], [LAUNCHER]], [apart(LAUNCHER, 'main', 50)], { before });
  assert.deepEqual(rows(view, 'before'), [['Main agent Codex', 0, undefined], ['review delegate-session Claude Code · m', 1, '20']]);
});
