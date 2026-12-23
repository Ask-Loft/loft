// Build's record: the spec diff it works from; the plan, drawn while it waits on the person as a
// card that ends in the bar that approves or rejects it in place; the list of the tasks, headed by
// how many of the plan's are done, the plan its first row once decided; and the runs of its
// checks. A row of the list shows its state by an icon, its title, folded to it unless an agent is
// at work on it, and at its right how long it took, when it started or that it waits on the
// person. Opened, a task shows what it does, dropped, why, and paused by a question, the question it
// waits on, then the spec nodes it serves by their labels, each leading to its row of the spec
// diff; beside them its facts, the agent that worked on it, when it started and ended, the commit
// that completed it and the tokens it took; and beneath both the steps those tokens went to.

import { h, markdown } from '../../dom.js';
import { assignee, count, length, ms, when, worker } from '../../format.js';
import { actor } from '../../agents.js';
import * as kept from '../../drawing/kept.js';
import { gatedBlock, nodesOf, runsAtBuild, sentOf, standingOf, tasksOf, waitedOn } from '../records.js';
import { dropReason } from '../../activity/blocks.js';
import { icon } from '../../drawing/icons.js';
import { countWords, totalOf } from '../head/figures.js';
import { decisionBar } from '../../activity/decision-bar.js';
import { TASK_ICONS } from './criteria.js';
import { taskSteps, tokensOf } from './steps.js';

/** @typedef {import('./criteria.js').Links} Links */

/** A run's state in words. @type {Record<string, string>} */
const RUN_STATES = { passed: 'Passed', failed: 'Failed', interrupted: 'Interrupted', running: 'Running', 'not yet run': 'Not yet run' };

/**
 * A run of a check: its command, whether it passed, failed or was interrupted, its exit code, how
 * long it ran and the agent's summary of it.
 * @param {any} run
 */
export function runItem(run) {
  return h(
    'li',
    { class: ['run', `run--${run.state}`], dataset: { key: run.key } },
    h('span', { class: ['run-state', `state--${run.state}`] }, RUN_STATES[run.state] ?? run.state),
    ' ',
    h('code', { class: 'run-check' }, run.check),
    run.exit === undefined ? null : h('span', { class: 'run-exit' }, ` exit ${run.exit}`),
    run.seconds === undefined ? null : h('span', { class: 'run-length' }, `, ${length(run.seconds * 1000)}`),
    ', started ',
    h('time', { datetime: run.started.at }, when(run.started.at)),
    run.summary ? h('div', { class: 'run-summary' }, run.summary) : null,
  );
}

/**
 * The head of a list of a station's record: its name in small capitals and its count.
 * @param {string} label
 * @param {string} counted
 */
export function stripHead(label, counted) {
  return h('p', { class: 'strip-head' }, h('span', { class: 'strip-label' }, label), counted ? h('span', { class: 'strip-count' }, counted) : null);
}

/** Why a task that ended can have no tokens, which its agent's own requests alone give it. */
const UNCOUNTED = 'No request was counted of the agent that made this task active, under the id it gave Yard Log';

/** Whether a task has ended, done or dropped. @param {any} task */
const ended = (task) => ['done', 'dropped'].includes(task.version.body.state);

/**
 * A fact of a task on a line of its own: its icon and `value`, giving `name` and `more` while the
 * person points at it, and to a reader.
 * @param {string} part
 * @param {import('../../drawing/icons.js').IconName | null} mark none where the value holds its own
 * @param {string} name
 * @param {any} value
 * @param {string} [more]
 */
function fact(part, mark, name, value, more) {
  return h(
    'li',
    { class: ['task-fact', part], title: more ? `${name}: ${more}` : name },
    mark ? icon(mark) : null,
    h('span', { class: 'sr-only' }, `${name} `),
    value,
  );
}

/**
 * The tokens a task took, as the page server summed them; of one that ended with none counted,
 * that none were, since none will be.
 * @param {any} log
 * @param {any} task
 */
