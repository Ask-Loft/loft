// An Assembly's costs: the tokens view of its Yard Log with the breakdowns an Assembly adds, drawn
// from the sums the page server gives an Assembly that went through every station.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { beforeEach, test } from 'node:test';

import * as prefs from '../../../yard-page/prefs.js';
import { assemblyHead } from '../../../yard-page/assembly/head/head.js';
import { LEFT_OUT } from '../../../yard-page/assembly/costs.js';
import { assemblyView } from '../../../yard-page/assembly/record.js';
import { NODES, counts, delivered, drawing } from './delivered.js';

const css = readFileSync(new URL('../../../yard-page/yard.css', import.meta.url), 'utf8');

beforeEach(() => {
  forget();
  prefs.set('view', 'tokens');
});

/** The costs of `made`, opened at `cycle`. */
function costs(made, cycle) {
  const { context } = drawing({ cycle });
  return assemblyView(made.log, made.assembly, context).querySelector('#costs');
}

/** The rows of the breakdown `by`, each as its name, its input count and its kind of row. */
function rows(view, by) {
  return [...view.querySelectorAll(`tbody[data-by="${by}"] tr:not(.group)`)].map((row) => [row.cells[0].textContent, row.cells[1].textContent, row.className]);
}

/** The revision `submission` was sent at. */
function sentAt(submission) {
  return submission.changes.find((change) => change.what === 'sent').act.revision;
}

test('the costs break the four counts down by station, gate, stage, task, spec node, agent, model and provider, session and the waits on the person', () => {
  const view = costs(delivered());
  assert.deepEqual([...view.querySelectorAll('tbody[data-by]')].map((group) => group.dataset.by), ['station', 'gate', 'stage', 'task', 'node', 'agent', 'model', 'session', 'waiting']);
  assert.deepEqual([...view.querySelectorAll('.token-totals dd')].map((count) => count.textContent), ['9.0k', '40k', '3.0k', '4.5k']);
  assert.deepEqual(rows(view, 'model'), [
    ['main agent · claude-opus-5-5 · anthropic', '8.0k', ''],
    ['Explore · claude-haiku-5-5 · anthropic', '1.0k', 'within is-subagent'],
  ]);
  assert.match(rows(view, 'waiting')[0][0], /^Sent /);
});

/** An Assembly on two hosts, a subagent of each counted before its main agent. */
function onTwoHosts() {
  const made = delivered();
  const each = (host, agent, type, model, input) => ({ host, agent, ...(type ? { type } : {}), model, provider: 'anthropic', tokens: counts(input, 0, 0, 0) });
  made.log.tokenSums.agentsApart = [each('claude-code', 'a1', 'Explore', 'haiku', 10), each('codex', 'c1', 'Review', 'fixture', 20), each('codex', 'main', null, 'fixture', 30), each('claude-code', 'main', null, 'opus', 40)];
  made.log.tokenSums.agents = [
    { who: 'Explore', host: 'claude-code', type: 'Explore', model: 'haiku', provider: 'anthropic', tokens: counts(10, 0, 0, 0) },
    { who: 'main agent', host: 'claude-code', model: 'opus', provider: 'anthropic', tokens: counts(40, 0, 0, 0) },
  ];
  return made;
}

/** Whether each row of the breakdown `by` names a subagent after its mark. */
function marked(view, by) {
  return [...view.querySelectorAll(`tbody[data-by="${by}"] tr:not(.group)`)].map((row) => row.cells[0].querySelector('.subagent > .subagent-mark') !== null);
}

