// The head of a station's record: its cycle, when it started and ended and how, with the return
// that started it, the station it came back from, who sent it back and the prompt for the stage,
// the reason of each rejection the return records and each issue it names, or else its reason,
// in a fold kept as the person leaves it; the
// gate that ended it and who passed it, or the station a return sent it to, who sent it back and
// why; its time at work, waiting on the person and paused; its revisions and its people; each
// pause, who or what made it and why, and when it resumed, in which session, host and model; each
// commit with the lines it added and removed; and its four counts of tokens, which lead to the
// costs opened at the cycle.

import { blocksByKey } from '../activity/yard-log.js';
import { h } from '../dom.js';
import { count, hostName, length, tokens as amount, when, who } from '../format.js';
import { actor } from '../agents.js';
import * as kept from '../drawing/kept.js';
import { stationTitles } from './assembly.js';
import { pausesIn } from './records.js';

/**
 * @typedef {import('./assembly.js').Cycle} Cycle
 * @typedef {{ onCosts?: (cycle: string) => void }} CycleContext
 */

/** The four counts, in order, with their words. */
const COUNTS = [
  ['input', 'input'],
  ['cacheRead', 'cache read'],
  ['cacheWrite', 'cache write'],
  ['output', 'output'],
];

/**
 * The return that started `cycle`, where one did: the one that ended the cycle before it, sending
 * the Assembly back to the cycle's station. A return ends the one cycle and starts the next.
 * @param {any} assembly
 * @param {any} cycle
 */
function returnStarting(assembly, cycle) {
  const cycles = assembly.cycles ?? [];
  const before = cycles[cycles.findIndex((/** @type {any} */ each) => each.key === cycle.key) - 1];
  if (before?.end?.how !== 'returned') return null;
  const back = (assembly.returns ?? []).find((/** @type {any} */ each) => each.key === before.end.return);
  return back?.to === cycle.station ? back : null;
}

/**
 * How the cycle started, in words: who started it and when, or the station a return sent it back
 * from, who sent it back and when.
 * @param {any} cycle
 * @param {any} back
 * @param {Map<string, string>} titles
 */
function start(cycle, back, titles) {
  const at = h('time', { datetime: cycle.started.at }, when(cycle.started.at));
  if (!back) return ['Started by ', actor(cycle.started.by), ', ', at];
  return ['Sent back from ', h('strong', {}, titles.get(back.from) ?? back.from), ' by ', actor(back.returned?.act.by ?? cycle.started.by), ', ', at];
}

/**
 * An issue a return names: its header, its prompt and the person's own words where they gave any.
 * @param {any} issue
 */
function returnIssue(issue) {
  const body = issue.version.body;
  const words = issue.answer?.words?.trim();
  return h(
    'li',
    { class: 'return-issue', dataset: { key: issue.key } },
    h('strong', {}, body.header ?? issue.id),
    h('p', {}, body.prompt),
    words ? h('p', { class: 'return-issue-words' }, words) : null,
  );
}

/**
 * The reason of each rejection the return `back` records, in its order, from the responses of
 * `blocks`.
 * @param {Map<string, any>} blocks
 * @param {any} back
 * @returns {string[]}
 */
function rejectionReasons(blocks, back) {
  const wanted = new Set(back.rejections ?? []);
  if (!wanted.size) return [];
  const responses = [...blocks.values()].flatMap((block) => block.responses ?? []);
  const reasons = new Map(responses.filter((response) => wanted.has(response.key)).map((response) => [response.key, response.reason]));
  return [...wanted].map((key) => reasons.get(key)).filter(Boolean);
}

/**
 * The person's prompt for the stage that the return `back` started `cycle` with: the reason of
 * each rejection the return records and every issue it names, or else its reason, in a fold open
 * until the person closes it, and kept so through each draw of the page.
 * @param {any} log
 * @param {any} cycle
 * @param {any} back
 */
