// What an Assembly's graph shows at a time, worked out from what the line and the Gantt chart
// draw: each station as it stood, and each stage that had started at it with where its time had
// gone and a card for each thing worked on in it. A task is a card, and so is each type of
// subagent that worked for the stage, each wait on the person, and the stage's Loft runs and
// views together. An infinite time is now.

import { agentKey, count, length, ms } from '../../format.js';
import { blockTitle } from '../../activity/timeline.js';
import { lastRecord } from '../../activity/until.js';
import { stationsOf } from '../assembly.js';
import { CREW_STATES, crewOf, foremost, runsAt } from './subagents.js';

/**
 * @typedef {import('../assembly.js').Station} Station
 * @typedef {import('./subagents.js').Member} Member
 * @typedef {import('./subagents.js').CrewState} CrewState
 * @typedef {'task' | 'crew' | 'wait' | 'loft'} CardType
 * @typedef {{ type: CardType, key: string, id: string | null, title: string, state: string, sub: string,
 *   fix?: boolean, agents: Set<string>, detail: any }} Card
 * `id` names the block or the stage a pick of the card opens, and `agents` the subagents it stands for.
 * @typedef {'task' | 'subagent' | 'loft' | 'wait' | 'work'} Part
 * @typedef {{ key: string, id: string, title: string, station: string, status: string, from: number, to: number,
 *   split: Record<Part, number>, cards: Card[] }} GraphStage
 * @typedef {Station & { crew: Record<CrewState, number> }} GraphStation
 * @typedef {{ stations: GraphStation[], stages: GraphStage[] }} Model
 */

/** The parts of a stage's time, in the Gantt chart's words and the order a bar draws them. */
export const PARTS = /** @type {[Part, string][]} */ ([
  ['task', 'Active tasks'],
  ['subagent', 'Subagent runs'],
  ['loft', 'Loft runs'],
  ['wait', 'Waits on you'],
  ['work', 'Agent work'],
]);

/**
 * The time the Assembly `assembly` can be replayed over: from the start of its first cycle to the
 * last record of its Yard Log, never less than a second.
 * @param {any} log
 * @param {any} assembly
 */
export function spanOf(log, assembly) {
  const started = ms(assembly.cycles?.[0]?.started.at);
  const from = Number.isFinite(started) ? started : Date.now();
  return { from, to: Math.max(from + 1000, lastRecord(log) ?? from) };
}

/**
 * The part of `spans` that lies before `at`.
 * @template {{ from: number, to: number }} T
 * @param {T[]} spans
 * @param {number} at
 * @returns {T[]}
 */
function before(spans, at) {
  return spans.filter((span) => span.from <= at).map((span) => ({ ...span, to: Math.min(span.to, at) }));
}

/** How long each part of a stage's time took up to `at`. @param {any[]} segments @param {number} at */
function splitOf(segments, at) {
  const split = /** @type {Record<Part, number>} */ (Object.fromEntries(PARTS.map(([part]) => [part, 0])));
  for (const segment of before(segments, at)) split[/** @type {Part} */ (segment.kind)] += segment.to - segment.from;
  return split;
}

/** The subagent `by` names, as the runs name it, or none for a main agent. @param {any} by */
function subagent(by) {
  return by?.agent ? [agentKey({ host: 'claude-code', ...by })] : [];
}

/** Who a task is assigned to, as its card has room to say. @param {any} by */
function worker(by) {
  if (!by) return '';
  return by.agent ? `${by.agentType ?? 'subagent'} ${by.agent.slice(0, 8)}` : 'main agent';
}

/**
 * The state of a task at `at`: at work in one of its executions, done or dropped once it ended so,
 * or else open.
 * @param {any} task the Gantt chart's task
 * @param {string} written the state its block holds
 * @param {number} at
 */
function taskState(task, written, at) {
  if (at === Infinity) return written;
  if (task.active.some((/** @type {any} */ run) => run.from <= at && run.to > at)) return 'active';
  return (written === 'done' || written === 'dropped') && task.to <= at ? written : 'open';
}

/** A task's card. @param {any} task @param {any} block @param {number} at @returns {Card} */
function taskCard(task, block, at) {
  const body = block?.version.body ?? {};
  const active = before(task.active, at);
  const worked = active.reduce((all, run) => all + run.to - run.from, 0);
  return {
    type: 'task',
    key: task.key,
    id: task.id,
    title: task.title,
    state: taskState(task, body.state ?? 'open', at),
    sub: [worker(task.assignee), worked ? length(worked) : ''].filter(Boolean).join(' · '),
    fix: task.fix,
    agents: new Set([task.assignee, ...active.map((run) => /** @type {any} */ (run).assignee)].flatMap(subagent)),
    detail: { from: task.from, to: task.to, assignee: task.assignee, reason: body.reason, worked, executions: active.length },
  };
}

/**
 * A card for each type of subagent that worked for the stage `key`, so that a stage's tasks are
 * not lost among its helpers.
 * @param {string} key
 * @param {Member[]} members
 * @returns {Card[]}
 */
