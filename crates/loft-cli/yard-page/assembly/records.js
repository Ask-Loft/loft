// What an Assembly's station records show, worked out from its Yard Log as the page server gives
// it: the blocks that serve its gates and where each stands, each version of a block sent for
// approval with the verdict that decided it, a cycle's blocks and pauses, Build's tasks, QA's
// checks and issues, and its spec nodes by their labels. The page counts here, and sums nothing:
// every sum of tokens is the page server's.

import { ms } from '../format.js';
import { assemblyOf, stagesAt } from './assembly.js';
import { blocksByKey, decidedVersions, openSubmissions } from '../activity/yard-log.js';

/**
 * @typedef {import('../activity/yard-log.js').Block} Block
 * @typedef {'unwritten' | 'drafted' | 'waiting' | 'approved' | 'rejected'} Standing
 */

/**
 * The block that serves `gate`, the latest written where several do; for a sub-assembly that wrote
 * none of spec approved, the main's spec diff it took its part from; none before one is written.
 * @param {any} log
 * @param {string} gate
 * @returns {Block | undefined}
 */
export function gatedBlock(log, gate) {
  return [...blocksByKey(log).values()].filter((block) => block.version?.body?.gate === gate).at(-1) ?? takenBlock(log, gate);
}

/**
 * The main's spec diff, approved by the person, as the block that serves the gate spec approved of
 * the sub-assembly whose Yard Log is `log`, its answer numbered by the sub-assembly's own aims;
 * none for another gate, nor for an Assembly that took no part from a main.
 * @param {any} log
 * @param {string} gate
 * @returns {Block | undefined}
 */
function takenBlock(log, gate) {
  const took = gate === 'spec-approved' ? assemblyOf(log)?.took : null;
  if (!took) return undefined;
  const { block, act, title, answers, open } = took.approval;
  const version = { key: block, number: 1, act, body: { title, gate, answers, open } };
  return /** @type {Block} */ ({ key: block, id: 'spec', kind: 'approval', version, versions: [version], versionCount: 1, responses: [], outcome: { verdict: 'approved', act } });
}

/**
 * Where the main Assembly of the sub-assembly whose Yard Log is `log` holds what passes its `gate`:
 * the main's key and the person's act that agreed its intent, or approved its spec diff, the latest
 * that holds the sub-assembly's part; none for an Assembly that is no sub-assembly.
 * @param {any} log
 * @param {string} gate
 * @returns {{ main: string, name: string, act: any } | undefined}
 */
export function acceptedInMain(log, gate) {
  const assembly = assemblyOf(log);
  const took = assembly?.took;
  const passed = (assembly?.gates ?? []).find((/** @type {any} */ each) => each.id === gate)?.passed;
  const main = passed?.main ?? (gate === 'spec-approved' ? took?.main.key : undefined);
  if (!main) return undefined;
  const act = gate === 'spec-approved' && took ? took.approval.act : passed.act;
  return { main, name: took?.main.key === main ? (took.main.name ?? took.main.branch) : `Assembly ${main.slice(-6)}`, act };
}

/**
 * Each version of the blocks written to reach `gate`, the latest first, numbered through them all
 * in the order they were written, with the block it is a version of and the verdict on it, or that
 * the agent withdrew it. An agent that is rejected may revise its block or write another, so a
 * round may stand in either.
 * @param {any} log
 * @param {string} gate
 * @returns {{ number: number, block: Block, version: any, decided?: any, withdrawn: boolean }[]}
 */
export function versionsFor(log, gate) {
  return [...blocksByKey(log).values()]
    .filter((block) => block.version?.body?.gate === gate)
    .flatMap((block) => {
      const versions = decidedVersions(block).reverse();
      return versions.map((each, index) => ({ ...each, block, withdrawn: !each.decided && withdrawnIn(log, block, each.version, versions[index + 1]?.version) }));
    })
    .map((each, index) => ({ ...each, number: index + 1 }))
    .reverse();
}

