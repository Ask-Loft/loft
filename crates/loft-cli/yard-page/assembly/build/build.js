// Build's record: the spec diff it works from; the plan, drawn while it waits on the person as a
// card that ends in the bar that approves or rejects it in place; the list of the tasks that stand
// in the cycle shown, headed by how many of them are done, the plan's rows first, or where no task
// stands there, that none does; and its checks by their runs in that cycle.
// A row of the list shows its state by an icon, its title, folded to it unless an agent is
// at work on it, and at its right how long it took, when it started or that it waits on the
// person. Opened, a task shows what it does, dropped, why, and paused by a question, the question it
// waits on, then the spec nodes it serves by their labels, each leading to its row of the spec
// diff; beside them its facts, the agent that worked on it, when it started and ended, the commit
// that completed it and the tokens it took; and beneath both the steps those tokens went to.

import { h, markdown } from '../../dom.js';
import { assignee, count, length, ms, when, worker } from '../../format.js';
import { actor } from '../../agents.js';
import * as kept from '../../drawing/kept.js';
import { approvedBy, buildTasks, checksAtBuild, gatedBlock, nodesOf, planAt, planNow, sentOf, standingOf, tasksOf, unfinishedTasks, waitedOn } from '../records.js';
import { dropReason } from '../../activity/blocks.js';
import { icon } from '../../drawing/icons.js';
import { stripHead } from '../../drawing/strip.js';
import { timed } from '../../drawing/time.js';
import { countWords, totalOf } from '../head/figures.js';
import { decisionBar } from '../../activity/decision-bar.js';
import { checksPart } from '../checks.js';
import { heldBy } from '../documents.js';
import { TASK_ICONS } from './criteria.js';
import { taskSteps, tokensOf } from './steps.js';

/**
 * @typedef {import('./criteria.js').Links} Links
 * @typedef {import('../records.js').PlanVersion} PlanVersion
 * @typedef {{ station: import('../assembly.js').Station, cycle: import('../assembly.js').Cycle | undefined }} Shown
 * The station whose record is drawn and its cycle shown, whose tasks alone the record lists.
 */

/** Why a task that ended can have no tokens, which its agent's own requests alone give it. */
const UNCOUNTED = 'No request was counted of the agent that made this task active, under the id it gave Yard Log';

/** Why a main's task for a sub-assembly can give no tokens here. */
const UNREAD = "No worktree here holds the sub-assembly's Yard Log, and the Yard home keeps no record of it shipped";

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
 * A main's whole intent's row of the sub-assembly its task `task` is for, where its counts were
 * read; none for any other task.
 * @param {any} log
 * @param {any} task
 */
function subRow(log, task) {
  const number = task.version.body.subAssembly;
  return number === undefined ? undefined : (log.tokenSums?.intent?.subAssemblies ?? []).find((/** @type {any} */ row) => row.number === number);
}

/**
 * The tokens a task took, as the page server summed them: a main's task for a sub-assembly the
 * sub-assembly's total, or where its counts could not be read, that they were not read here; of
 * any other task that ended with none counted, that none were, since none will be.
 * @param {any} log
 * @param {any} task
 */
function taskTokens(log, task) {
  const sub = task.version.body.subAssembly !== undefined;
  const sums = sub ? subRow(log, task)?.tokens : tokensOf(log, task.key);
  if (sums) return fact('task-tokens', 'tokens', 'Tokens', [totalOf(sums), h('span', { class: 'sr-only' }, `: ${countWords(sums)}`)], countWords(sums));
  const unread = sub && (log.tokenSums?.intent?.unread ?? []).some((/** @type {any} */ each) => each.number === task.version.body.subAssembly);
  if (unread) return fact('task-tokens', 'tokens', 'Tokens', 'not read here', UNREAD);
  return ended(task) && !sub ? fact('task-tokens', 'tokens', 'Tokens', 'no tokens counted', UNCOUNTED) : fact('task-tokens', 'tokens', 'Tokens', countWords(undefined));
}

/**
 * Who worked on a main's task for a sub-assembly: the sub-assembly, by its number and its name,
 * and its sessions, where its counts were read.
 * @param {any} log
 * @param {any} task
 */
