// Build's record: the spec diff it works from; the plan, drawn while it waits on the person as a
// card that ends in the bar that approves or rejects it in place; the list of the tasks that stand
// in the cycle shown, headed by how many of them are done, the plan its first row once decided,
// or where no task stands there, that none does; and the runs of its
// checks. A row of the list shows its state by an icon, its title, folded to it unless an agent is
// at work on it, and at its right how long it took, when it started or that it waits on the
// person. Opened, a task shows what it does, the spec nodes it serves by their labels, each
// leading to its row of the spec diff, the agent that worked on it, the commit that completed it,
// the tokens it took with the steps they went to and, paused by a question, the question it waits
// on; dropped, why.

import { h, markdown } from '../../dom.js';
import { assignee, length, ms, when, who, worker } from '../../format.js';
import { actor } from '../../agents.js';
import * as kept from '../../drawing/kept.js';
import { approvedBy, buildTasks, gatedBlock, nodesOf, planNow, runsIn, sentOf, standingOf, tasksOf, unfinishedTasks, waitedOn } from '../records.js';
import { dropReason } from '../../activity/blocks.js';
import { icon } from '../../drawing/icons.js';
import { countWords } from '../head/figures.js';
import { decisionBar } from '../../activity/decision-bar.js';
import { TASK_ICONS } from './criteria.js';
import { taskSteps, tokensOf } from './steps.js';

/**
 * @typedef {import('./criteria.js').Links} Links
 * @typedef {{ station: import('../assembly.js').Station, cycle: import('../assembly.js').Cycle | undefined }} Shown
 * The station whose record is drawn and its cycle shown, whose tasks alone the record lists.
 */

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
 * The tokens a task took, as the page server summed them; of one that ended with none counted,
 * that none were, since none will be.
 * @param {any} log
 * @param {any} task
 */
function taskTokens(log, task) {
  const sums = tokensOf(log, task.key);
  return !sums && ended(task) ? h('span', { class: 'task-tokens', title: UNCOUNTED }, 'no tokens counted') : h('span', { class: 'task-tokens' }, countWords(sums));
}

/**
 * The agent that worked on a task: its assignee, or where it has none the one that made it active
 * last, or that wrote it done where none did.
 * @param {any} task
 */
function taskAgent(task) {
  const { body, act } = task.version;
  const by = body.assignee ?? task.executions?.at(-1)?.by ?? (body.state === 'done' ? act.by : undefined);
  return by ? h('span', { class: 'task-agent', title: assignee(by) }, actor(by, worker(by))) : h('span', { class: 'task-agent' }, 'no agent yet');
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
    'ul',
    { class: 'task-nodes' },
    known.map((key) => h('li', {}, links.node(nodes.get(key)), links.under(key, `${task.key}/serves/${key}`))),
    unknown.length
      ? h('li', { class: 'is-unknown', title: unknown.join('\n') }, `${unknown.length} ${unknown.length === 1 ? 'node' : 'nodes'} the tree's specification does not hold`)
      : null,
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
function taskItem(log, task, { nodes, links }, waitsOn) {
  const body = task.version.body;
  return h(
    'li',
    { class: ['task-item', `state--${body.state}`, waitsOn ? 'is-waiting' : null], id: `block-${task.id}`, dataset: { key: task.key, kind: 'task' }, parts: true },
    h('span', { class: 'row-icon' }, icon(waitsOn ? 'pause' : TASK_ICONS[body.state] ?? 'circle')),
    kept.details(
      { path: `${task.key}/row`, open: body.state === 'active', yields: true },
      { class: 'row-fold', parts: true },
      h('summary', {}, h('span', { class: 'row-title' }, body.title), taskMeta(task, waitsOn)),
      h(
        'div',
        { class: 'row-body', parts: true },
        dropReason(body),
        links.words(markdown(body.detailHtml, body.detail, 'task-detail')),
        waitsOn ? h('p', { class: 'task-waits' }, 'Waits on the question ', h('strong', {}, waitsOn.version.body.header ?? waitsOn.version.body.prompt)) : null,
        servedNodes(task, nodes, links),
        h(
          'p',
          { class: 'task-facts' },
          taskAgent(task),
          body.commit ? h('span', { class: 'task-commit', title: body.commit }, 'commit ', h('code', {}, String(body.commit).slice(0, 10))) : null,
          taskTokens(log, task),
        ),
        taskSteps(log, task.key, { name: 'steps', open: true }),
      ),
    ),
  );
}

/**
 * A version of the plan: its title, how many of the spec diff's criteria its tasks build, and its
 * words, each label of a node the spec diff's card lists leading there.
 * @param {any} version
 * @param {Links} links
 */
function planWords(version, links) {
  const covered = links.covered();
  return [h('h3', {}, version.body.title), covered ? h('p', { class: 'plan-covers' }, `${covered}.`) : null, links.words(markdown(version.body.html, undefined, 'plan-words'))];
}

/**
 * A version of the plan as a row of the list, titled `title`, once the person decided it or before
 * it is sent: folded to its name, with who decided it and when. The row of its block's current
 * version alone holds the block's anchor.
 * @param {import('../records.js').PlanVersion} shown
 * @param {string} title
 * @param {Links} links
 */
function planRow({ block, version, decided }, title, links) {
  const meta = decided
    ? h(
        'span',
        { class: 'row-meta' },
        icon('person'),
        h('span', { class: 'who' }, who(decided.act.by)),
        h('span', { class: ['verdict', `verdict--${decided.verdict}`] }, decided.verdict === 'approved' ? 'Approved' : 'Rejected'),
        h('time', { datetime: decided.act.at }, when(decided.act.at)),
      )
    : h('span', { class: 'row-meta' }, 'Not sent yet');
  const current = version.key === block.version.key;
  return h(
    'li',
    { class: ['task-item', 'plan-item', 'build-plan'], id: current ? `block-${block.id}` : null, dataset: { key: block.key, kind: 'plan', version: version.key } },
    h('span', { class: 'row-icon' }, icon('document')),
    kept.details(
      { path: current ? `${block.key}/plan` : `${version.key}/plan`, open: false },
      { class: 'row-fold' },
      h('summary', {}, h('span', { class: 'row-title' }, title), meta),
      h('div', { class: 'row-body' }, planWords(version, links)),
    ),
  );
}

/**
 * The rows of the plan in the list of `cycle` of Build, the station `station`. Where Build has had
 * more than one cycle: the plan the cycle started from, the version approved last before it began,
 * and the plan it ended with, the version approved last by its end, or for the cycle under way the
 * plan as it stands now, which its card stands for while it waits; one row where the two are one
 * version. Else the plan as it stands now, unless its card stands above.
 * @param {any} log
 * @param {import('../assembly.js').Station} station
 * @param {import('../assembly.js').Cycle | undefined} cycle
 * @param {boolean} card whether the card of the plan that waits stands above
 * @param {Links} links
 */
function planRows(log, station, cycle, card, links) {
  const now = planNow(log);
  if (!now) return [];
  if (station.cycles.length < 2 || !cycle) return card ? [] : [planRow(now, 'The plan', links)];
  const start = approvedBy(log, cycle.started.at);
  const last = cycle.end ? approvedBy(log, cycle.end.act.at) : card ? undefined : now;
  if (start && last && start.version.key === last.version.key) return [planRow(start, 'The plan', links)];
  return [
    start ? planRow(start, last || card ? 'The plan it started from' : 'The plan', links) : null,
    last ? planRow(last, start ? (cycle.end ? 'The plan it ended with' : 'The plan now') : 'The plan', links) : null,
  ];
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
      h('span', { class: 'plan-card-fact' }, `${planned} ${planned === 1 ? 'task' : 'tasks'}`),
    ),
    h('div', { class: 'plan-card-body', parts: true }, planWords(plan.version, links)),
    decisionBar(log, plan, where),
  );
}