function returnReason(log, cycle, back) {
  if (!back) return null;
  const blocks = back.issues?.length ? blocksByKey(log) : new Map();
  const issues = (back.issues ?? []).map((/** @type {string} */ key) => blocks.get(key)).filter(Boolean);
  if (!issues.length && !back.reason) return null;
  const key = log?.yardLog?.key;
  const [summary, prompt] = issues.length
    ? [
        `Prompt for the stage: ${count(issues.length, 'issue')}`,
        [...rejectionReasons(blocks, back).map((reason) => h('p', { class: 'return-reason' }, reason)), h('ol', { class: 'return-issues' }, issues.map(returnIssue))],
      ]
    : ['Prompt for the stage', h('p', { class: 'return-reason' }, back.reason)];
  return kept.details({ path: key ? `${key}/cycle/${cycle.key}/return` : null, open: true }, { class: 'fold cycle-return' }, h('summary', {}, summary), prompt);
}

/**
 * How the cycle ended, in words: the gate that ended it and who passed it, the return that sent
 * it back, the next station, the drop or the merge.
 * @param {any} cycle
 * @param {any} assembly
 * @param {Map<string, string>} titles
 */
function ending(cycle, assembly, titles) {
  const end = cycle.end;
  if (!end) return ['Under way'];
  const at = h('time', { datetime: end.act.at }, when(end.act.at));
  switch (end.how) {
    case 'gate':
      return ['Ended as ', h('span', { class: 'gate-id' }, end.gate ?? 'its gate'), ` passed by ${who(end.act.by)}, `, at];
    case 'returned': {
      const back = (assembly.returns ?? []).find((/** @type {any} */ each) => each.key === end.return);
      const to = titles.get(back?.to) ?? back?.to ?? 'an earlier station';
      return ['Sent back to ', h('strong', {}, to), ' by ', actor(back?.returned.act.by ?? end.act.by), ', ', at, back?.reason ? [': ', h('q', {}, back.reason)] : null];
    }
    case 'stage':
      return ['Ended as the next station began, ', at];
    case 'dropped':
      return ['Ended with the drop, ', at];
    default:
      return ['Ended with the merge, ', at];
  }
}

/**
 * The cycle's times, revisions and people, each where the read gives it.
 * @param {any} cycle
 */
function figures(cycle) {
  const seconds = (/** @type {number | undefined} */ value) => (value === undefined ? null : length(value * 1000));
  const items = [
    ['At work', seconds(cycle.atWork)],
    ['Waiting on you', seconds(cycle.waiting)],
    ['Paused', seconds(cycle.paused)],
    ['Revisions', cycle.revisions === undefined ? null : String(cycle.revisions)],
    ['People', cycle.people?.length ? cycle.people.map((/** @type {any} */ person) => person.name).join(', ') : null],
  ].filter(([, value]) => value !== null);
  if (!items.length) return null;
  return h('dl', { class: 'cycle-figures' }, items.map(([name, value]) => h('div', { class: 'stat' }, h('dt', {}, name), h('dd', {}, value))));
}

/**
 * Where a resume was made: the session, its host and the model of the agent that recorded it.
 * @param {any} resumed
 */
function resumedIn(resumed) {
  const agent = resumed.recordedBy ?? resumed.act.by;
  const parts = [agent?.session ? `session ${String(agent.session).slice(0, 8)}` : null, agent?.host ? hostName(agent.host) : null, resumed.model ?? null].filter(Boolean);
  return parts.length ? ` in ${parts.join(', ')}` : '';
}

/**
 * The pauses of the cycle, each with who or what paused it, when and why, and its resume.
 * @param {any} assembly
 * @param {any} cycle
 */
