// What a block of an Assembly shows beside what any block shows: a question where it was asked and
// the roles it lists; a decision the spec nodes it bears on, a row for each by its label, leading to
// its row of the spec diff where the list there holds it. Beneath a station's blocks stands its
// study: the reads of code and of the specification its stages made, then each subagent run that
// worked for them and each note they hold, folded to its title, in the order they began.

import { h } from '../dom.js';
import { newMark, noteFold } from '../activity/blocks.js';
import { icon } from '../drawing/icons.js';
import { count, hostName, length, ms, when } from '../format.js';
import { launchedWords } from '../activity/delegates.js';
import { stationTitles } from './assembly.js';
import { nodesOf } from './records.js';

/**
 * What an Assembly marks its blocks from: its spec nodes, each stage's title and station.
 * @typedef {{ links: import('./build/criteria.js').Links, nodes: Map<string, any>,
 *   stages: Map<string, { title: string, station?: string }>, stations: Map<string, string> }} Known
 */

/**
 * The marks an Assembly gives its blocks, as the drawing of each block's that the log view shows
 * beside the block.
 * @param {any} log
 * @param {any} assembly
 * @param {import('./build/criteria.js').Links} links
 * @returns {import('../activity/blocks.js').Marks}
 */
export function marksOf(log, assembly, links) {
  /** @type {Known} */
  const known = {
    links,
    nodes: nodesOf(assembly),
    stages: new Map((log.stages ?? []).map((/** @type {any} */ stage) => [stage.key, { title: stage.version.body.title, station: stage.version.body.station }])),
    stations: stationTitles(assembly),
  };
  return (block) => blockMarks(block, known);
}

/**
 * The marks of `block` in an Assembly, where it has any: where a question was asked and its roles,
 * or the nodes a decision bears on.
 * @param {any} block
 * @param {Known} marks
 */
function blockMarks(block, marks) {
  const body = block.version.body;
  if (block.kind === 'question') {
    const stage = marks.stages.get(block.stage);
    const station = stage?.station ? marks.stations.get(stage.station) ?? stage.station : null;
    return h(
      'p',
      { class: 'assembly-marks' },
      stage ? `Asked at ${[...new Set([station, stage.title])].filter(Boolean).join(', ')}` : null,
      body.roles?.length ? `; for ${body.roles.join(', ')}` : null,
      block.answer ? null : '; not answered yet',
    );
  }
  if (block.kind === 'decision' && body.bearsOn?.length) {
    const nodes = body.bearsOn.map((/** @type {string} */ key) => marks.nodes.get(key) ?? { key, label: null, name: key });
    return h(
      'div',
      { class: 'assembly-marks' },
      h('ul', { class: 'bears-on', 'aria-label': 'Bears on' }, nodes.map((/** @type {any} */ node) => h('li', {}, marks.links.node(node)))),
    );
  }
  return null;
}

/**
 * A subagent run of the study: a magnifier, its type, and at its right how long it ran, or a
 * spinner while it runs, which stands still once its session has stopped. Its agent, its host and
 * when it started are given while the person points at it.
 * @param {any} run
 */
function runRow(run) {
  const launched = run.launcher ? `, ${launchedWords(run.launcher)}` : '';
  const told = `Subagent ${run.agent} in ${hostName(run.host)}${launched}, started ${when(run.started)}`;
  const runs = run.stopped ? 'No end recorded' : 'Runs still';
  return h(
    'li',
    { class: 'study-run' },
    icon('search'),
    h('span', { class: 'run-what', title: told }, h('strong', {}, run.type ?? 'Subagent'), h('span', { class: 'sr-only' }, `. ${told}`)),
    run.ended
      ? h('span', { class: 'run-length' }, length(ms(run.ended) - ms(run.started)))
      : h('span', { class: ['run-length', run.stopped ? null : 'is-turning'], title: runs }, icon('working'), h('span', { class: 'sr-only' }, runs)),
  );
}

/**
 * A note of the study: a pencil, the note folded to its title, and a star where it is new.
 * @param {any} note
 * @param {import('../activity/blocks.js').Context} context
 */
function noteRow(note, context) {
  return h('li', { class: 'study-note' }, icon('pencil'), noteFold(note, context), context.marked.has(note.key) ? newMark() : null);
}

/**
 * The study of a station's stages, beneath their blocks: headed by its name and their reads of
 * code and of the specification, then a row for each subagent run that worked for them and each
 * note they hold, in the order they began. Nothing where they hold none of these.
 * @param {any} log
 * @param {any[]} stages
 * @param {any[]} notes
 * @param {import('../activity/blocks.js').Context} context
 */
export function study(log, stages, notes, context) {
  const keys = new Set(stages.map((stage) => stage.key));
  const consulted = (log.consultationSums?.stages ?? []).filter((/** @type {any} */ each) => keys.has(each.stage));
  const reads = (/** @type {string} */ name) => consulted.reduce((/** @type {number} */ sum, /** @type {any} */ each) => sum + (each.counts?.[name] ?? 0), 0);
  // The specification is read through its files and through `loft`, as the consultation view counts it.
  const [code, spec] = [reads('codeReads'), reads('specReads') + reads('loftReads')];
  const facts = [code ? `${count(code, 'read')} of code` : null, spec ? `${count(spec, 'read')} of the spec` : null].filter(Boolean).join(' · ');
  const runs = (log.activity ?? []).flatMap((/** @type {any} */ activity) =>
    (activity.subagents ?? []).filter((/** @type {any} */ run) => keys.has(run.stage)).map((/** @type {any} */ run) => ({ ...run, host: activity.host, stopped: activity.stopped })),
  );
  if (!runs.length && !notes.length && !facts) return null;
  const rows = [
    ...runs.map((run) => ({ at: ms(run.started), row: runRow(run) })),
    ...notes.map((note) => ({ at: ms((note.versions?.[0] ?? note.version).act.at), row: noteRow(note, context) })),
  ].sort((a, b) => a.at - b.at);
  return h(
    'section',
    { class: 'study', 'aria-label': 'Study', parts: true },
    h('p', { class: 'study-head' }, h('span', { class: 'study-label' }, 'Study'), facts ? h('span', { class: 'study-reads' }, facts) : null),
    rows.length ? h('ul', { class: 'study-rows', parts: true }, rows.map(({ row }) => row)) : null,
  );
}
