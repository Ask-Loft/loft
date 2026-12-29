// An Assembly's costs: the tokens view of its Yard Log with the breakdowns an Assembly adds. The
// four counts in all, a main's those of its whole intent with a table of its own sums and each
// sub-assembly's, each leading to the sub-assembly's own costs; then one table of the
// Assembly's own requests: by station with each cycle beneath its station's sum, by
// gate with each round beneath and the requests under no gate, by stage, by task with its steps
// beneath and under no task, by spec node, each leading to its row of the spec diff, each agent
// apart, by model and provider, by session, and while waiting on the person; beneath it, apart
// from every sum, what the sessions spent before the Assembly started; then every other count the
// hosts reported, a count none reported as not reported; and what the costs leave out. Every sum
// is the page server's: the page adds no counts itself. Opened at a cycle, the costs mark that
// cycle's row.

import { h } from '../dom.js';
import { count, hostName, when } from '../format.js';
import * as prefs from '../prefs.js';
import { format } from '../route.js';
import { wholeOf } from './head/figures.js';
import { stationTitles } from './assembly.js';
import { blocksByKey } from '../activity/yard-log.js';
import { gatedBlock, nodesOf, versionsSent } from './records.js';
import { COUNTERS, any } from '../activity/token-counts.js';
import { agentRows, sessionRows, subagentName } from '../agents.js';
import { breakdowns, sessionName, spentBefore, totals } from '../activity/tokens.js';
import { taskSteps } from './build/steps.js';

/** The counters a host may report beside the four counts, with their words. */
const OTHERS = [
  ['cacheWrite5m', 'Cache writes kept 5 minutes'],
  ['cacheWrite1h', 'Cache writes kept 1 hour'],
  ['webSearches', 'Web searches'],
  ['webFetches', 'Web fetches'],
  ['thinking', 'Thinking tokens'],
];

/** What the costs leave out, said plainly. */
export const LEFT_OUT = 'Requests made in a host with no Yard adapter are not counted.';

/**
 * By station, each station's sum with each of its cycles beneath it, the picked one marked.
 * @param {any} sums
 * @param {any} assembly
 * @param {string | undefined} picked
 */
function byStation(sums, assembly, picked) {
  const titles = stationTitles(assembly);
  const cycles = new Map((sums.cycles ?? []).map((/** @type {any} */ each) => [each.cycle, each.tokens]));
  return (sums.stations ?? []).flatMap((/** @type {any} */ station) => {
    const its = (assembly.cycles ?? []).filter((/** @type {any} */ cycle) => cycle.station === station.station);
    return [
      [titles.get(station.station) ?? station.station, station.tokens],
      // Each keeps its number in the station's record, though one before it has no counted request.
      ...its.flatMap((/** @type {any} */ cycle, /** @type {number} */ index) =>
        cycles.has(cycle.key)
          ? [[
              h('span', { id: `costs-cycle-${cycle.key}` }, `Cycle ${index + 1}, from ${when(cycle.started.at)}`),
              cycles.get(cycle.key),
              cycle.key === picked ? 'within is-picked' : 'within',
            ]]
          : [],
      ),
    ];
  });
}

/**
 * What a round of `gate` came to, the first numbered 1: the version of its block sent, with the
 * verdict on it, or the version that is not sent yet.
 * @param {any} log
 * @param {string} gate
 * @param {number} round
 */
function roundWords(log, gate, round) {
  const sent = versionsSent(log, gate);
  const closed = sent[round - 1];
  if (closed) {
    const verdict = closed.decided?.verdict;
    return `Version ${closed.number}, ${verdict ?? 'not decided'}`;
  }
  const next = Math.max(gatedBlock(log, gate)?.version.number ?? 1, (sent.at(-1)?.number ?? 0) + 1);
  return `Version ${next}, not sent yet`;
}

/**
 * By gate, each gate's sum with each round beneath it, then the requests under no gate.
 * @param {any} log
 * @param {any} sums
 */