test('by agent, the subagents of each host stand indented beneath its main agent, each with its mark and its shares in the subagents’ color', () => {
  const view = costs(onTwoHosts());
  assert.deepEqual(rows(view, 'agent'), [
    ['Main agent Claude Code · anthropic · opus', '40', ''],
    ['Explore a1 Claude Code · anthropic · haiku', '10', 'within is-subagent'],
    ['Main agent Codex · anthropic · fixture', '30', ''],
    ['Review c1 Codex · anthropic · fixture', '20', 'within is-subagent'],
  ]);
  assert.deepEqual(marked(view, 'agent'), [false, true, false, true]);
  assert.match(css, /\.tokens-table \.within th \{ padding-left: 28px;/);
  assert.match(css, /\.tokens-table \.is-subagent \.share-fill \{ background: var\(--series-subagent\); \}/);
});

test('by model and provider, each type of subagent stands indented beneath the main agent with its mark', () => {
  const view = costs(onTwoHosts());
  assert.deepEqual(rows(view, 'model'), [
    ['main agent · opus · anthropic', '40', ''],
    ['Explore · haiku · anthropic', '10', 'within is-subagent'],
  ]);
  assert.deepEqual(marked(view, 'model'), [false, true]);
});

test('by model and provider, the main agent of another host than Claude Code is no subagent', () => {
  const made = onTwoHosts();
  made.log.tokenSums.agents.push(
    { who: 'codex Review', host: 'codex', type: 'Review', model: 'fixture', provider: 'anthropic', tokens: counts(20, 0, 0, 0) },
    { who: 'codex main agent', host: 'codex', model: 'fixture', provider: 'anthropic', tokens: counts(30, 0, 0, 0) },
  );
  assert.deepEqual(rows(costs(made), 'model').map(([name, , kind]) => [name.split(' ·')[0], kind]), [
    ['main agent', ''],
    ['Explore', 'within is-subagent'],
    ['codex main agent', ''],
    ['codex Review', 'within is-subagent'],
  ]);
});

test('a T3 delegate of another host stands beneath its launcher by agent and by session, spent before the Assembly started too, and in no main agent’s row', () => {
  const made = delivered();
  const launcher = { host: 'claude-code', session: 's1' };
  const delegate = { launcher, role: 'review' };
  const sums = made.log.tokenSums;
  const its = { host: 'codex', session: 'd1', agent: 'd1', type: 'review', delegate, model: 'fixture', provider: 'openai', tokens: counts(70, 0, 0, 0) };
  sums.agentsApart = [its, ...sums.agentsApart];
  sums.before = [its, { ...launcher, agent: 'main', model: 'opus', provider: 'anthropic', tokens: counts(5, 0, 0, 0) }];
  sums.sessions = [{ host: 'codex', session: 'd1', delegate, tokens: counts(70, 0, 0, 0) }, ...sums.sessions];
  const view = costs(made);
  for (const by of ['agent', 'before']) {
    const [main, ...beneath] = rows(view, by);
    assert.match(main[0], /^Main agent Claude Code/, by);
    assert.ok(beneath.some(([name, count, kind]) => /^review d1 Codex · openai · fixture/.test(name) && count === '70' && kind === 'within is-subagent'), by);
  }
  const sessions = rows(view, 'session').map(([name, , kind]) => [name.split(' · ')[0], kind]);
  assert.deepEqual(sessions.slice(0, 2), [['claude-code', ''], ['review codex', 'within is-subagent']]);
});

test("the breakdown by station gives each cycle of a station apart, beneath the station's sum", () => {
  const view = costs(delivered());
  const names = rows(view, 'station').map(([name, , kind]) => (kind ? `  ${name.replace(/, from .*/, '')}` : name));
  assert.deepEqual(names, ['Intent', '  Cycle 1', 'Specify', '  Cycle 1', '  Cycle 2', 'Build', '  Cycle 1', '  Cycle 2', '  Cycle 3', 'QA', '  Cycle 1', '  Cycle 2', 'Ship', '  Cycle 1']);
});

test("a cycle has in the costs the number it has in its station's record, though an earlier cycle of the station has no counted request", () => {
  const made = delivered();
  made.log.tokenSums.cycles = made.log.tokenSums.cycles.filter((each) => each.cycle !== 'c3');
  const build = rows(costs(made), 'station').map(([name]) => name.replace(/, from .*/, '')).slice(4, 8);
  assert.deepEqual(build, ['Cycle 2', 'Build', 'Cycle 2', 'Cycle 3']);
});

test('a version the agent rewrote before it sent the block counts toward the version sent', () => {
  const made = delivered();
  const { intent } = made.blocks;
  // The intent is sent at its second version alone, and its first is the agent's own draft.
  intent.responses = intent.responses.slice(1);
  made.log.sent = made.log.sent.filter((each) => !(each.blocks.includes(intent.key) && sentAt(each) < 4));
  made.log.tokenSums.rounds = [{ gate: 'intent-agreed', round: 1, tokens: counts(700, 3000, 200, 300) }];
  assert.deepEqual(rows(costs(made), 'gate').slice(0, 2), [
    ['intent-agreed', '700', ''],
    ['Version 2, approved', '700', 'within'],
  ]);
  // A round still open is the version not sent yet.
  made.log.tokenSums.rounds.push({ gate: 'intent-agreed', round: 2, tokens: counts(50, 0, 0, 10) });
  assert.deepEqual(rows(costs(made), 'gate')[2], ['Version 3, not sent yet', '50', 'within']);
});

test('the breakdown by gate gives each version sent for approval with what it took, beneath the sum of reaching the gate, rejected versions included', () => {
  const view = costs(delivered());
  assert.deepEqual(rows(view, 'gate'), [
    ['intent-agreed', '700', ''],
    ['Version 1, rejected', '300', 'within'],
    ['Version 2, approved', '400', 'within'],
    ['spec-approved', '1.4k', ''],
    ['Version 1, approved', '600', 'within'],
    ['Version 2, approved', '800', 'within'],
    ['Under no gate', '6.9k', ''],
  ]);
});

test("the breakdown by spec node gives each node a task serves by its label or the slot for one, and says the nodes' sums are not added up", () => {
  const view = costs(delivered());
  const group = view.querySelector('tbody[data-by="node"] tr.group');
  assert.match(group.textContent, /a node's tokens are shared with the other nodes its tasks serve, so the nodes' sums are not added up/);
  assert.deepEqual(rows(view, 'node').map(([name]) => name), ['F-9 Keep a shelf', 'ACCriterion, no label yet An import keeps empty shelves.']);
});

test("a node of the breakdown by spec node leads to its row of the spec diff, and stays plain words while no spec diff is shown", () => {
  const made = delivered();
  const { context, asked } = drawing();
  const links = [...assemblyView(made.log, made.assembly, context).querySelectorAll('tbody[data-by="node"] th .node-link')];
  assert.deepEqual(links.map((link) => link.textContent.trim()), ['F-9 Keep a shelf', 'ACCriterion, no label yet An import keeps empty shelves.']);
  for (const link of links) link.click();
  assert.deepEqual(asked.nodes, [NODES.feature.key, NODES.criterion.key]);
  delete made.assembly.specDiff;
  const view = costs(made);
  assert.ok(!view.querySelector('.node-link'));
  assert.deepEqual(rows(view, 'node').map(([name]) => name), ['F-9 Keep a shelf', 'ACCriterion, no label yet An import keeps empty shelves.'], 'its name is still there to read');
});

test('the breakdown by agent gives the main agent and each subagent apart, a subagent by its id and type, each with its host, provider and model', () => {
  const view = costs(delivered());
  assert.deepEqual(rows(view, 'agent').map(([name, input]) => [name, input]), [
    ['Main agent Claude Code · anthropic · claude-opus-5-5', '8.0k'],
    ['Explore a1 Claude Code · anthropic · claude-haiku-5-5', '1.0k'],
  ]);
});

test("a subagent on another model than its main agent's shows that model, and its tokens are never in its main agent's row", () => {
  const view = costs(delivered());
  const [main, explore] = view.querySelectorAll('tbody[data-by="agent"] tr:not(.group)');
  assert.match(explore.cells[0].textContent, /claude-haiku-5-5$/);
  assert.doesNotMatch(main.cells[0].textContent, /haiku/);
  assert.equal(main.cells[1].getAttribute('title').split(' ')[0], '8,000', "the main agent's own count, not the Assembly's 9,000");
});

test('the requests that count toward no gate or no task are shown apart, as under no gate and under no task', () => {
  const view = costs(delivered());
  assert.deepEqual(rows(view, 'task'), [
    ['Store the shelf', '1.2k', ''],
    ['Under no task', '7.8k', ''],
  ]);
  assert.deepEqual(rows(view, 'gate').at(-1), ['Under no gate', '6.9k', '']);
  const made = delivered();
  made.log.tokenSums.noGate = counts(0, 0, 0, 0);
  made.log.tokenSums.noTask = counts(0, 0, 0, 0);
  const none = costs(made);
  assert.ok(!rows(none, 'gate').some(([name]) => name === 'Under no gate'));
  assert.ok(!rows(none, 'task').some(([name]) => name === 'Under no task'));
});

test('the costs show every other count the hosts reported, and a count no host reported as not reported rather than zero', () => {
  const view = costs(delivered());
  const others = [...view.querySelectorAll('.other-counts .stat')].map((stat) => [stat.querySelector('dt').textContent, stat.querySelector('dd').textContent]);
  assert.deepEqual(others, [
    ['Cache writes kept 5 minutes', '2000'],
    ['Cache writes kept 1 hour', '1000'],
    ['Web searches', '2'],
    ['Web fetches', 'Not reported'],
    ['Thinking tokens', 'Not reported'],
    ['Tool calls', 'Bash 12, Read 30'],
  ]);
});

test('a sum a request with unreported tokens counts toward is marked partial, and the page says which requests made it so', () => {
  const made = delivered();
  assert.ok(!costs(made).querySelector('.partial-mark, .token-coverage'), 'a whole count is not marked');
  const sums = made.log.tokenSums;
  sums.partial = true;
  sums.stations[0].tokens = { ...sums.stations[0].tokens, partial: ['output'] };
  sums.sessions[0].tokens = { ...sums.sessions[0].tokens, partial: ['output'] };
  made.log.activity.push({ host: 'codex', session: 's9-without-totals' });
  const view = costs(made);
  const order = view.querySelector('tbody[data-by="station"] tr:not(.group)');
  assert.ok(order.cells[4].querySelector('.partial-mark'), 'the output Intent counts');
  assert.ok(!order.cells[1].querySelector('.partial-mark'), 'its input is whole');
  assert.equal(
    view.querySelector('.token-coverage').textContent,
    'These sums are partial: Claude Code session s1 left output unreported; Codex session s9-witho kept no totals file.',
  );
});

test('the page says that requests made in a host with no Yard adapter are not counted, and prices nothing', () => {
  assert.match(LEFT_OUT, /a host with no Yard adapter/);
  const made = delivered();
  assert.equal(costs(made).querySelector('.tokens-note').textContent, `${LEFT_OUT} The page prices nothing.`);
  made.log.tokenSums = { counted: false };
  assert.match(costs(made).querySelector('.tokens-note').textContent, /a host with no Yard adapter/);
});

test('the costs show apart, as before the Assembly started, what its sessions spent before its Yard Log kept their first event, outside every sum', () => {
  const made = delivered();
  assert.equal(costs(made).querySelector('.tokens-before'), null, 'nothing apart where nothing was spent before');
  made.log.tokenSums.before = [{ host: 'claude-code', agent: 'main', model: 'claude-opus-5-5', provider: 'unknown', tokens: counts(500, 2000, 100, 40) }];
  const view = costs(made);
  const apart = view.querySelector('.tokens-before');
  assert.equal(apart.querySelector('.group').textContent, 'Before the Assembly started, in none of the sums above');
  assert.deepEqual(rows(apart, 'before'), [['Main agent Claude Code · claude-opus-5-5', '500', '']]);
  assert.equal(apart.querySelector('.share'), null);
  assert.deepEqual([...view.querySelectorAll('.token-totals dd')].map((count) => count.textContent), ['9.0k', '40k', '3.0k', '4.5k']);
  assert.equal(rows(view, 'agent')[0][1], '8.0k');
});

test('the costs show the number of model requests not counted, where the mod dropped any', () => {
  const made = delivered();
  assert.equal(costs(made).querySelector('.not-counted'), null);
  Object.assign(made.log.tokenSums, { notCounted: 2, partial: true });
  const view = costs(made);
  assert.equal(view.querySelector('.token-totals .not-counted dd').textContent, '2 requests');
  assert.equal(view.querySelector('.token-coverage').textContent, 'These sums are partial: 2 model requests dropped before the page server took them are not counted.');
});

test("the costs are reached from the Assembly's head and from the tokens of a cycle, opened at that cycle", () => {
  prefs.set('view', 'timeline');
  const made = delivered();
  const { context } = drawing();
  const [, , tabs] = assemblyHead(made.log, made.assembly, context);
  [...tabs.querySelectorAll('button')].find((tab) => tab.textContent.includes('Tokens')).click();
  assert.equal(prefs.view(), 'tokens');
  assert.ok(costs(made), 'the head’s Tokens tab opens the costs');
  const picked = costs(made, 'c5').querySelector('#costs-cycle-c5').closest('tr');
  assert.equal(picked.className, 'within is-picked');
  assert.equal(costs(made, 'c5').querySelectorAll('tr.is-picked').length, 1);
});

test('the costs show the sums the page server gives, and the page sums no counts itself', () => {
  const made = delivered();
  // A station whose sum differs from its cycles' would be added up wrong by a page that summed.
  made.log.tokenSums.stations[1].tokens = counts(7777, 1, 2, 3);
  made.log.tokenSums.all = counts(123456, 1, 2, 3);
  const view = costs(made);
  const specify = view.querySelectorAll('tbody[data-by="station"] tr:not(.group)')[2];
  assert.equal(specify.cells[0].textContent, 'Specify');
  assert.match(specify.cells[1].getAttribute('title'), /^7,777 /);
  assert.equal(view.querySelector('.token-totals dd').getAttribute('title'), '123456');
});
