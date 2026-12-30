// An Assembly's view below its head: its line, and below the line the record of the station
// picked, the Assembly's own when the view opens, with the graph's tab chosen its graph, or with
// the tokens tab chosen the Assembly's costs. Above every record stand the intent, the spec diff
// and, for a main Assembly, its sub-assemblies. A station's record offers each of its cycles where it took more than one and shows the one
// picked, its latest unless another is: the cycle's head, what the person is asked there, Build's,
// QA's or Ship's own part, the blocks of the station's stages in that cycle, in one column with
// the timeline chosen in the tabs and else in the view chosen, and beneath them the study; a
// station not reached says so, and shows what is already written for it.

import { h } from '../dom.js';
import * as kept from '../drawing/kept.js';
import * as prefs from '../prefs.js';
import { assemblyOf, shownCycle, shownStation, stagesAt, stationsOf, workingOn } from './assembly.js';
import { blocksByKey, openSubmissions, replacedDecisions, waitingBlocks } from '../activity/yard-log.js';
import { blocksInCycle, planNow, taskCycle } from './records.js';
import { banners, logView, timelineContext } from '../activity/log.js';
import { buildRecord } from './build/build.js';
import { linksOf } from './build/criteria.js';
import { stationColumn } from './column.js';
import { costsView } from './costs.js';
import { cycleFigures, cycleHead } from './cycle.js';
import { intentPanel, showSpecDiff, specDiffPanel } from './documents.js';
import { graphView } from './graph/graph.js';
import { assemblyLine, stationState } from './line.js';
import { gapsOf, marksOf, study } from './marks.js';
import { qaRecord } from './qa/qa.js';
import { shipRecord } from './ship.js';
import { subAssembliesPanel } from './split.js';

/**
 * @typedef {import('./assembly.js').Station} Station
 * @typedef {import('./assembly.js').Cycle} Cycle
 * @typedef {import('./build/criteria.js').Links} Links
 * @typedef {import('../activity/log.js').LogContext & { station?: string, cycle?: string,
 *   onStation: (station: string) => void, onCycle: (cycle: string) => void,
 *   onCosts?: (cycle?: string) => void, node?: string, arriving?: boolean,
 *   onNode?: (key: string) => void, onTask?: (key: string) => void, onBlock?: (key: string) => void }} AssemblyContext
 * `node` is the spec node picked, whose row of the spec diff is marked, and `arriving` says that
 * the page comes to it with this draw, which then shows it whatever was folded before.
 */

/**
 * The cycles of a station that took more than one, the one shown marked as pressed.
 * @param {Station} station
 * @param {Cycle} shown
 * @param {(cycle: string) => void} onCycle
 */
function cyclePicker(station, shown, onCycle) {
  if (station.cycles.length < 2) return null;
  return h(
    'nav',
    { class: 'cycle-picker', 'aria-label': `Cycles of ${station.title}` },
    station.cycles.map((cycle, index) =>
      h(
        'button',
        { type: 'button', class: 'cycle-pick', dataset: { cycle: cycle.key }, 'aria-pressed': cycle === shown ? 'true' : 'false', onclick: () => onCycle(cycle.key) },
        `Cycle ${index + 1}`,
      ),
    ),
  );
}

/**
 * The keys of the blocks that wait on the person.
 * @param {any} log
 */
function waitingIn(log) {
  const blocks = blocksByKey(log);
  return new Set(openSubmissions(log).flatMap((submission) => waitingBlocks(submission, blocks).map((block) => block.key)));
}

/**
 * The part of a station's record that is its own: Build's tasks of the cycle `cycle` and its runs,
 * QA's proof, checks and issues, Ship's request and shipping.
 * @param {any} log
 * @param {any} assembly
 * @param {Station} station
 * @param {Cycle | undefined} cycle
 * @param {AssemblyContext & { links: Links }} context
 */
function stationPart(log, assembly, station, cycle, context) {
  switch (station.id) {
    case 'build':
      return buildRecord(log, assembly, waitingIn(log), context.links, where(context), { station, cycle });
    case 'qa':
      return qaRecord(log, assembly, context.links);
    case 'ship':
      return shipRecord(log, assembly, where(context));
    default:
      return null;
  }
}

/**
 * The record of `station` for its cycle `cycle`: the cycle's head, what it asks of the person, the
 * station's own part, the blocks of its stages in that cycle and its study. The record of a
 * station not reached says so in place of the cycle, and holds no more where nothing is written
 * for it yet.
 * @param {any} log
 * @param {any} assembly
 * @param {Station} station
 * @param {Cycle | undefined} cycle
 * @param {AssemblyContext & { links: Links }} context
 */