function taskTokens(log, task) {
  const sums = tokensOf(log, task.key);
  if (sums) return fact('task-tokens', 'tokens', 'Tokens', [totalOf(sums), h('span', { class: 'sr-only' }, `: ${countWords(sums)}`)], countWords(sums));
  return ended(task) ? fact('task-tokens', 'tokens', 'Tokens', 'no tokens counted', UNCOUNTED) : fact('task-tokens', 'tokens', 'Tokens', countWords(undefined));
}

/**
 * The agent that worked on a task: its assignee, or where it has none the one that made it active
 * last, or that wrote it done where none did.
 * @param {any} task
 */
function taskAgent(task) {
  const { body, act } = task.version;
  const by = body.assignee ?? task.executions?.at(-1)?.by ?? (body.state === 'done' ? act.by : undefined);
  return by ? fact('task-agent', null, 'Agent', actor(by, worker(by)), assignee(by)) : fact('task-agent', 'agent', 'Agent', 'no agent yet');
}

/**
 * The facts of a task, each on a line of its own: its agent, when its work started and ended, the
 * commit that completed it and its tokens.
 * @param {any} log
 * @param {any} task
 */
function taskFacts(log, task) {
  const { commit } = task.version.body;
  const started = task.executions?.[0]?.started ?? task.times?.started;
  const done = ended(task) ? task.times?.ended ?? task.executions?.at(-1)?.ended : null;
  const time = (/** @type {string} */ at) => h('time', { datetime: at }, when(at));
  return h(
    'ul',
    { class: 'task-facts', 'aria-label': 'Facts' },
    taskAgent(task),
    started ? fact('task-started', 'start', 'Started', time(started)) : null,
    done ? fact('task-ended', 'shipped', 'Ended', time(done)) : null,
    commit ? fact('task-commit', 'commit', 'Commit', h('code', {}, String(commit).slice(0, 10)), commit) : null,
    taskTokens(log, task),
  );
}

/**
 * How long a task was worked on: the sum of its executions that ended.
 * @param {any} task
 */
function workedFor(task) {
  return (task.executions ?? []).reduce((/** @type {number} */ sum, /** @type {any} */ run) => (run.ended ? sum + ms(run.ended) - ms(run.started) : sum), 0);
}

/**
 * What a task's row says at its right: that it waits on the person, when it started, or how long
 * it took.
 * @param {any} task
 * @param {any} waitsOn
 */
function taskMeta(task, waitsOn) {
  const state = task.version.body.state;
  if (waitsOn) return h('span', { class: 'row-meta is-waiting' }, 'Waits on you');
  if (state === 'active') {
    const started = task.executions?.at(-1)?.started ?? task.times?.started;
    return started ? h('span', { class: 'row-meta' }, icon('start'), h('time', { datetime: started }, when(started))) : null;
  }
  if (state === 'done') {
    const took = workedFor(task);
    return took ? h('span', { class: 'row-meta' }, length(took)) : null;
  }
  return state === 'dropped' ? h('span', { class: 'row-meta' }, 'Dropped') : null;
}

/**
 * The spec nodes `task` serves, each by its label and its name, a Requirement's or a Feature's
 * criteria folded beneath it; those the tree's specification does not hold, as from a branch not
 * merged yet, together in one line by their count.
 * @param {any} task
 * @param {Map<string, any>} nodes
 * @param {Links} links
 */
function servedNodes(task, nodes, links) {
  /** @type {string[]} */
  const keys = task.version.body.serves ?? [];
  const known = keys.filter((key) => nodes.has(key));
  const unknown = keys.filter((key) => !nodes.has(key));
  if (!keys.length) return null;
  return h(
    'section',
    { class: 'task-part task-serves' },
    stripHead('Serves', count(keys.length, 'node')),
    h(
      'ul',
      { class: 'task-nodes', 'aria-label': 'Serves' },
      known.map((key) => h('li', {}, links.node(nodes.get(key)), links.under(key, `${task.key}/serves/${key}`))),
      unknown.length
        ? h('li', { class: 'is-unknown', title: unknown.join('\n') }, `${unknown.length} ${unknown.length === 1 ? 'node' : 'nodes'} the tree's specification does not hold`)
        : null,
    ),
  );
}

