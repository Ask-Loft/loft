// The head of a station's record, of the cycle shown. Beside the station's title, once the Assembly
// has had more than one cycle, stand when the cycle started and its figures, whose tokens lead to
// the costs opened at it. Beneath it: the return that started it, the station it came back from,
// who sent it back and the prompt for the stage, the reason of each rejection the return records
// and each issue it names, or else its reason, in a fold kept as the person leaves it; the gate
// that ended it and who passed it, or the station a return sent it to, who sent it back and why;
// each pause, who or what made it and why, and when it resumed, in which session, host and model,
// or that the merge ended it; and each commit with the lines it added and removed.

import { blocksByKey } from '../activity/yard-log.js';
import { h } from '../dom.js';
import { count, hostName, when } from '../format.js';
import { actor } from '../agents.js';
import { marked } from '../drawing/icons.js';
import { timed } from '../drawing/time.js';
import * as kept from '../drawing/kept.js';
import { endedAt, mergedAt, stationTitles } from './assembly.js';
import { figuresOf, startFigure } from './head/figures.js';
import { pausesIn } from './records.js';

/**
 * @typedef {import('./assembly.js').Cycle} Cycle
 * @typedef {{ onCosts?: (cycle: string) => void }} CycleContext
 */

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

/** Words a reader hears where the page shows an icon or nothing. @param {string} words */
const unseen = (words) => h('span', { class: 'sr-only' }, words);

/** @param {import('../drawing/icons.js').IconName} name @param {string} words */
const mark = (name, words) => marked(name, words, ['cycle-mark', `cycle-mark--${name}`]);

/**
 * Something that happened to a cycle, each part after the last: an icon of what it was with the
 * station or the gate it names, who did it and when.
 * @param {...any} parts
 */
const event = (...parts) => h('span', { class: 'cycle-event' }, parts);

/** Who did it, for a reader after `by`. @param {any} by */
const doneBy = (by) => [unseen(' by '), actor(by), unseen(', ')];

/**
 * The station a return sent the cycle back from, who sent it back and when.
 * @param {any} cycle
 * @param {any} back
 * @param {Map<string, string>} titles
 */
