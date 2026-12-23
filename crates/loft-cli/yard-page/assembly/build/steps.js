// The steps of a task: one bar with a segment for each step, as long as its share of the task's
// tokens and colored by what the step was, study, changes or checks, with the share of each in
// words; then each step in the order they began, with when it began, its time at work, its model
// requests, its four counts, the tools it called and the programs its checks ran. The page server
// works the steps and every sum out, from the event logs its machine keeps.

import { h } from '../../dom.js';
import { count, length, tokens as amount, when } from '../../format.js';
import { launchedName } from '../../agents.js';
import * as kept from '../../drawing/kept.js';
import { COUNTERS } from '../../activity/token-counts.js';
import { segmentBar, segmentKey } from './bar.js';

/**
 * @typedef {import('../../activity/token-counts.js').Counts} Counts
 * @typedef {{ tokens: Counts, total: number, seconds: number, requests: number, requestsPartial?: true }} Took
 * @typedef {Took & { kind: string, host: string, session: string, agent?: { id: string, type: string, launcher?: import('../../delegates.js').Launcher },
 *   started: string, ended: string, tools: { tool: string, calls: number }[], programs: string[] }} Step
 * @typedef {Took & { task: string, work: (Took & { kind: string })[], steps: Step[] }} TaskSteps
 */

/** What a step was, in words. @type {Record<string, string>} */
const KINDS = { study: 'Study', change: 'Changes', check: 'Checks' };

/** The heads of the four counts. @type {Record<string, string>} */
const HEADS = { input: 'Input', cacheRead: 'Cache read', cacheWrite: 'Cache write', output: 'Output' };

/** What a task says whose steps another machine keeps. */
const ELSEWHERE = 'The steps of a task are kept only on the machine its agent worked on';

/**
 * The tokens the task `key` took, as the page server summed them; none where none were counted.
 * @param {any} log
 * @param {string} key
 * @returns {Counts | undefined}
 */
export function tokensOf(log, key) {
  return (log.tokenSums?.tasks ?? []).find((/** @type {any} */ each) => each.task === key)?.tokens;
}

/**
 * The steps the page server gives of the task `key`, none where its machine keeps none.
 * @param {any} log
 * @param {string} key
 * @returns {TaskSteps | undefined}
 */
function stepsOf(log, key) {
  return (log.taskSteps ?? []).find((/** @type {TaskSteps} */ each) => each.task === key && each.steps.length);
}

/**
 * How many of the tasks whose tokens were counted have their steps on another machine, with why;
 * none where this one keeps them all.
 * @param {any} log
 */
export function elsewhere(log) {
  const without = (log.tokenSums?.tasks ?? []).filter((/** @type {any} */ each) => !stepsOf(log, each.task)).length;
  return without ? h('p', { class: 'steps-elsewhere' }, `${ELSEWHERE}: ${count(without, 'task')} above ${without === 1 ? 'shows' : 'show'} none.`) : null;
}

/**
 * The part of `all` that `part` is, as a whole percentage, less than one said so.
 * @param {number} part
 * @param {number} all
 */
function share(part, all) {
  const percent = all ? (100 * part) / all : 0;
  return percent > 0 && percent < 1 ? 'under 1%' : `${Math.round(percent)}%`;
}

/**
 * The number of model requests in `took`, as `words` say it: no more than a lower bound, or none at all,
 * where a host counted a group of them together and did not say how many.
 * @param {Took} took
 * @param {(number: number) => string} words
 * @param {string} none
 */
function requestsOf({ requests, requestsPartial }, words, none) {
  if (!requestsPartial) return words(requests);
  return requests ? `at least ${words(requests)}` : none;
}

/** @param {number} seconds */
const atWork = (seconds) => length(seconds * 1000);

/** The agent of a step, as one key. @param {Step} step */
const agentOf = (step) => [step.host, step.session, step.agent?.id ?? 'main'].join('/');

/**
 * The tools a step called, each with the number of its calls, the most called first, and the
 * programs its checks ran.
 * @param {Step} step
 */
function did(step) {
  const tools = [...step.tools].sort((a, b) => b.calls - a.calls).map(({ tool, calls }) => `${tool} ${calls}`);
  const ran = step.programs.length ? [tools.length ? '; ran ' : 'Ran ', step.programs.map((program, index) => [index ? ', ' : '', h('code', {}, program)])] : null;
  return tools.length || ran ? h('p', { class: 'step-tools' }, tools.join(', '), ran) : null;
}