/**
 * What a task opens to, each a part of its own: what it does with the nodes it serves, its facts
 * beside them, and its steps beneath both.
 * @param {any} log
 * @param {any} task
 * @param {{ nodes: Map<string, any>, links: Links }} spec
 * @param {any} waitsOn the question it waits on, where one does
 */
function taskBody(log, task, { nodes, links }, waitsOn) {
  const body = task.version.body;
  const steps = taskSteps(log, task.key, { name: 'steps', open: true });
  return h(
    'div',
    { class: 'row-body task-body', parts: true },
    h(
      'div',
      { class: 'task-about', parts: true },
      dropReason(body),
      links.words(markdown(body.detailHtml, body.detail, 'task-detail')),
      waitsOn ? h('p', { class: 'task-waits' }, 'Waits on the question ', h('strong', {}, waitsOn.version.body.header ?? waitsOn.version.body.prompt)) : null,
      servedNodes(task, nodes, links),
    ),
    taskFacts(log, task),
    steps ? h('div', { class: 'task-part task-took', parts: true }, stripHead('Steps', ''), steps) : null,
  );
}

/**
 * A task as a row of the list: folded to its title unless it is active, and opened on what it
 * does, the nodes it serves, who worked on it and the steps it took.
 * @param {any} log
 * @param {any} task
 * @param {{ nodes: Map<string, any>, links: Links }} spec
 * @param {any} waitsOn the question it waits on, where one does
 */
function taskItem(log, task, spec, waitsOn) {
  const body = task.version.body;
  return h(
    'li',
    { class: ['task-item', `state--${body.state}`, waitsOn ? 'is-waiting' : null], id: `block-${task.id}`, dataset: { key: task.key, kind: 'task' }, parts: true },
    h('span', { class: 'row-icon' }, icon(waitsOn ? 'pause' : TASK_ICONS[body.state] ?? 'circle')),
    kept.details(
      { path: `${task.key}/row`, open: body.state === 'active', yields: true },
      { class: 'row-fold', parts: true },
      h('summary', {}, h('span', { class: 'row-title' }, body.title), taskMeta(task, waitsOn)),
      taskBody(log, task, spec, waitsOn),
    ),
  );
}

/**
 * The plan's title, how many of the spec diff's criteria its tasks build, and its words, each
 * label of a node the spec diff's card lists leading there.
 * @param {any} plan
 * @param {Links} links
 */
function planWords(plan, links) {
  const covered = links.covered();
  return [h('h3', {}, plan.version.body.title), covered ? h('p', { class: 'plan-covers' }, `${covered}.`) : null, links.words(markdown(plan.version.body.html, undefined, 'plan-words'))];
}

/**
 * The plan as the first row of the list once the person decided it or before it is sent: folded
 * to its name, with who decided it and when.
 * @param {any} plan
 * @param {Links} links
 */
function planItem(plan, links) {
  const outcome = plan.outcome;
  const meta = outcome
    ? h(
        'span',
        { class: 'row-meta' },
        actor(outcome.act.by),
        h('span', { class: ['verdict', `verdict--${outcome.verdict}`] }, outcome.verdict === 'approved' ? 'Approved' : 'Rejected'),
        h('time', { datetime: outcome.act.at }, when(outcome.act.at)),
      )
    : h('span', { class: 'row-meta' }, 'Not sent yet');
  return h(
    'li',
    { class: ['task-item', 'plan-item', 'build-plan'], id: `block-${plan.id}`, dataset: { key: plan.key, kind: 'plan' } },
    h('span', { class: 'row-icon' }, icon('document')),
    kept.details(
      { path: `${plan.key}/plan`, open: false },
      { class: 'row-fold' },
      h('summary', {}, h('span', { class: 'row-title' }, 'The plan'), meta),
      h('div', { class: 'row-body' }, planWords(plan, links)),
    ),
  );
}