function sentBack(cycle, back, titles) {
  return event(
    mark('returned', 'Sent back from'),
    h('strong', {}, titles.get(back.from) ?? back.from),
    doneBy(back.returned?.act.by ?? cycle.started.by),
    mark('start', 'Started'),
    timed(cycle.started.at),
  );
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
 * How the cycle, which has ended, ended, and when: the gate that ended it and who passed it, the
 * return that sent the Assembly back, with its reason, the next station, the drop or the merge,
 * each with who ended it but the merge, whose act is that of whoever learned of it, from the forge
 * or the base branch. The merge ended it when the Assembly was merged, where the merge records
 * that time.
 * @param {any} cycle
 * @param {any} assembly
 * @param {Map<string, string>} titles
 */
function ending(cycle, assembly, titles) {
  const end = cycle.end;
  const at = [mark('shipped', 'Ended'), timed(endedAt(cycle, assembly))];
  switch (end.how) {
    case 'gate':
      return event(mark('gate', 'Passed the gate'), h('strong', {}, end.gate?.replaceAll('-', ' ') ?? 'its gate'), doneBy(end.act.by), at);
    case 'returned': {
      const back = (assembly.returns ?? []).find((/** @type {any} */ each) => each.key === end.return);
      const to = titles.get(back?.to) ?? back?.to ?? 'an earlier station';
      return event(mark('returned', 'Sent back to'), h('strong', {}, to), doneBy(back?.returned.act.by ?? end.act.by), at, back?.reason ? h('q', {}, back.reason) : null);
    }
    case 'stage': {
      const stations = [...titles.keys()];
      const next = titles.get(stations[stations.indexOf(cycle.station) + 1] ?? '') ?? 'the next station';
      return event(mark('next', 'Went on to'), h('strong', {}, next), doneBy(end.act.by), at);
    }
    case 'dropped':
      return event(mark('cross', 'Ended with'), h('strong', {}, 'the drop'), doneBy(end.act.by), at);
    default:
      return event(mark('next', 'Ended with'), h('strong', {}, 'the merge'), at);
  }
}

/**
 * Where a resume was made: the session, its host and the model of the agent that recorded it.
 * @param {any} resumed
 */
function resumedIn(resumed) {
  const agent = resumed.recordedBy ?? resumed.act.by;
  const parts = [agent?.session ? `session ${String(agent.session).slice(0, 8)}` : null, agent?.host ? hostName(agent.host) : null, resumed.model ?? null].filter(Boolean);
  return parts.length ? h('span', {}, `in ${parts.join(', ')}`) : null;
}

/**
 * How `pause` of `assembly` ended: with its resume, or with the merge or the drop, whose record
 * records the interruption it ended too, by its own act, though no one resumed the Assembly.
 * @param {any} pause
 * @param {any} assembly
 */
function pauseEnding(pause, assembly) {
  const { resumed } = pause;
  if (!resumed) return event('not resumed yet');
  if (resumed.act.revision === assembly.merged?.act.revision) {
    return event(mark('next', 'Ended with'), h('strong', {}, 'the merge'), timed(mergedAt(assembly)));
  }
  if (resumed.act.revision === assembly.dropped?.act.revision) {
    return event(mark('cross', 'Ended with'), h('strong', {}, 'the drop'), timed(resumed.act.at));
  }
  return event(mark('start', 'Resumed'), timed(resumed.act.at), resumedIn(resumed));
}

/**
 * The pauses of the cycle, each with who or what paused it, when and why, and how it ended.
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
        event(
          mark('pause', 'Paused'),
          pause.cause === 'interruption' ? [unseen('by '), h('strong', {}, 'an interruption'), unseen(', ')] : doneBy(pause.paused.act.by),
          timed(since),
          pause.reason ? h('q', {}, pause.reason) : null,
        ),
        pauseEnding(pause, assembly),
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
          unseen(' by '),
          actor({ name: commit.author }),
          ' ',
          timed(commit.at),
          ' ',
          h('span', { class: 'lines' }, h('ins', {}, `+${added}`), ' ', h('del', {}, `−${removed}`)),
        );
      }),
    ),
  );
}

/**
 * When `cycle` started and its figures, beside the title of its station's record, its tokens
 * leading to the costs opened at it. None for an Assembly's only cycle, whose figures its head
 * gives.
 * @param {any} log
 * @param {any} assembly
 * @param {any} cycle
 * @param {CycleContext} context
 */
export function cycleFigures(log, assembly, cycle, context) {
  if ((assembly.cycles ?? []).length < 2) return null;
  const sums = (log.tokenSums?.cycles ?? []).find((/** @type {any} */ each) => each.cycle === cycle.key)?.tokens;
  return h(
    'div',
    { class: 'cycle-figures figures', parts: true },
    startFigure('cycle', cycle.started, when(cycle.started.at)),
    figuresOf('cycle', cycle, sums, () => context.onCosts?.(cycle.key)),
  );
}

/**
 * The head of the record of `cycle`, a cycle of the Assembly `assembly` whose Yard Log is `log`:
 * none where nothing sent it back, ended it, paused it or was committed in it.
 * @param {any} log
 * @param {any} assembly
 * @param {any} cycle
 */
export function cycleHead(log, assembly, cycle) {
  const titles = stationTitles(assembly);
  const back = returnStarting(assembly, cycle);
  const parts = [
    back || cycle.end
      ? h('p', { class: 'cycle-facts' }, back ? sentBack(cycle, back, titles) : null, cycle.end ? ending(cycle, assembly, titles) : null)
      : null,
    returnReason(log, cycle, back),
    pauses(assembly, cycle),
    commits(log, cycle),
  ].filter(Boolean);
  return parts.length ? h('header', { class: 'cycle-head', parts: true }, parts) : null;
}
