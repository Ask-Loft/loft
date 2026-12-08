// An Assembly's view below its head: its line, and below the line the record of the station
// picked, the Assembly's own when the view opens, or with the tokens tab chosen the Assembly's
// costs. Above every record stand the intent and the spec diff. A station's record offers each of
// its cycles where it took more than one and shows the one picked, its latest unless another is:
// the cycle's head, Build's, QA's or Ship's own part, the study, and the blocks of the station's
// stages in that cycle, in the view chosen in the tabs; a station not reached says so.

import { h } from '../dom.js';
import * as kept from '../kept.js';
import * as prefs from '../prefs.js';
import { shownCycle, shownStation, stagesAt, stationsOf } from './assembly.js';
import { blocksByKey, openSubmissions, waitingBlocks } from '../activity/yard-log.js';
import { blocksInCycle } from './records.js';
import { banners, logView } from '../activity/log.js';
import { buildRecord } from './build.js';
import { costsView } from './costs.js';
import { cycleHead } from './cycle.js';
import { intentPanel, specDiffPanel } from './documents.js';
import { assemblyLine, stationWords } from './line.js';
import { marksOf, study } from './marks.js';
import { qaRecord } from './qa.js';
import { shipRecord } from './ship.js';

/**
 * @typedef {import('./assembly.js').Station} Station
 * @typedef {import('./assembly.js').Cycle} Cycle
 * @typedef {import('../activity/log.js').LogContext & { station?: string, cycle?: string,
 *   onStation: (station: string) => void, onCycle: (cycle: string) => void,
 *   onCosts?: (cycle: string) => void }} AssemblyContext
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
        { type: 'button', class: 'cycle-pick', 'aria-pressed': cycle === shown ? 'true' : 'false', onclick: () => onCycle(cycle.key) },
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
 * The part of a station's record that is its own: Build's tasks and runs, QA's proof, checks and
 * issues, Ship's request and shipping.
 * @param {any} log
 * @param {any} assembly
 * @param {Station} station
 * @param {AssemblyContext} context
 */
function stationPart(log, assembly, station, context) {
  switch (station.id) {
    case 'build':
      return buildRecord(log, assembly, waitingIn(log));
    case 'qa':
      return qaRecord(log, assembly);
    case 'ship':
      return shipRecord(log, assembly, context);
    default:
      return null;
  }
}

/**
 * The record of `station` for its cycle `cycle`: the cycle's head, the station's own part, its
 * study and the blocks of its stages in that cycle; or that it is not reached.
 * @param {any} log
 * @param {any} assembly
 * @param {Station} station
 * @param {Cycle | undefined} cycle
 * @param {AssemblyContext} context
 */
function stationRecord(log, assembly, station, cycle, context) {
  const head = h('h2', { class: 'station-record-title' }, station.title, h('span', { class: 'station-state' }, stationWords(station)));
  if (!cycle) {
    return h('section', { class: 'station-record is-unreached' }, head, h('p', { class: 'unreached' }, 'Not reached yet.'));
  }
  const stages = stagesAt(log, station.id).map((/** @type {any} */ stage) => ({ ...stage, blocks: blocksInCycle(stage, cycle) }));
  const notes = stages.flatMap((/** @type {any} */ stage) => stage.blocks.filter((/** @type {any} */ block) => block.kind === 'note'));
  // The Assembly's view began the draw of the page's folds for its whole Yard Log, so that those
  // of the stations and cycles not shown are kept.
  const blocks = logView({ ...log, stages }, { ...context, marks: marksOf(log, assembly), bannered: true, begun: true });
  return h(
    'section',
    { class: 'station-record' },
    head,
    cyclePicker(station, cycle, context.onCycle),
    cycleHead(log, assembly, cycle, context),
    stationPart(log, assembly, station, context),
    study(log, stages, notes),
    blocks,
  );
}

/**
 * Where the timeline of an Assembly shows the stage or the block `id` of `log`: the station of its
 * stage and, for a block, the last cycle of that station it lies in.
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
    const cycle = station.cycles.findLast((each) => blocksInCycle(stage, each).includes(block));
    return cycle ? { station: station.id, cycle: cycle.key } : { station: station.id };
  }
  return {};
}

/**
 * The view of the Assembly `assembly`, whose Yard Log is `log`: its banners, such as how to
 * answer it where its worktree is on another branch, and its line; then its costs where the
 * tokens tab is chosen, the Gantt chart of the whole Assembly where that tab is, else the intent,
 * the spec diff and the record of the station picked.
 * @param {any} log
 * @param {any} assembly
 * @param {AssemblyContext} context
 */
export function assemblyView(log, assembly, context) {
  kept.begin(log);
  const stations = stationsOf(assembly);
  const station = shownStation(stations, context.station);
  const line = assemblyLine(stations, station.id, context.onStation);
  const above = banners(log);
  if (prefs.view() === 'tokens') return h('div', { class: 'assembly-view' }, above, line, costsView(log, assembly, context.cycle));
  if (prefs.view() === 'gantt') {
    // The chart draws every station in every cycle; a pick in it opens the record it lies in.
    const onPick = (/** @type {string} */ id) => context.onPick(id, placeOf(log, stations, id));
    return h('div', { class: 'assembly-view' }, above, line, logView(log, { ...context, bannered: true, begun: true, onPick }));
  }
  const record = stationRecord(log, assembly, station, shownCycle(station, context.cycle), context);
  return h('div', { class: 'assembly-view' }, above, line, intentPanel(log, context), specDiffPanel(log, assembly, context), record);
}