function pauses(assembly, cycle) {
  const held = pausesIn(assembly, cycle);
  if (!held.length) return null;
  return h(
    'ul',
    { class: 'cycle-pauses' },
    held.map((/** @type {any} */ pause) => {
      const since = pause.since ?? pause.paused.act.at;
      return h(
        'li',
        {},
        'Paused by ',
        pause.cause === 'interruption' ? 'an interruption' : actor(pause.paused.act.by),
        ', ',
        h('time', { datetime: since }, when(since)),
        pause.reason ? [': ', h('q', {}, pause.reason)] : null,
        pause.resumed
          ? ['; resumed ', h('time', { datetime: pause.resumed.act.at }, when(pause.resumed.act.at)), resumedIn(pause.resumed)]
          : '; not resumed yet',
      );
    }),
  );
}

/**
 * The commits of `cycle`, a cycle of the Assembly whose Yard Log is `log`, each with its hash,
 * subject, author, time and lines.
 * @param {any} log
 * @param {any} cycle
 */
function commits(log, cycle) {
  const made = cycle.end?.commits ?? [];
  if (!made.length) return null;
  const key = log?.yardLog?.key;
  return kept.details(
    { path: key ? `${key}/cycle/${cycle.key}/commits` : null, open: false },
    { class: 'fold cycle-commits' },
    h('summary', {}, count(made.length, 'commit')),
    h(
      'ul',
      {},
      made.map((/** @type {any} */ commit) => {
        const added = (commit.files ?? []).reduce((/** @type {number} */ sum, /** @type {any} */ file) => sum + file.added, 0);
        const removed = (commit.files ?? []).reduce((/** @type {number} */ sum, /** @type {any} */ file) => sum + file.removed, 0);
        return h(
          'li',
          { class: 'commit' },
          h('code', { title: commit.hash }, String(commit.hash).slice(0, 10)),
          ' ',
          h('span', { class: 'subject' }, commit.subject),
          ` by ${commit.author}, `,
          h('time', { datetime: commit.at }, when(commit.at)),
          ' ',
          h('span', { class: 'lines' }, h('ins', {}, `+${added}`), ' ', h('del', {}, `−${removed}`)),
        );
      }),
    ),
  );
}

/**
 * The four counts of `sums` in words, each as the page server gave it and one it gave none of as
 * not reported; or that none were counted.
 * @param {any} sums
 */
export function countWords(sums) {
  if (!sums) return 'no tokens counted yet';
  return COUNTS.map(([key, word]) => `${sums[key] === undefined ? 'not reported' : amount(sums[key])} ${word}`).join(', ');
}

/**
 * The cycle's four counts of tokens, as the page server summed them, and the way to the costs
 * opened at the cycle.
 * @param {any} log
 * @param {any} cycle
 * @param {CycleContext} context
 */
function cycleTokens(log, cycle, context) {
  const sums = (log.tokenSums?.cycles ?? []).find((/** @type {any} */ each) => each.cycle === cycle.key)?.tokens;
  return h(
    'p',
    { class: 'cycle-tokens' },
    'Tokens: ',
    countWords(sums),
    context.onCosts ? [' · ', h('button', { type: 'button', class: 'link costs-link', dataset: { cycle: cycle.key }, onclick: () => context.onCosts?.(cycle.key) }, 'See the costs')] : null,
  );
}

/**
 * The head of the record of `cycle`, a cycle of the Assembly `assembly` whose Yard Log is `log`.
 * @param {any} log
 * @param {any} assembly
 * @param {any} cycle
 * @param {CycleContext} context
 */
export function cycleHead(log, assembly, cycle, context) {
  const titles = stationTitles(assembly);
  const back = returnStarting(assembly, cycle);
  return h(
    'header',
    { class: 'cycle-head', parts: true },
    h('p', { class: 'cycle-facts' }, start(cycle, back, titles), '. ', ending(cycle, assembly, titles), '.'),
    returnReason(log, cycle, back),
    figures(cycle),
    pauses(assembly, cycle),
    commits(log, cycle),
    cycleTokens(log, cycle, context),
  );
}