function byGate(log, sums) {
  const rows = (sums.gates ?? []).flatMap((/** @type {any} */ gate) => [
    [h('span', { class: 'gate-id' }, gate.gate), gate.tokens],
    ...(sums.rounds ?? [])
      .filter((/** @type {any} */ round) => round.gate === gate.gate)
      .map((/** @type {any} */ round) => [roundWords(log, gate.gate, round.round), round.tokens, 'within']),
  ]);
  if (sums.noGate && any(sums.noGate)) rows.push([h('span', { class: 'no-stage' }, 'Under no gate'), sums.noGate]);
  return rows;
}

/**
 * By task, each by its title with the steps its tokens went to beneath it, where this machine keeps
 * them, then the requests under no task.
 * @param {any} log
 * @param {any} sums
 */
function byTask(log, sums) {
  const blocks = blocksByKey(log);
  const kept = new Set((log.taskSteps ?? []).map((/** @type {any} */ each) => each.task));
  const rows = (sums.tasks ?? []).flatMap((/** @type {any} */ task) => [
    [blocks.get(task.task)?.version.body.title ?? task.task, task.tokens],
    ...(kept.has(task.task) ? [[taskSteps(log, task.task, { name: 'cost-steps', open: false }), null, 'steps-row']] : []),
  ]);
  if (sums.noTask && any(sums.noTask)) rows.push([h('span', { class: 'no-stage' }, 'Under no task'), sums.noTask]);
  return rows;
}

/**
 * By model and provider, each host's main agent's rows with those of each type of its subagents
 * beneath them. An agent of another host than Claude Code is named after its host.
 * @param {any} sums
 */
function byModel(sums) {
  const agents = (sums.agents ?? []).map((/** @type {any} */ each) => ({ ...each, agent: each.type ?? 'main' }));
  return agentRows(agents, null, (/** @type {any} */ { type, who, model, provider }) => [type ? subagentName(who) : who, ` · ${model} · ${provider}`]);
}

/**
 * Every other count the hosts reported, each one none reported as not reported.
 * @param {any} others
 */
function otherCounts(others = {}) {
  const tools = others.tools ?? [];
  return h(
    'section',
    { class: 'other-counts' },
    h('h3', {}, 'Other counts'),
    h(
      'dl',
      {},
      OTHERS.map(([key, word]) => h('div', { class: 'stat' }, h('dt', {}, word), h('dd', {}, others[key] === undefined ? 'Not reported' : String(others[key])))),
      h(
        'div',
        { class: 'stat' },
        h('dt', {}, 'Tool calls'),
        h('dd', {}, tools.length ? tools.map((/** @type {any} */ tool) => `${tool.tool} ${tool.calls}`).join(', ') : 'Not reported'),
      ),
    ),
  );
}

/**
 * A main's whole intent by sub-assembly: its own sums, then each started sub-assembly's whose
 * counts were read, by its number and its name, which leads to the sub-assembly's own costs.
 * @param {any} sums
 * @param {any} assembly
 */
function bySubAssembly(sums, assembly) {
  const subs = assembly.subAssemblies ?? [];
  const named = (/** @type {any} */ row) => {
    const words = `${row.number}. ${row.name}`;
    const key = subs.find((/** @type {any} */ sub) => sub.number === row.number)?.key;
    return key ? h('a', { class: 'sub-costs', href: format({ assembly: key }), onclick: () => prefs.set('view', 'tokens') }, words) : words;
  };
  return [
    [h('span', { class: 'no-stage' }, "The main's own"), sums.all ?? {}],
    ...(sums.intent.subAssemblies ?? []).map((/** @type {any} */ row) => [named(row), row.tokens]),
  ];
}

/**
 * Which requests made the sums partial: each started sub-assembly of a main whose counts could
 * not be read, each session that left a count unreported, each session that kept activity and no
 * totals file, and the requests dropped before the page server took them.
 * @param {any} log
 * @param {any} sums
 */