/**
 * Whether the agent withdrew what it sent last while `block` stood at `version`, before it wrote
 * the version `next`.
 * @param {any} log
 * @param {Block} block
 * @param {any} version
 * @param {any} [next]
 */
function withdrawnIn(log, block, version, next) {
  const from = version.act?.revision ?? 0;
  const to = next?.act?.revision ?? Infinity;
  const last = (log.sent ?? [])
    .filter((/** @type {any} */ submission) => submission.blocks.includes(block.key))
    .filter((/** @type {any} */ submission) => {
      const sent = submission.changes?.find((/** @type {any} */ change) => change.what === 'sent')?.act.revision ?? -1;
      return sent >= from && sent < to;
    })
    .at(-1);
  return Boolean(last?.changes.some((/** @type {any} */ change) => change.what === 'withdrawn'));
}

/**
 * Each version of a block sent to reach `gate`, in the order they were sent, with the verdict on
 * it: the version its block stood at when the submission was sent, which may follow drafts the
 * agent never sent.
 * @param {any} log
 * @param {string} gate
 * @returns {{ number: number, decided?: any }[]}
 */
export function versionsSent(log, gate) {
  const blocks = blocksByKey(log);
  return (log.sent ?? []).flatMap((/** @type {any} */ submission) => {
    const keys = /** @type {string[]} */ (submission.blocks);
    const block = keys.map((key) => blocks.get(key)).find((each) => each?.version?.body?.gate === gate);
    if (!block) return [];
    const sent = submission.changes?.find((/** @type {any} */ change) => change.what === 'sent')?.act.revision ?? Infinity;
    // The latest version comes first.
    const versions = decidedVersions(block);
    const { version, decided } = versions.find((each) => (each.version.act?.revision ?? 0) <= sent) ?? versions[versions.length - 1];
    return [{ number: version.number, decided }];
  });
}

/**
 * When the block's current version was sent, where an open submission holds it.
 * @param {any} log
 * @param {Block | undefined} block
 */
export function sentOf(log, block) {
  if (!block) return undefined;
  return openSubmissions(log).find((submission) => submission.blocks.includes(block.key))?.sent;
}

/**
 * Where a block sent for approval stands: not written yet, written and not sent, sent and waiting
 * on the person, or decided.
 * @param {any} log
 * @param {Block | undefined} block
 * @returns {Standing}
 */
export function standingOf(log, block) {
  if (!block) return 'unwritten';
  const verdict = block.outcome?.verdict;
  if (verdict === 'approved' || verdict === 'rejected') return verdict;
  return sentOf(log, block) ? 'waiting' : 'drafted';
}

/**
 * Whether the spec diff of `assembly` stands above its records: once the agent has sent it.
 * @param {any} log
 * @param {any} assembly
 */
export function specDiffShown(log, assembly) {
  const approval = gatedBlock(log, 'spec-approved');
  return Boolean(approval && assembly.specDiff) && standingOf(log, approval) !== 'drafted';
}

/**
 * The version of the `spec-change` view the spec diff of `assembly` was sent with, where it has
 * one; for a sub-assembly that holds no view of its part yet, the main's, narrowed to the part.
 * @param {any} log
 * @param {any} assembly
 */
export function specDiffVersion(log, assembly) {
  const diff = assembly.specDiff;
  const view = diff ? blocksByKey(log).get(diff.view) : undefined;
  const took = assembly.took;
  if (!view && took && diff?.view === took.view) return { key: took.version, body: { view: 'spec-change', report: took.report } };
  return (view?.versions ?? []).find((each) => each.key === diff.version) ?? view?.version;
}

/**
 * The blocks of `stage` written, revised or answered during the cycle `cycle` of its station:
 * from its start to its end, or to now for the cycle under way. The station's first cycle holds
 * what was written before it began too, and a station with no cycle every block of the stage.
 * @param {any} stage
 * @param {import('./assembly.js').Station} station
 * @param {import('./assembly.js').Cycle | undefined} cycle
 * @returns {Block[]}
 */