function stationRecord(log, assembly, station, cycle, context) {
  const head = h(
    'div',
    { class: 'station-record-head', parts: true },
    h('h2', { class: 'station-record-title' }, station.title, stationState(station, workingOn(log))),
    cycle ? cycleFigures(log, assembly, cycle, context) : null,
  );
  const stages = stagesAt(log, station.id).map((/** @type {any} */ stage) => ({ ...stage, blocks: blocksInCycle(stage, station, cycle) }));
  const unreached = cycle ? null : h('p', { class: 'unreached' }, 'Not reached yet.');
  if (unreached && !stages.some((/** @type {any} */ stage) => stage.blocks.length)) {
    return h('section', { class: 'station-record is-unreached', parts: true }, head, unreached);
  }
  const notes = stages.flatMap((/** @type {any} */ stage) => stage.blocks.filter((/** @type {any} */ block) => block.kind === 'note'));
  const held = { ...log, stages };
  const drawing = { ...context, marks: marksOf(log, assembly, context.links), gap: gapsOf(assembly, context.links), replaced: replacedDecisions(log), bannered: true, begun: true };
  const blockContext = timelineContext(held, drawing);
  // The Assembly's view began the draw of the page's folds for its whole Yard Log, so that those
  // of the stations and cycles not shown are kept.
  const { asks, column } = prefs.view() === 'timeline' ? stationColumn(log, stages, { ...blockContext, ...where(context) }) : { asks: null, column: logView(held, drawing) };
  return h(
    'section',
    { class: ['station-record', cycle ? null : 'is-unreached'], parts: true },
    head,
    cycle ? [cyclePicker(station, cycle, context.onCycle), cycleHead(log, assembly, cycle)] : unreached,
    asks,
    stationPart(log, assembly, station, cycle, context),
    column,
    study(log, stages, notes, blockContext),
  );
}

/**
 * Where the answers given in a station's record are sent, and what the page does once they are.
 * @param {AssemblyContext} context
 * @returns {import('../answers/answering.js').Where}
 */
function where(context) {
  return { tree: context.tree, branch: context.branch, refresh: context.refresh, notify: context.notify };
}

/**
 * Where the timeline of an Assembly shows the stage or the block `id` of `log`: the station of its
 * stage and, for a block, the last cycle of that station it lies in; for a task of Build, the cycle
 * it stands in, whose record lists it; and for the plan, Build's last cycle, whose record shows it
 * as it stands now.
 * @param {any} log
 * @param {Station[]} stations
 * @param {string} id
 * @returns {{ station?: string, cycle?: string }}
 */
function placeOf(log, stations, id) {
  for (const stage of log?.stages ?? []) {
    const block = (stage.blocks ?? []).find((/** @type {any} */ each) => each.id === id);
    if (stage.id !== id && !block) continue;
    const station = stations.find((each) => each.id === stage.version?.body?.station);
    if (!station) return {};
    if (!block) return { station: station.id };
    const lastIn = () => station.cycles.findLast((each) => blocksInCycle(stage, station, each).includes(block));
    const ofBuild = () => (block.kind === 'task' ? taskCycle(block, station, assemblyOf(log)) : block.key === planNow(log)?.block.key ? station.cycles.at(-1) : lastIn());
    const cycle = station.id === 'build' ? ofBuild() : lastIn();
    return cycle ? { station: station.id, cycle: cycle.key } : { station: station.id };
  }
  return {};
}

/**
 * Where the timeline of the Assembly `assembly` shows the block whose key is `key`: the station of
 * its stage and the last cycle of that station it lies in.
 * @param {any} log
 * @param {any} assembly
 * @param {string} key
 * @returns {{ station?: string, cycle?: string }}
 */
export function placeOfBlock(log, assembly, key) {
  const id = blocksByKey(log).get(key)?.id;
  return id ? placeOf(log, stationsOf(assembly), id) : {};
}

/**
 * The view of the Assembly `assembly`, whose Yard Log is `log`: its banners, such as how to
 * answer it where its worktree is on another branch, and its line; then its costs where the
 * tokens tab is chosen, the Gantt chart of the whole Assembly where that tab is, else the intent,
 * the spec diff, a main's sub-assemblies and the record of the station picked. Its graph, where
 * that tab is chosen, draws
 * the line itself and stands in its place.
 * @param {any} log
 * @param {any} assembly
 * @param {AssemblyContext} context
 */
export function assemblyView(log, assembly, context) {
  kept.begin(log);
  const stations = stationsOf(assembly);
  const station = shownStation(stations, context.station);
  const above = banners(log);
  // The graph and the chart draw every station in every cycle; a pick in either opens the record
  // it lies in.
  const onPick = (/** @type {string} */ id) => context.onPick(id, placeOf(log, stations, id));
  /** @param {...import('../dom.js').Child} parts */
  const viewOf = (...parts) => h('div', { class: 'assembly-view', parts: true }, above, ...parts);
  if (prefs.view(true) === 'graph') return viewOf(graphView({ log, assembly, onPick }));
  const line = assemblyLine(stations, station.id, context.onStation, workingOn(log));
  if (prefs.view() === 'gantt') return viewOf(line, logView(log, { ...context, bannered: true, begun: true, onPick }));
  const links = linksOf(log, assembly, context);
  if (prefs.view() === 'tokens') return viewOf(line, costsView(log, assembly, { picked: context.cycle, links }));
  if (context.node && context.arriving) {
    showSpecDiff(log);
    links.open(context.node);
  }
  const drawing = { ...context, links };
  const record = stationRecord(log, assembly, station, shownCycle(station, context.cycle), drawing);
  return viewOf(line, intentPanel(log, context), specDiffPanel(log, assembly, drawing), subAssembliesPanel(assembly), record);
}