function partialNote(log, sums) {
  const unread = (sums.intent?.unread ?? []).map((/** @type {any} */ sub) => `the counts of sub-assembly ${sub.number}, “${sub.name}”, could not be read here`);
  if (!sums.partial && !unread.length) return null;
  const sessions = (sums.sessions ?? []).flatMap((/** @type {any} */ session) => {
    const missing = COUNTERS.filter((key) => session.tokens?.[key] === undefined || session.tokens?.partial?.includes(key));
    return missing.length ? [`${hostName(session.host)} session ${String(session.session).slice(0, 8)} left ${missing.join(', ')} unreported`] : [];
  });
  const counted = new Set((sums.sessions ?? []).map((/** @type {any} */ session) => `${session.host}/${session.session}`));
  const kept = (log.activity ?? [])
    .filter((/** @type {any} */ activity) => !counted.has(`${activity.host}/${activity.session}`))
    .map((/** @type {any} */ activity) => `${hostName(activity.host)} session ${String(activity.session).slice(0, 8)} kept no totals file`);
  const dropped = sums.notCounted > 0 ? [`${count(sums.notCounted, 'model request')} dropped before the page server took them are not counted`] : [];
  const why = [...unread, ...sessions, ...kept, ...dropped];
  return h('p', { class: 'token-coverage', role: 'status' }, 'These sums are partial', why.length ? `: ${why.join('; ')}.` : '.');
}

/**
 * The costs of the Assembly `assembly`, whose Yard Log is `log`, opened at the cycle `picked`,
 * each spec node drawn with `links`.
 * @param {any} log
 * @param {any} assembly
 * @param {{ picked?: string, links: import('./build/criteria.js').Links }} drawing
 */
export function costsView(log, assembly, { picked, links }) {
  const sums = log.tokenSums ?? {};
  const section = h('section', { class: 'tokens costs', id: 'costs', 'aria-label': 'Costs', parts: true });
  const leftOut = h('p', { class: 'tokens-note' }, LEFT_OUT, ' The page prices nothing.');
  const whole = wholeOf(log);
  if (!whole) {
    section.append(h('p', { class: 'empty' }, 'No tokens have been counted yet.'), leftOut);
    return section;
  }
  const nodes = nodesOf(assembly);
  const stages = new Map((sums.stages ?? []).map((/** @type {any} */ stage) => [stage.stage, stage.tokens]));
  const submissions = (log.sent ?? [])
    .map((/** @type {any} */ submission) => [submission, (sums.submissions ?? []).find((/** @type {any} */ each) => each.submission === submission.key)])
    .filter(([, found]) => found)
    .map(([submission, found]) => [`Sent ${when(submission.changes?.find((/** @type {any} */ change) => change.what === 'sent')?.act.at)}`, found.tokens]);
  const groups = [
    { by: 'station', title: 'By station, each cycle beneath', rows: byStation(sums, assembly, picked) },
    { by: 'gate', title: 'By gate, each version sent beneath', rows: byGate(log, sums) },
    { by: 'stage', title: 'By stage', rows: (log.stages ?? []).filter((/** @type {any} */ stage) => stages.has(stage.key)).map((/** @type {any} */ stage) => [stage.version.body.title, stages.get(stage.key)]) },
    { by: 'task', title: 'By task', rows: byTask(log, sums) },
    {
      by: 'node',
      title: "By spec node: a node's tokens are shared with the other nodes its tasks serve, so the nodes' sums are not added up",
      rows: (sums.nodes ?? []).map((/** @type {any} */ node) => [links.node(nodes.get(node.node) ?? { key: node.node, label: null, name: node.node }), node.tokens]),
    },
    { by: 'agent', title: 'By agent', rows: agentRows(sums.agentsApart ?? [], log) },
    { by: 'model', title: 'By model and provider', rows: byModel(sums) },
    { by: 'session', title: 'By session', rows: sessionRows(sums.sessions ?? [], log, sessionName) },
    { by: 'waiting', title: 'While waiting on you', rows: submissions },
  ].filter((group) => group.rows.length);
  const intent = sums.intent
    ? breakdowns([{ by: 'sub-assembly', title: "By sub-assembly: the main's own requests, then each sub-assembly's", rows: bySubAssembly(sums, assembly) }], whole, { marked: true })
    : '';
  section.append(
    partialNote(log, sums) ?? '',
    totals(whole, sums.notCounted),
    intent,
    breakdowns(groups, sums.all ?? {}, { marked: true }),
    spentBefore(log, sums.before ?? [], 'Before the Assembly started, in none of the sums above') ?? '',
    otherCounts(sums.others),
    leftOut,
  );
  return section;
}