export function blocksInCycle(stage, station, cycle) {
  if (!cycle) return stage.blocks ?? [];
  const from = cycle === station.cycles[0] ? -Infinity : ms(cycle.started.at);
  const to = cycle.end ? ms(cycle.end.act.at) : Infinity;
  const within = (/** @type {string | undefined} */ at) => ms(at) >= from && ms(at) <= to;
  return (stage.blocks ?? []).filter((/** @type {Block} */ block) => {
    const acts = [...(block.versions ?? [block.version]).map((version) => version.act?.at), block.answer?.act?.at, block.outcome?.act?.at];
    return acts.some(within);
  });
}

/**
 * The pauses of `assembly` that began within `cycle`.
 * @param {any} assembly
 * @param {{ started: { at: string }, end?: { act: { at: string } } }} cycle
 */
export function pausesIn(assembly, cycle) {
  const from = ms(cycle.started.at);
  const to = cycle.end ? ms(cycle.end.act.at) : Infinity;
  return (assembly.pauses ?? []).filter((/** @type {any} */ pause) => {
    const at = ms(pause.since ?? pause.paused.act.at);
    return at >= from && at <= to;
  });
}

/**
 * The spec nodes of `assembly` by their keys, each with its label where it has one and its name.
 * @param {any} assembly
 * @returns {Map<string, { key: string, label: string | null, name: string }>}
 */
export function nodesOf(assembly) {
  return new Map((assembly.nodes ?? []).map((/** @type {any} */ node) => [node.key, node]));
}

/**
 * The cycle of `station` that what was done at `at` stands in: the first cycle not yet ended by
 * then, else the last, so that what was done while the station was not under way stands in its
 * next cycle, or in its last where none followed.
 * @param {import('./assembly.js').Station} station
 * @param {number} at
 * @returns {import('./assembly.js').Cycle | undefined}
 */
function cycleAt(station, at) {
  return station.cycles.find((cycle) => !cycle.end || ms(cycle.end.act.at) >= at) ?? station.cycles.at(-1);
}

/**
 * The cycle of `station`, Build, that `task`, a task of one of its stages, stands in: the one its
 * latest version records, as Yard Log records it from `yardlog/4`; where that is a cycle of another
 * station, Build's next cycle after it, or its last where none followed. Where its latest version
 * records no cycle, as in Yard Log written before, or one the Assembly does not hold, as a merge
 * of two Yard Logs opened apart can leave, the one in which its last execution began, or
 * where it has none, the one in which it was written: its listing, which the page server gives
 * every task, else its first version, else the one it has.
 * @param {Block} task
 * @param {import('./assembly.js').Station} station
 * @param {any} assembly the Assembly, whose cycles name every station's
 */
export function taskCycle(task, station, assembly) {
  const key = task.version?.cycle;
  const recorded = key ? (assembly?.cycles ?? []).find((/** @type {any} */ cycle) => cycle.key === key) : undefined;
  if (recorded) return station.cycles.find((cycle) => cycle.key === key) ?? station.cycles.find((cycle) => ms(cycle.started.at) >= ms(recorded.started.at)) ?? station.cycles.at(-1);
  const written = task.times?.listed ?? (task.versions?.[0] ?? task.version).act.at;
  return cycleAt(station, ms(task.executions?.at(-1)?.started ?? written));
}

/**
 * Every task of Build's stages, in the order of the stages and their blocks.
 * @param {any} log
 * @returns {Block[]}
 */
export function buildTasks(log) {
  return stagesAt(log, 'build').flatMap((stage) => (stage.blocks ?? []).filter((/** @type {Block} */ block) => block.kind === 'task'));
}

/**
 * Build's tasks that stand in `cycle` of Build, the station `station`, in the order of the stages
 * and their blocks, with how many are done; every one where Build has no cycle yet.
 * @param {any} log
 * @param {import('./assembly.js').Station} station
 * @param {import('./assembly.js').Cycle | undefined} cycle
 */
