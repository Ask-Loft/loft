// The checks of Build's record and of QA's, in one form: headed by how many of them stand as passed,
// a row for each check, an icon of how it stands before its command and, at its right, when its
// latest run started and how long it ran, with the exit code of one that failed. Beneath the row
// stand the run's summary and the check's earlier runs, in a fold headed by how many of them passed,
// failed and were interrupted.

import { h, markdown } from '../dom.js';
import { length, when } from '../format.js';
import * as kept from '../drawing/kept.js';
import { marked } from '../drawing/icons.js';
import { stripHead } from '../drawing/strip.js';

/** @typedef {import('./records.js').Check} Check */

/**
 * How a check or a run stands, as an icon and its words.
 * @type {Record<string, [import('../drawing/icons.js').IconName, string]>}
 */
const STATES = {
  passed: ['check', 'Passed'],
  failed: ['cross', 'Failed'],
  interrupted: ['pause', 'Interrupted'],
  running: ['working', 'Running'],
  'not yet run': ['circle', 'Not yet run'],
};

/** The class that colors what stands as `state`. @param {string} state */
const colored = (state) => `check--${state.replaceAll(' ', '-')}`;

/** @param {string} state */
function stateIcon(state) {
  const [name, words] = STATES[state] ?? ['circle', state];
  return marked(name, words, ['check-icon', colored(state), state === 'running' ? 'is-turning' : null]);
}

/**
 * What a run says at its right: its exit code where it failed, when it started and how long it ran.
 * @param {any} run
 */
function runMeta(run) {
  return h(
    'span',
    { class: 'row-meta' },
    run.state === 'failed' && run.exit !== undefined ? h('span', { class: 'run-exit' }, `exit ${run.exit}`) : null,
    h('span', { class: 'run-fact' }, marked('start', 'Started'), h('time', { datetime: run.started.at }, when(run.started.at))),
    run.seconds === undefined ? null : h('span', { class: 'run-fact' }, marked('clock', 'Ran for'), h('span', { class: 'run-took' }, length(run.seconds * 1000))),
  );
}

/** What the agent said a run found. @param {any} run */
const summaryOf = (run) => markdown(run.summaryHtml, run.summary, 'run-summary');

/**
 * A run after the latest: how it ended, its summary and what stands at its right.
 * @param {any} run
 */
function earlierRun(run) {
  return h('li', { class: 'run', dataset: { key: run.key } }, stateIcon(run.state), summaryOf(run) ?? h('p', { class: 'run-summary is-none' }, 'No summary'), runMeta(run));
}

/**
 * The runs of a check before its latest, folded beneath their number and how many of them ended in
 * each way.
 * @param {string | null} path
 * @param {any[]} earlier
 */
function earlierRuns(path, earlier) {
  if (!earlier.length) return null;
  const counts = Object.entries(STATES).flatMap(([state, [name, words]]) => {
    const those = earlier.filter((run) => run.state === state).length;
    return those ? [h('span', { class: ['run-count', colored(state)] }, marked(name, words), String(those))] : [];
  });
  return kept.details(
    { path, open: false },
    { class: 'fold earlier-runs' },
    h('summary', {}, h('span', { class: 'earlier-count' }, `${earlier.length} earlier`), counts),
    h('ul', { class: 'runs' }, earlier.map(earlierRun)),
  );
}

/**
 * The checks of `station` as a list of its record: none where it has none.
 * @param {any} log
 * @param {string} station
 * @param {Check[]} checks
 */
export function checksPart(log, station, checks) {
  if (!checks.length) return null;
  const key = log.yardLog?.key;
  const passed = checks.filter(({ state }) => state === 'passed').length;
  return h(
    'section',
    { class: ['checks-part', 'strip', `${station}-checks`], parts: true },
    stripHead('Checks', `${passed} of ${checks.length} passed`),
    h(
      'ul',
      { class: 'checks', parts: true },
      checks.map(({ check, state, last, earlier }) =>
        h(
          'li',
          { class: ['check', colored(state)], dataset: { check } },
          stateIcon(state),
          h(
            'div',
            { class: 'check-body' },
            h('p', { class: 'check-line' }, h('code', { class: 'check-name' }, check), last ? runMeta(last) : null),
            last ? summaryOf(last) : null,
            earlierRuns(key ? `${key}/check/${station}/${check}/earlier` : null, earlier),
          ),
        ),
      ),
    ),
  );
}