/**
 * The plan while it waits on the person: a card headed by what it waits on, when it was sent and
 * how many tasks it holds, its words, and the bar that approves or rejects it.
 * @param {any} log
 * @param {any} plan
 * @param {number} planned
 * @param {Links} links
 * @param {import('../../answers/answering.js').Where} where
 */
function planCard(log, plan, planned, links, where) {
  const sent = sentOf(log, plan);
  return h(
    'section',
    { class: ['plan-card', 'build-plan', 'is-waiting'], id: `block-${plan.id}`, dataset: { key: plan.key, kind: 'plan' }, parts: true },
    h(
      'header',
      { class: 'plan-card-head' },
      h('span', { class: 'plan-card-name' }, 'The build plan'),
      h('span', { class: 'plan-card-state' }, 'Waits on your approval'),
      sent ? h('span', { class: 'plan-card-fact' }, 'Sent at ', h('time', { datetime: sent.at }, when(sent.at))) : null,
      planned ? h('span', { class: 'plan-card-fact' }, `${planned} ${planned === 1 ? 'task' : 'tasks'}`) : null,
    ),
    h('div', { class: 'plan-card-body', parts: true }, planWords(plan, links)),
    decisionBar(log, plan, where),
  );
}

/**
 * The list of the tasks, headed by how many of the plan's are done, the plan its first row unless
 * the card above shows it.
 * @param {any} log
 * @param {any} assembly
 * @param {Set<string>} waiting
 * @param {Links} links
 * @param {any} plan the plan where the list shows it
 */
function tasksList(log, assembly, waiting, links, plan) {
  const { tasks, done, planned } = tasksOf(log);
  if (!tasks.length && !plan) return null;
  const spec = { nodes: nodesOf(assembly), links };
  const stageOf = new Map((log.stages ?? []).flatMap((/** @type {any} */ stage) => (stage.blocks ?? []).map((/** @type {any} */ block) => [block.key, stage])));
  return h(
    'section',
    { class: 'build-tasks strip', parts: true },
    stripHead('Tasks', `${done} of ${planned} done`),
    h(
      'ul',
      { class: 'task-list', parts: true },
      plan ? planItem(plan, links) : null,
      tasks.map((/** @type {any} */ task) => taskItem(log, task, spec, waitedOn(task, stageOf.get(task.key), waiting))),
    ),
    tasks.length ? null : h('p', { class: 'empty' }, 'The plan holds no task yet.'),
  );
}

/**
 * Build's record: the spec diff it works from, the plan, the tasks and the runs of its checks.
 * @param {any} log
 * @param {any} assembly
 * @param {Set<string>} waiting
 * @param {Links} links
 * @param {import('../../answers/answering.js').Where} where
 */
export function buildRecord(log, assembly, waiting, links, where) {
  const diff = assembly.specDiff;
  const runs = runsAtBuild(log);
  const plan = gatedBlock(log, 'plan-approved');
  const card = plan && standingOf(log, plan) === 'waiting';
  return h(
    'section',
    { class: 'station-part build-record', parts: true },
    h(
      'p',
      { class: 'works-from' },
      diff?.pinned
        ? ['Works from the specification pinned at the state root ', h('code', {}, String(diff.stateRoot).slice(0, 12)), diff.commit ? [' and the commit ', h('code', {}, String(diff.commit).slice(0, 10))] : null, '.']
        : 'No specification is pinned yet.',
    ),
    plan ? null : h('p', { class: 'empty' }, 'No plan is written yet.'),
    card ? planCard(log, plan, tasksOf(log).planned, links, where) : null,
    tasksList(log, assembly, waiting, links, card ? null : plan),
    runs.length
      ? h('section', { class: 'build-runs strip', parts: true }, stripHead('Checks', `${runs.length} ${runs.length === 1 ? 'run' : 'runs'}`), h('ul', { class: 'runs', parts: true }, runs.map(runItem)))
      : null,
  );
}