export function tasksOf(log, station, cycle) {
  const assembly = assemblyOf(log);
  const tasks = buildTasks(log).filter((task) => taskCycle(task, station, assembly) === cycle);
  const counted = tasks.filter((task) => task.version.body.state !== 'dropped');
  return { tasks, done: counted.filter((task) => task.version.body.state === 'done').length, planned: counted.length };
}

/**
 * How many of Build's tasks, in every cycle, are neither done nor dropped.
 * @param {any} log
 */
export function unfinishedTasks(log) {
  return buildTasks(log).filter((task) => !['done', 'dropped'].includes(task.version.body.state)).length;
}

/**
 * The question a task paused by a question waits on: one that waits on the person, asked in the
 * task's stage after the task last became active, where the task was active and is open again.
 * @param {Block} task
 * @param {any} stage
 * @param {Set<string>} waiting
 */
export function waitedOn(task, stage, waiting) {
  const last = (task.executions ?? []).at(-1);
  if (task.version.body.state !== 'open' || !last?.ended) return undefined;
  return (stage.blocks ?? [])
    .filter((/** @type {Block} */ block) => block.kind === 'question' && waiting.has(block.key))
    .filter((/** @type {Block} */ block) => ms(block.version.act.at) >= ms(last.started))
    .at(-1);
}

/**
 * A check of a station: its command, how it stands, which is passed, failed, interrupted, running
 * or not yet run, its latest run where it has one, and its earlier runs, the latest first.
 * @typedef {{ check: string, state: string, last?: any, earlier: any[] }} Check
 */

/**
 * The runs of the checks of `station`, the one recorded last first, as QA's last run is told: a
 * clock may be set back between two runs.
 * @param {any} log
 * @param {string} station
 */
function runsAt(log, station) {
  return stagesAt(log, station)
    .flatMap((stage) => stage.runs ?? [])
    .sort((a, b) => b.started.revision - a.started.revision || ms(b.started.at) - ms(a.started.at));
}

/**
 * The check `check` with its runs among `runs`, the latest first, `last` the one it stands by.
 * @param {string} check
 * @param {any[]} runs
 * @param {(run: any) => boolean} last
 * @returns {Check}
 */
function checkOf(check, runs, last) {
  const its = runs.filter((run) => run.check === check);
  const latest = its.find(last);
  return { check, state: latest?.state ?? 'not yet run', last: latest, earlier: its.filter((run) => run !== latest) };
}

/**
 * Each check declared at QA, as the read of `assembly` gives it, by its last run in QA's last
 * cycle. A check that last ran in an earlier cycle has no latest run.
 * @param {any} log
 * @param {any} assembly
 */
export function checksAtQa(log, assembly) {
  const runs = runsAt(log, 'qa');
  return (assembly.qa?.checks ?? []).map((/** @type {{ check: string, run?: string }} */ declared) => checkOf(declared.check, runs, (run) => run.key === declared.run));
}

/**
 * Each check Build's stages declare, by its latest run among those that started in `cycle` of
 * Build, the station `station`; by its latest run of all where no station is given, or Build has
 * no cycle yet.
 * @param {any} log
 * @param {import('./assembly.js').Station} [station]
 * @param {import('./assembly.js').Cycle} [cycle]
 */
export function checksAtBuild(log, station, cycle) {
  const runs = runsAt(log, 'build').filter((run) => !station || cycleAt(station, ms(run.started.at)) === cycle);
  const declared = stagesAt(log, 'build').flatMap((stage) => stage.version.body.checks ?? []);
  return [...new Set(declared)].map((check) => checkOf(check, runs, () => true));
}

/**
 * @typedef {{ block: Block, version: any, decided?: any }} PlanVersion
 * A version of the plan, with the block it is a version of and the verdict that decided it.
 */

/**
 * Whether the plan's version `after` leaves the text and the pre-approval of `before` as they were,
 * so that the person's verdict on `before` holds for it too.
 * @param {any} before
 * @param {any} after
 */