function subWorker(log, task) {
  const number = task.version.body.subAssembly;
  const row = subRow(log, task);
  const name = row?.name ?? (log.yardLog?.assembly?.subAssemblies ?? []).find((/** @type {any} */ sub) => sub.number === number)?.name;
  const sessions = (row?.sessions ?? []).map((/** @type {any} */ session) => String(session.session).slice(0, 8));
  const who = `Sub-assembly ${number}${name ? `. ${name}` : ''}`;
  return fact(
    'task-agent',
    'assembly',
    'Agent',
    [h('span', { class: 'who' }, who), sessions.length ? [' · ', h('span', { class: 'sub-sessions' }, `sessions ${sessions.join(', ')}`)] : null],
    sessions.length ? `${who}, in its sessions ${sessions.join(', ')}` : who,
  );
}

/**
 * The agent that worked on a task: a main's task for a sub-assembly names the sub-assembly; any
 * other its assignee, or where it has none the one that made it active last, or that wrote it
 * done where none did.
 * @param {any} log
 * @param {any} task
 */
function taskAgent(log, task) {
  if (task.version.body.subAssembly !== undefined) return subWorker(log, task);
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
  return h(
    'ul',
    { class: 'task-facts', 'aria-label': 'Facts' },
    taskAgent(log, task),
    started ? fact('task-started', 'start', 'Started', timed(started)) : null,
    done ? fact('task-ended', 'shipped', 'Ended', timed(done)) : null,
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
        ? h('li', { class: 'is-unknown', title: unknown.join('\n') }, `${count(unknown.length, 'node')} the tree's specification does not hold`)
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
 * A version of the plan: its title, for the plan as it stands now how many of the spec diff's
 * criteria its tasks build, which none tells of an earlier version, and its words, each label of a
 * node the spec diff's card lists leading there.
 * @param {any} version
 * @param {Links} links
 * @param {boolean} current whether this is the plan as it stands now
 */
function planWords(version, links, current) {
  const covered = current ? links.covered() : null;
  return [h('h3', {}, version.body.title), covered ? h('p', { class: 'plan-covers' }, `${covered}.`) : null, links.words(markdown(version.body.html, undefined, 'plan-words'))];
}

/**
 * A version of the plan as a row of the list, titled `title`: folded to its name, with who decided
 * it and when, or `undecided` where no verdict stands on it. The row of the plan as it stands now
 * alone holds its block's anchor, unless its card does.
 * @param {import('../records.js').PlanVersion} shown
 * @param {string} title
 * @param {{ now: import('../records.js').PlanVersion, card: boolean, links: Links, undecided?: string }} drawn
 */
function planRow({ block, version, decided }, title, { now, card, links, undecided = 'Not sent yet' }) {
  const meta = decided
    ? h(
        'span',
        { class: 'row-meta' },
        actor(decided.act.by),
        h('span', { class: ['verdict', `verdict--${decided.verdict}`] }, decided.verdict === 'approved' ? 'Approved' : 'Rejected'),
        h('time', { datetime: decided.act.at }, when(decided.act.at)),
      )
    : h('span', { class: 'row-meta' }, undecided);
  const current = version.key === now.version.key;
  return h(
    'li',
    { class: ['task-item', 'plan-item', 'build-plan'], id: current && !card ? `block-${block.id}` : null, dataset: { key: block.key, kind: 'plan', version: version.key } },
    h('span', { class: 'row-icon' }, icon('document')),
    kept.details(
      { path: current ? `${block.key}/plan` : `${version.key}/plan`, open: false },
      { class: 'row-fold' },
      h('summary', {}, h('span', { class: 'row-title' }, title), meta),
      h('div', { class: 'row-body' }, planWords(version, links, current)),
    ),
  );
}

/**
 * The rows of the plan in the list of `cycle` of Build, the station `station`. Where Build has had
 * more than one cycle: the plan the cycle started from, the version approved last before it began,
 * and the plan it ended with, the version approved last by its end, or for the cycle under way the
 * plan as it stands now, which its card stands for while it waits; one row where the two are one
 * version. An ended cycle also shows the plan as it stood at its end where no other row shows that
 * version, such as one the person rejected, and Build's last cycle, once ended, the plan as it
 * stands now where that is not the plan it ended with, so that no plan is lost from the record.
 * Else the plan as it stands now, unless its card shows it.
 * @param {any} log
 * @param {import('../assembly.js').Station} station
 * @param {import('../assembly.js').Cycle | undefined} cycle
 * @param {boolean} card whether the plan waits on the person, so that its card shows it as it stands now
 * @param {Links} links
 */
function planRows(log, station, cycle, card, links) {
  const now = planNow(log);
  if (!now) return [];
  const drawn = { now, card, links };
  if (station.cycles.length < 2 || !cycle) return card ? [] : [planRow(now, 'The plan', drawn)];
  const isOne = (/** @type {PlanVersion | undefined} */ one, /** @type {PlanVersion | undefined} */ other) => one?.version.key === other?.version.key;
  const start = approvedBy(log, cycle.started.at);
  const last = cycle.end ? approvedBy(log, cycle.end.act.at) : card ? undefined : now;
  const later = cycle.end && cycle === station.cycles.at(-1) && !card && !isOne(now, last) ? now : undefined;
  const stood = cycle.end ? planAt(log, cycle.end.act.at) : undefined;
  const apart = stood && ![start, last, later].some((shown) => isOne(shown, stood)) ? stood : undefined;
  const ended = later || apart ? 'The plan it ended with' : 'The plan';
  const rows = [];
  if (start && last && isOne(start, last)) {
    rows.push(planRow(start, ended, drawn));
  } else {
    // Where both differ, `last` stands beneath it, or the card does while the plan waits.
    if (start) rows.push(planRow(start, 'The plan it started from', drawn));
    if (last) rows.push(planRow(last, start ? (cycle.end ? 'The plan it ended with' : 'The plan now') : ended, drawn));
  }
  if (apart) rows.push(planRow(apart, 'The plan as it stood at its end', { ...drawn, undecided: 'Not decided by then' }));
  if (later) rows.push(planRow(later, 'The plan now', drawn));
  return rows;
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
    h('div', { class: 'plan-card-body', parts: true }, planWords(plan.version, links, true)),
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
 * @param {{ shown: boolean, rows: HTMLElement[] }} written whether Build has a plan or a task in any cycle, and the rows of the plan in the list
 * @param {ReturnType<typeof tasksOf>} listed the tasks of the cycle shown
 * @param {boolean} several whether Build has had more than one cycle
 */
function tasksList(log, assembly, waiting, links, { shown, rows }, { tasks, done, planned }, several) {
  if (!shown) return null;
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
 * and ended with, the tasks that stand in that cycle and its checks by their runs in it. The card
 * of a plan that waits on the person counts Build's tasks that are neither done nor dropped,
 * whichever cycle is shown.
 * @param {any} log
 * @param {any} assembly
 * @param {Set<string>} waiting
 * @param {Links} links
 * @param {import('../../answers/answering.js').Where} where
 * @param {Shown} shown
 */
export function buildRecord(log, assembly, waiting, links, where, { station, cycle }) {
  const diff = assembly.specDiff;
  const plan = gatedBlock(log, 'plan-approved');
  const card = Boolean(plan) && standingOf(log, plan) === 'waiting';
  const rows = planRows(log, station, cycle, card, links);
  // While the plan waits, the rows of the cycle under way stand above its card, which is the plan
  // as it stands now; an ended cycle's stay in its list, apart from the plan that waits.
  const above = card && !cycle?.end;
  return h(
    'section',
    { class: 'station-part build-record', parts: true },
    h(
      'p',
      { class: 'works-from' },
      diff?.pinned ? ['Works from the specification pinned at the state root ', h('code', {}, String(diff.stateRoot).slice(0, 12)), heldBy(diff), '.'] : 'No specification is pinned yet.',
    ),
    plan ? null : h('p', { class: 'empty' }, 'No plan is written yet.'),
    above && rows.length ? h('ul', { class: 'task-list plan-rows', parts: true }, rows) : null,
    card ? planCard(log, plan, unfinishedTasks(log), links, where) : null,
    tasksList(log, assembly, waiting, links, { shown: Boolean(plan) || buildTasks(log).length > 0, rows: above ? [] : rows }, tasksOf(log, station, cycle), station.cycles.length > 1),
    checksPart(log, 'build', checksAtBuild(log, station, cycle)),
  );
}
