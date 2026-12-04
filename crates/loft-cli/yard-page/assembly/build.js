// Build's record: the spec diff it works from, the plan and where it stands, a row for each task
// of the plan, with how many of them are done, and the runs of its checks. A task shows its state,
// the agent that worked on it, the spec nodes it serves by their labels, the commit that completed
// it and the tokens it took, and a task paused by a question the question it waits on.

import { h, markdown } from '../dom.js';
import { assignee, length, when } from '../format.js';
import { gatedBlock, nodesOf, runsAtBuild, standingOf, tasksOf, waitedOn } from './records.js';
import { named } from '../loft/index.js';
import { countWords } from './cycle.js';
import { verdictLine } from './documents.js';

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
 * The tokens a task took, as the page server summed them.
 * @param {any} log
 * @param {string} key
 */
function taskTokens(log, key) {
  return countWords((log.tokenSums?.tasks ?? []).find((/** @type {any} */ each) => each.task === key)?.tokens);
}

/**
 * A row of the tasks.
 * @param {any} log
 * @param {any} task
 * @param {Map<string, any>} nodes
 * @param {any} waitsOn
 */
function taskRow(log, task, nodes, waitsOn) {
  const body = task.version.body;
  const serves = (body.serves ?? []).map((/** @type {string} */ key) => nodes.get(key) ?? { key, label: null, name: key });
  const worker = body.assignee ?? task.executions?.at(-1)?.assignee;
  return h(
    'tr',
    { class: ['task-row', `state--${body.state}`], dataset: { key: task.key } },
    h('td', {}, h('span', { class: ['state', `state--${body.state}`] }, body.state)),
    h('th', { scope: 'row' }, body.title, waitsOn ? h('p', { class: 'task-waits' }, 'Waits on the question ', h('strong', {}, waitsOn.version.body.header ?? waitsOn.version.body.prompt)) : null),
    h('td', { class: 'task-agent' }, worker ? assignee(worker) : 'none yet'),
    h('td', { class: 'task-nodes' }, serves.length ? h('ul', {}, serves.map((/** @type {any} */ node) => h('li', {}, named(node)))) : '—'),
    h('td', { class: 'task-commit' }, body.commit ? h('code', { title: body.commit }, String(body.commit).slice(0, 10)) : '—'),
    h('td', { class: 'task-tokens' }, taskTokens(log, task.key)),
  );
}

/**
 * The tasks of the plan, with how many are done.
 * @param {any} log
 * @param {any} assembly
 * @param {Set<string>} waiting
 */
function tasksTable(log, assembly, waiting) {
  const { tasks, done, planned } = tasksOf(log);
  if (!tasks.length) return h('p', { class: 'empty' }, 'The plan holds no task yet.');
  const nodes = nodesOf(assembly);
  const stageOf = new Map((log.stages ?? []).flatMap((/** @type {any} */ stage) => (stage.blocks ?? []).map((/** @type {any} */ block) => [block.key, stage])));
  return h(
    'section',
    { class: 'build-tasks' },
    h('h3', {}, `Tasks: ${done} of ${planned} done`),
    h(
      'div',
      { class: 'table-wrap' },
      h(
        'table',
        { class: 'tasks-table' },
        h('thead', {}, h('tr', {}, ['State', 'Task', 'Agent', 'Serves', 'Commit', 'Tokens'].map((word) => h('th', { scope: 'col' }, word)))),
        h('tbody', {}, tasks.map((task) => taskRow(log, task, nodes, waitedOn(task, stageOf.get(task.key), waiting)))),
      ),
    ),
  );
}

/**
 * Build's record: the spec diff it works from, the plan, the tasks and the runs of its checks.
 * @param {any} log
 * @param {any} assembly
 * @param {Set<string>} waiting
 */
export function buildRecord(log, assembly, waiting) {
  const plan = gatedBlock(log, 'plan-approved');
  const diff = assembly.specDiff;
  const runs = runsAtBuild(log);
  return h(
    'section',
    { class: 'station-part build-record' },
    h(
      'p',
      { class: 'works-from' },
      diff?.pinned
        ? ['Works from the spec diff pinned at the state root ', h('code', {}, String(diff.stateRoot).slice(0, 12)), diff.commit ? [' and the commit ', h('code', {}, String(diff.commit).slice(0, 10))] : null, '.']
        : 'No spec diff is pinned yet.',
    ),
    plan
      ? h('section', { class: 'build-plan' }, h('h3', {}, 'The plan: ', plan.version.body.title), h('p', {}, standingOf(log, plan) === 'waiting' ? 'Waits on your approval.' : verdictLine(plan.outcome)), markdown(plan.version.body.html, undefined, 'plan-words'))
      : h('p', { class: 'empty' }, 'No plan is written yet.'),
    tasksTable(log, assembly, waiting),
    h('section', { class: 'build-runs' }, h('h3', {}, 'Runs of its checks'), runs.length ? h('ul', { class: 'runs' }, runs.map(runItem)) : h('p', { class: 'empty' }, 'No check has run yet.')),
  );
}