/**
 * The list of the tasks that stand in the cycle shown, headed by how many of them are done, the
 * rows of the plan first: none where Build has neither a plan nor a task in any cycle. Where no
 * task stands in the cycle shown, the list says so: that no task stands in this cycle where Build
 * has had more than one, else that the plan holds none yet.
 * @param {any} log
 * @param {any} assembly
 * @param {Set<string>} waiting
 * @param {Links} links
 * @param {{ plan: any, rows: (HTMLElement | null)[], any: boolean }} written the plan, where one is written, its rows in the list, and whether Build has a task in any cycle
 * @param {ReturnType<typeof tasksOf>} listed the tasks of the cycle shown
 * @param {boolean} several whether Build has had more than one cycle
 */
function tasksList(log, assembly, waiting, links, { plan, rows, any }, { tasks, done, planned }, several) {
  if (!tasks.length && !plan && !any) return null;
  const spec = { nodes: nodesOf(assembly), links };
  const stageOf = new Map((log.stages ?? []).flatMap((/** @type {any} */ stage) => (stage.blocks ?? []).map((/** @type {any} */ block) => [block.key, stage])));
  return h(
    'section',
    { class: 'build-tasks strip', parts: true },
    stripHead('Tasks', `${done} of ${planned} done`),
    h(
      'ul',
      { class: 'task-list', parts: true },
      rows,
      tasks.map((/** @type {any} */ task) => taskItem(log, task, spec, waitedOn(task, stageOf.get(task.key), waiting))),
    ),
    tasks.length ? null : h('p', { class: 'empty' }, several ? 'No task stands in this cycle.' : 'The plan holds no task yet.'),
  );
}

/**
 * Build's record for the cycle shown: the spec diff it works from, the plan the cycle started from
 * and ended with, the tasks that stand in that cycle and the runs of its checks that started in it.
 * The card of a plan that waits on the person counts Build's tasks that are neither done nor
 * dropped, whichever cycle is shown.
 * @param {any} log
 * @param {any} assembly
 * @param {Set<string>} waiting
 * @param {Links} links
 * @param {import('../../answers/answering.js').Where} where
 * @param {Shown} shown
 */
export function buildRecord(log, assembly, waiting, links, where, { station, cycle }) {
  const diff = assembly.specDiff;
  const runs = runsIn(log, station, cycle);
  const plan = gatedBlock(log, 'plan-approved');
  const card = Boolean(plan) && standingOf(log, plan) === 'waiting';
  const rows = planRows(log, station, cycle, card, links);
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
    card ? planCard(log, plan, unfinishedTasks(log), links, where) : null,
    tasksList(log, assembly, waiting, links, { plan, rows, any: buildTasks(log).length > 0 }, tasksOf(log, station, cycle), station.cycles.length > 1),
    runs.length
      ? h('section', { class: 'build-runs strip', parts: true }, stripHead('Checks', `${runs.length} ${runs.length === 1 ? 'run' : 'runs'}`), h('ul', { class: 'runs', parts: true }, runs.map(runItem)))
      : null,
  );
}