function crewCards(key, members) {
  return [...new Set(members.map((member) => member.type))].map((type) => {
    const alike = members.filter((member) => member.type === type);
    const runs = alike.reduce((all, member) => all + member.runs, 0);
    const took = alike.reduce((all, member) => all + member.took, 0);
    const running = alike.filter((member) => member.state === 'running').length;
    return {
      type: 'crew',
      key: `crew:${key}:${type}`,
      id: null,
      title: alike.length === 1 ? `${type} ${alike[0].id.slice(0, 8)}` : `${alike.length} ${type}`,
      state: foremost(alike.map((member) => member.state)),
      sub: [running ? `${running} running` : '', count(runs, 'run'), length(took)].filter(Boolean).join(' · '),
      agents: new Set(alike.map((member) => member.agent)),
      detail: { type, members: alike, runs, took },
    };
  });
}

/** The card of a wait on the person. @param {any} wait @param {string} stage @param {any} block @param {number} at @returns {Card} */
function waitCard(wait, stage, block, at) {
  const open = at === Infinity ? wait.open : wait.to > at;
  const took = Math.min(wait.to, at) - wait.from;
  return {
    type: 'wait',
    key: `wait:${wait.key}:${stage}`,
    id: wait.block,
    title: block ? blockTitle(block) : 'Waits on you',
    state: open ? 'waiting' : 'waited',
    sub: open ? `waits on you · ${length(took)}` : `waited ${length(took)}`,
    agents: new Set(),
    detail: { from: wait.from, took },
  };
}

/** The one card of a stage's Loft runs and views, where it has any. @param {any} row @param {number} at @returns {Card[]} */
function loftCards(row, at) {
  const runs = before(row.loft, at);
  const views = row.views.filter((/** @type {any} */ view) => view.at <= at);
  if (!runs.length && !views.length) return [];
  const failed = runs.filter((/** @type {any} */ run) => run.failed).length;
  return [
    {
      type: 'loft',
      key: `loft:${row.stage.key}`,
      id: row.stage.id,
      title: [runs.length ? count(runs.length, 'Loft run') : '', views.length ? count(views.length, 'Loft view') : ''].filter(Boolean).join(', '),
      state: failed ? 'failed' : 'ran',
      sub: failed ? `${failed} failed` : '',
      agents: new Set(),
      detail: { runs, views },
    },
  ];
}

/**
 * The stations of `assembly` as they stood at `at`, from the cycles that had started, the gates
 * that had passed and the returns that had been made by then.
 * @param {any} assembly
 * @param {number} at
 * @returns {Station[]}
 */
function stationsAt(assembly, at) {
  if (at === Infinity) return stationsOf(assembly);
  const was = (/** @type {{ at: string } | undefined} */ act) => act !== undefined && ms(act.at) <= at;
  const cycles = (assembly.cycles ?? []).filter((/** @type {any} */ cycle) => was(cycle.started)).map((/** @type {any} */ cycle) => (was(cycle.end?.act) ? cycle : { ...cycle, end: undefined }));
  const gates = (assembly.gates ?? []).map((/** @type {any} */ gate) => (was(gate.passed?.act) ? gate : { ...gate, state: 'not reached', passed: undefined }));
  const returns = (assembly.returns ?? []).filter((/** @type {any} */ back) => was(back.returned.act));
  return stationsOf({ ...assembly, cycles, gates, returns, station: cycles.at(-1)?.station, state: 'at work' });
}

/**
 * What the graph of `assembly`, whose Yard Log is `log`, shows at `at`: its stations, each with
 * the subagents that had worked for its stages, and the stages that had started, in that order.
 * @param {any} gantt the Gantt chart's model of `log`
 * @param {any} log
 * @param {any} assembly
 * @param {number} at
 * @returns {Model}
 */
export function modelOf(gantt, log, assembly, at) {
  /** @type {Map<string, any>} */
  const blocks = new Map((log?.stages ?? []).flatMap((/** @type {any} */ stage) => (stage.blocks ?? []).flatMap((/** @type {any} */ block) => [[block.key, block], [block.id, block]])));
  /** @type {Map<string, string>} */
  const stationOf = new Map((log?.stages ?? []).map((/** @type {any} */ stage) => [stage.key, stage.version.body.station]));
  const runs = runsAt(log, at);
  const started = (/** @type {{ from: number }} */ item) => item.from <= at;
  const stages = gantt.lanes
    .flatMap((/** @type {any} */ lane) => lane.rows)
    .filter((/** @type {any} */ row) => started(row.stage))
    .sort((/** @type {any} */ a, /** @type {any} */ b) => a.stage.from - b.stage.from)
    .map((/** @type {any} */ row) => ({
      ...row.stage,
      station: stationOf.get(row.stage.key),
      status: row.stage.to <= at || at === Infinity ? row.stage.status : 'active',
      to: Math.min(row.stage.to, at),
      split: splitOf(row.segments, at),
      cards: [
        ...row.tasks.filter(started).map((/** @type {any} */ task) => taskCard(task, blocks.get(task.key), at)),
        ...crewCards(row.stage.key, crewOf(runs.filter((run) => run.stage === row.stage.key))),
        ...row.submissions.filter(started).map((/** @type {any} */ wait) => waitCard(wait, row.stage.key, blocks.get(wait.block), at)),
        ...loftCards(row, at),
      ],
    }));
  const stations = stationsAt(assembly, at).map((station) => {
    const crew = crewOf(runs.filter((run) => stationOf.get(run.stage ?? '') === station.id));
    return { ...station, crew: /** @type {Record<CrewState, number>} */ (Object.fromEntries(CREW_STATES.map((state) => [state, crew.filter((member) => member.state === state).length]))) };
  });
  return { stations, stages };
}