/**
 * A step as a row: what it was, with its agent where more than one worked on the task, then what
 * it did.
 * @param {Step} step
 * @param {number} all the task's tokens
 * @param {boolean} several
 */
function stepRow(step, all, several) {
  const who = step.agent ? launchedName(step.agent.launcher, `${step.agent.type || 'Subagent'} `, h('code', {}, step.agent.id)) : 'Main agent';
  return h(
    'tr',
    { class: 'step', dataset: { kind: step.kind } },
    h(
      'th',
      { scope: 'row' },
      h('span', { class: ['segment-dot', `segment--${step.kind}`], 'aria-hidden': 'true' }),
      KINDS[step.kind] ?? step.kind,
      h('span', { class: 'step-share' }, share(step.total, all)),
      several ? h('span', { class: 'step-agent' }, who) : null,
      did(step),
    ),
    h('td', {}, h('time', { datetime: step.started }, when(step.started))),
    h('td', { class: 'number' }, atWork(step.seconds)),
    h('td', { class: 'number' }, requestsOf(step, String, 'Not reported')),
    COUNTERS.map((key) => {
      const counted = /** @type {Record<string, any>} */ (step.tokens)[key];
      return h('td', { class: 'number', title: counted === undefined ? 'Not reported' : counted.toLocaleString() }, counted === undefined ? 'Not reported' : amount(counted));
    }),
  );
}

/**
 * The steps of `taken`, beneath their bar and the share of each kind of work.
 * @param {TaskSteps} taken
 */
function stepsTable(taken) {
  const several = new Set(taken.steps.map(agentOf)).size > 1;
  return h(
    'div',
    { class: 'table-wrap', parts: true },
    h(
      'table',
      { class: 'steps-table', parts: true },
      h('thead', {}, h('tr', {}, h('th', { scope: 'col' }, 'Step'), h('th', { scope: 'col' }, 'Began'), ['At work', 'Requests', ...COUNTERS.map((key) => HEADS[key])].map((word) => h('th', { scope: 'col', class: 'number' }, word)))),
      h('tbody', { parts: true }, taken.steps.map((step) => stepRow(step, taken.total, several))),
    ),
  );
}

/**
 * What the steps of `taken` come to: their number, their time at work and their requests.
 * @param {TaskSteps} taken
 */
function summed(taken) {
  return `${count(taken.steps.length, 'step')}, ${atWork(taken.seconds)} at work, ${requestsOf(taken, (number) => count(number, 'request'), 'requests not reported')}`;
}

/**
 * The steps of the task `key` of the Yard Log `log`, where its tokens were counted: the bar, the
 * share of each kind of work in words, and each step, in a fold kept under `name` and open first
 * where `open`; with what another machine keeps of them said so.
 * @param {any} log
 * @param {string} key
 * @param {{ name: string, open: boolean }} fold
 */
export function taskSteps(log, key, { name, open }) {
  const counted = tokensOf(log, key);
  if (!counted) return null;
  const taken = stepsOf(log, key);
  if (!taken) return h('p', { class: 'steps-elsewhere' }, `${ELSEWHERE}.`);
  const missing = COUNTERS.some((name) => {
    const [held, all] = [taken.tokens, counted].map((counts) => /** @type {Record<string, any>} */ (counts)[name] ?? 0);
    return held < all;
  });
  const shares = taken.work.map((work) => ({ kind: work.kind, words: `${KINDS[work.kind] ?? work.kind} ${share(work.total, taken.total)}, ${atWork(work.seconds)}` }));
  const segments = taken.steps.map((step) => ({ kind: step.kind, amount: step.total, title: `${KINDS[step.kind] ?? step.kind}, ${share(step.total, taken.total)} of its tokens, ${atWork(step.seconds)}` }));
  return h(
    'section',
    { class: 'task-steps', 'aria-label': 'Steps', parts: true },
    segmentBar(segments, `Its steps by their share of its tokens: ${shares.map(({ words }) => words).join('; ')}`),
    segmentKey(shares),
    kept.details({ path: `${key}/${name}`, open }, { class: 'fold steps-fold', parts: true }, h('summary', {}, summed(taken)), stepsTable(taken)),
    missing ? h('p', { class: 'steps-elsewhere' }, `${ELSEWHERE}, and some of its tokens were counted on another.`) : null,
  );
}