const saysTheSame = (before, after) =>
  before.body.markdown === after.body.markdown && Boolean(before.body.preapprovesSpecEdits) === Boolean(after.body.preapprovesSpecEdits);

/**
 * Each version of the plan written by `at`, in the order they were written, with the verdict on it
 * as it stood then: the one given on it, or on the version before it, where this one says the same
 * and the agent had not sent the plan again since.
 * @param {any} log
 * @param {string} at
 * @returns {PlanVersion[]}
 */
function plansBy(log, at) {
  const by = (/** @type {any} */ act) => ms(act.at) <= ms(at);
  const sends = (log.sent ?? []).flatMap((/** @type {any} */ submission) =>
    (submission.changes ?? []).filter((/** @type {any} */ change) => change.what === 'sent' && by(change.act)).map((/** @type {any} */ change) => ({ blocks: submission.blocks, act: change.act })),
  );
  const written = versionsFor(log, 'plan-approved').reverse().filter(({ version }) => by(version.act));
  /** @type {PlanVersion[]} */
  const plans = [];
  written.forEach(({ block, version, decided }, index) => {
    const before = plans.at(-1);
    const next = written[index + 1];
    const until = next?.block === block ? next.version.act.revision : Infinity;
    const sentAgain = (/** @type {any} */ given) =>
      sends.some((/** @type {any} */ sent) => sent.blocks.includes(block.key) && sent.act.revision > given.act.revision && sent.act.revision < until);
    const own = decided && by(decided.act) ? decided : undefined;
    const kept = before?.block === block && before.decided && saysTheSame(before.version, version) && !sentAgain(before.decided) ? before.decided : undefined;
    plans.push({ block, version, decided: own ?? kept });
  });
  return plans;
}

/**
 * The version of the plan the person had approved last by `at`, where they approved one by then:
 * the latest that the approval holds for.
 * @param {any} log
 * @param {string} at
 * @returns {PlanVersion | undefined}
 */
export function approvedBy(log, at) {
  return plansBy(log, at)
    .filter(({ decided }) => decided?.verdict === 'approved')
    .sort((a, b) => ms(a.decided.act.at) - ms(b.decided.act.at))
    .at(-1);
}

/**
 * The plan as it stood at `at`: the latest version written by then, with the verdict on it by then.
 * @param {any} log
 * @param {string} at
 * @returns {PlanVersion | undefined}
 */
export function planAt(log, at) {
  return plansBy(log, at).at(-1);
}

/**
 * The plan as it stands now: the latest version of the block that serves the gate plan approved,
 * the latest written where several do, with the verdict that counts for it, which a rewrite that
 * says the same keeps; none before a plan is written.
 * @param {any} log
 * @returns {PlanVersion | undefined}
 */
export function planNow(log) {
  const block = gatedBlock(log, 'plan-approved');
  return block ? { block, version: block.version, decided: block.outcome } : undefined;
}

/**
 * QA's issues: its questions that stand on a run, a finding or a review's finding, with how many
 * are closed.
 * @param {any} log
 */
export function issuesOf(log) {
  const issues = stagesAt(log, 'qa').flatMap((stage) => (stage.blocks ?? []).filter((/** @type {Block} */ block) => block.kind === 'question' && block.version.body.issue));
  return { issues, closed: issues.filter((issue) => issue.closure).length };
}

/**
 * QA's last `findings` view, where QA recorded one.
 * @param {any} log
 * @returns {Block | undefined}
 */
export function lastFindings(log) {
  return stagesAt(log, 'qa')
    .flatMap((stage) => (stage.blocks ?? []).filter((/** @type {Block} */ block) => block.kind === 'loft' && block.version.body.view === 'findings'))
    .sort((a, b) => ms(a.version.act.at) - ms(b.version.act.at))
    .at(-1);
}

/**
 * Every run of every stage, by its key.
 * @param {any} log
 * @returns {Map<string, any>}
 */
export function runsByKey(log) {
  return new Map((log?.stages ?? []).flatMap((stage) => (stage.runs ?? []).map((/** @type {any} */ run) => [run.key, run])));
}
