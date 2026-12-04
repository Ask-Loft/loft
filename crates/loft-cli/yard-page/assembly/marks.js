// What a block of an Assembly shows beside what any block shows: a question where it was asked,
// the roles it lists and who answered it and when; a decision who took it, the person or the
// agent with its model, and the spec nodes it bears on by their labels. Above a station's blocks
// stands its study: the reads of code and of the specification its stages made, each subagent run
// that worked for them, and each note they hold.

import { h } from '../dom.js';
import { count, hostName, when, who } from '../format.js';
import { stationTitles } from './assembly.js';
import { nodesOf } from './records.js';
import { named } from '../loft/index.js';

/**
 * What an Assembly marks its blocks from: its spec nodes, each stage's title and station, and the
 * decision that settles each question settled.
 * @typedef {{ nodes: Map<string, any>, stages: Map<string, { title: string, station?: string }>,
 *   stations: Map<string, string>, settled: Map<string, any> }} Known
 */

/**
 * The marks an Assembly gives its blocks, as the drawing of each block's that the log view shows
 * beside the block.
 * @param {any} log
 * @param {any} assembly
 * @returns {import('../activity/blocks.js').Marks}
 */
export function marksOf(log, assembly) {
  const decisions = (log.stages ?? []).flatMap((/** @type {any} */ stage) =>
    (stage.blocks ?? []).filter((/** @type {any} */ block) => block.kind === 'decision' && block.version.body.question),
  );
  /** @type {Known} */
  const known = {
    nodes: nodesOf(assembly),
    stages: new Map((log.stages ?? []).map((/** @type {any} */ stage) => [stage.key, { title: stage.version.body.title, station: stage.version.body.station }])),
    stations: stationTitles(assembly),
    settled: new Map(decisions.map((/** @type {any} */ decision) => [decision.version.body.question, decision])),
  };
  return (block) => blockMarks(block, known);
}

/**
 * Who took a decision: the person, or the agent with the model it ran on.
 * @param {any} taken
 */
function takenWords(taken) {
  if (taken.name) return `Taken by ${taken.name}`;
  const agent = taken.agentType ? `the ${taken.agentType} subagent` : 'the main agent';
  return `Taken by ${agent}${taken.host ? ` in ${hostName(taken.host)}` : ''}${taken.model ? ` on ${taken.model}` : ''}`;
}

/**
 * The marks of `block` in an Assembly, where it has any: where a question was asked, its roles,
 * who answered it and the decision it became; who took a decision and the nodes it bears on.
 * @param {any} block
 * @param {Known} marks
 */
function blockMarks(block, marks) {
  const body = block.version.body;
  if (block.kind === 'question') {
    const stage = marks.stages.get(block.stage);
    const station = stage?.station ? marks.stations.get(stage.station) ?? stage.station : null;
    const settled = marks.settled.get(block.key);
    return h(
      'p',
      { class: 'assembly-marks' },
      stage ? `Asked at ${[station, stage.title].filter(Boolean).join(', ')}` : null,
      body.roles?.length ? `; for ${body.roles.join(', ')}` : null,
      block.answer ? [`; answered by ${who(block.answer.act.by)}, `, h('time', { datetime: block.answer.act.at }, when(block.answer.act.at))] : '; not answered yet',
      settled ? ['; became the decision ', h('strong', { class: 'became' }, settled.version.body.title)] : null,
    );
  }
  if (block.kind === 'decision' && (body.takenBy || body.bearsOn?.length)) {
    const nodes = (body.bearsOn ?? []).map((/** @type {string} */ key) => marks.nodes.get(key) ?? { key, label: null, name: key });
    return h(
      'div',
      { class: 'assembly-marks' },
      body.takenBy ? h('p', { class: 'taken-by' }, takenWords(body.takenBy)) : null,
      nodes.length ? h('p', { class: 'bears-on' }, 'Bears on ', nodes.map((/** @type {any} */ node, /** @type {number} */ index) => [index ? ', ' : '', named(node)])) : null,
    );
  }
  return null;
}

/**
 * The study of a station's stages: their reads of code and of the specification, each subagent
 * run that worked for them, and each note they hold.
 * @param {any} log
 * @param {any[]} stages
 * @param {any[]} notes
 */
export function study(log, stages, notes) {
  const keys = new Set(stages.map((stage) => stage.key));
  const consulted = (log.consultationSums?.stages ?? []).filter((/** @type {any} */ each) => keys.has(each.stage));
  const reads = (/** @type {string} */ name) => consulted.reduce((/** @type {number} */ sum, /** @type {any} */ each) => sum + (each.counts?.[name] ?? 0), 0);
  const runs = (log.activity ?? []).flatMap((/** @type {any} */ activity) =>
    (activity.subagents ?? []).filter((/** @type {any} */ run) => keys.has(run.stage)).map((/** @type {any} */ run) => ({ ...run, host: activity.host })),
  );
  return h(
    'section',
    { class: 'study' },
    h('h3', {}, 'Study'),
    // The specification is read through its files and through `loft`, as the consultation view counts it.
    h('p', { class: 'study-reads' }, `${count(reads('codeReads'), 'read')} of code, ${count(reads('specReads') + reads('loftReads'), 'read')} of the specification`),
    runs.length
      ? h('ul', { class: 'study-runs' }, runs.map((run) => h('li', {}, `${run.type} subagent ${run.agent} in ${hostName(run.host)}, `, h('time', { datetime: run.started }, when(run.started)))))
      : h('p', { class: 'empty' }, 'No subagent ran for it.'),
    notes.length ? h('ul', { class: 'study-notes' }, notes.map((note) => h('li', {}, note.version.body.title ?? 'A note'))) : null,
  );
}
