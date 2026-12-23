// The tokens Yard Log took: the four counts in all as a row of figures, with the number of
// requests not counted beside them, then one table of their breakdowns, by stage with each
// subagent's share beneath it, by session, by agent and model, and by submission, each count
// right-aligned in digits of one width with a thin bar of its share; beneath it, apart, what the
// sessions spent before Yard Log was opened; then which agent hosts report what, and what the
// counts may leave out. Nothing folds.

import { add, h } from '../dom.js';
import { tokens as amount, count as counted, when } from '../format.js';
import { NOT_REPORTED, agentRows, launchedName, sessionRows } from '../agents.js';
import { COUNTERS as KEYS, any, summary as keyed } from './token-counts.js';

/**
 * A row of a breakdown: its name, its counts, none where it spans them all, its kind, as the
 * classes it is drawn with, and how many steps in it stands where that is more than one.
 * @typedef {[any, import('./token-counts.js').Counts | null, string?, number?]} Row
 */

/** @type {Record<string, string>} */
const WORDS = { input: 'Input', cacheRead: 'Cache read', cacheWrite: 'Cache write', output: 'Output' };
/** Each counter with its word, in display order. */
const COUNTS = KEYS.map((key) => [key, WORDS[key]]);

/**
 * A count, with a bar of its share of Yard Log's count of that kind in all, marked partial where
 * a request with that count unreported counts toward it.
 * @param {number | undefined} count
 * @param {number | undefined} all
 * @param {string} word
 * @param {boolean} [partial]
 */
function cell(count, all, word, partial = false) {
  if (count === undefined) return h('td', { class: 'number', title: 'Unavailable' }, 'Unavailable');
  const mark = partial ? h('span', { class: 'partial-mark', title: 'A request with this count unreported counts toward it' }, ' partial') : null;
  if (all === undefined) return h('td', { class: 'number', title: `${count.toLocaleString()} recorded` }, amount(count), mark);
  const share = all ? count / all : 0;
  return h(
    'td',
    { class: ['number', partial ? 'is-partial' : null], title: `${count.toLocaleString()} · ${Math.round(share * 100)}% of recorded ${word.toLowerCase()}` },
    amount(count),
    mark,
    h('span', { class: 'share', 'aria-hidden': 'true' }, h('span', { class: 'share-fill', style: `width:${share * 100}%` })),
  );
}

/**
 * The cells of a row's counts: one across them all where the agent's host reports none.
 * @param {import('./token-counts.js').Counts} counts
 * @param {import('./token-counts.js').Counts} all
 * @param {boolean} marked
 */
function countsOf(counts, all, marked) {
  if (counts === NOT_REPORTED) return h('td', { class: 'number', colspan: String(COUNTS.length) }, 'Not reported');
  return COUNTS.map(([key, word]) => cell(counts[key], all[key], word, marked && Boolean(counts.partial?.includes(key))));
}

/**
 * Every breakdown in one table, whose columns are the four counts: a group of rows for each, a row
 * with no counts across them all. With `marked`, each count a request with that count unreported
 * counts toward is marked partial.
 * @param {{ by: string, title: any, rows: Row[] }[]} groups
 * @param {import('./token-counts.js').Counts} all
 * @param {{ marked?: boolean }} [options]
 */
export function breakdowns(groups, all, { marked = false } = {}) {
  return h(
    'div',
    { class: 'table-wrap', parts: true },
    h(
      'table',
      { class: 'tokens-table', parts: true },
      h('thead', {}, h('tr', {}, h('td', {}), COUNTS.map(([, word]) => h('th', { scope: 'col', class: 'number' }, word)))),
      groups.map(({ by, title, rows }) =>
        h(
          'tbody',
          { id: `by-${by}`, dataset: { by }, parts: true },
          h('tr', { class: 'group' }, h('th', { scope: 'rowgroup', colspan: String(COUNTS.length + 1) }, title)),
          rows.map(([name, counts, kind, depth = 0]) =>
            h(
              'tr',
              { ...(kind ? { class: depth > 1 ? `${kind} is-deeper` : kind } : {}), ...(depth > 1 ? { style: `--steps: ${depth}` } : {}) },
              counts
                ? [h('th', { scope: 'row' }, name), countsOf(counts, all, marked)]
                : h('td', { colspan: String(COUNTS.length + 1) }, name),
            ),
          ),
        ),
      ),
    ),
  );
}

/**
 * A session, by the start of its id, with when its first and last counted requests ended.
 * @param {{ host?: string, session: string, firstEnded?: string, lastEnded?: string }} session
 */
export function sessionName(session) {
  return [
    session.host ? h('span', { class: 'host' }, `${session.host} · `) : null,
    h('code', { title: session.session }, String(session.session).slice(0, 8)),
    session.firstEnded ? h('span', { class: 'span' }, `${when(session.firstEnded)} – ${when(session.lastEnded)}`) : null,
  ];
}

/**
 * The four counts in all, each a figure under its name, and beside them the number of requests
 * not counted, where there are any.
 * @param {import('./token-counts.js').Counts} all
 * @param {number} [notCounted]
 */
export function totals(all, notCounted = 0) {
  return h(
    'dl',
    { class: 'token-totals' },
    COUNTS.map(([name, word]) => {
      const value = all[name];
      return h(
        'div',
        { class: 'stat' },
        h('dt', {}, word),
        h('dd', { title: value === undefined ? 'Unavailable' : String(value) }, value === undefined ? 'Unavailable' : amount(value)),
      );
    }),
    notCounted > 0
      ? h(
          'div',
          { class: 'stat not-counted' },
          h('dt', {}, 'Not counted'),
          h('dd', { title: 'Model requests dropped before they reached the page server: their tokens are in no count' }, counted(notCounted, 'request')),
        )
      : null,
  );
}

/**
 * What the sessions spent before Yard Log kept their first event, apart beneath the table, under
 * `heading`: for each agent and model, with no share of any subtotal, since it adds to none.
 * @param {any} log
 * @param {import('./token-counts.js').AgentApart[]} before
 * @param {string} heading
 */
export function spentBefore(log, before, heading) {
  if (!before.length) return null;
  return h('div', { class: 'tokens-before' }, breakdowns([{ by: 'before', title: heading, rows: agentRows(before, log) }], {}));
}

/**
 * The tokens section of a Yard Log.
 * @param {any} log
 */
export function tokensView(log) {
  const summary = keyed(log.tokenSums);
  // The view's tab names it; the view repeats no heading of its own, and is named for a reader.
  const section = h('section', { class: 'tokens', id: 'tokens', 'aria-label': 'Tokens', parts: true });
  const note = h(
    'p',
    { class: 'tokens-note' },
    'Usage includes requests reported by each adapter. Requests a host makes inside its own tools may be outside these counts.',
  );
  const reporting = reportingOf(log.activity ?? []);
  if (summary.partial) add(section, h('p', { class: 'token-coverage', role: 'status' }, 'Token accounting: partial. Percentages show shares of recorded usage.'));
  if (!summary.counted) {
    add(section, h('p', { class: 'empty' }, 'No tokens have been counted yet.'), reporting, note);
    return section;
  }
  const stages = (log.stages ?? []).flatMap((stage) => {
    const sums = summary.stages.get(stage.key);
    return [
      [stage.version.body.title, sums?.tokens ?? zeroFor(summary.sessions, stage.owner)],
      // Each subagent that worked for the stage, its counts within the stage's.
      ...(sums?.agents ?? []).map(({ type, agent, delegate, tokens }) => [launchedName(delegate?.launcher, `${type} `, h('code', {}, agent)), tokens, 'within is-subagent']),
    ];
  });
  if (any(summary.noStage)) stages.push([h('span', { class: 'no-stage' }, 'Under no stage'), summary.noStage]);
  const submissions = (log.sent ?? [])
    .filter((submission) => summary.submissions.has(submission.key))
    .map((submission) => {
      const sent = submission.changes.find((change) => change.what === 'sent');
      return [`Sent ${when(sent?.act.at)}`, summary.submissions.get(submission.key)];
    });
  const groups = [
    { by: 'stage', title: 'By stage', rows: stages },
    { by: 'session', title: 'By session', rows: sessionRows(summary.sessions, log, sessionName) },
    { by: 'agent', title: 'By agent and model', rows: agentRows(summary.agentsApart, log) },
    { by: 'submission', title: 'While a submission was open', rows: submissions },
  ].filter((group) => group.rows.length);
  add(
    section,
    totals(summary.all, summary.notCounted),
    breakdowns(groups, summary.all),
    spentBefore(log, summary.before, 'Before Yard Log was opened, in none of the counts above'),
    reporting,
    note,
  );
  return section;
}

/** Recorded zero only for counters this session actually reports. @param {any[]} sessions @param {any} owner */
function zeroFor(sessions, owner) {
  const file = sessions.find((file) => file.session === owner?.session && file.host === owner?.host);
  return Object.fromEntries(KEYS.filter((key) => file?.tokens?.[key] !== undefined).map((key) => [key, 0]));
}

/** The integration available from each session, including ones with no measured usage. @param {any[]} activities */
function reportingOf(activities) {
  if (!activities.length) return null;
  return h('div', { class: 'reporting-coverage' }, h('h4', {}, 'Reporting coverage'), h('ul', {}, activities.map((activity) => {
    const host = activity.host;
    const descriptor = activity.adapter;
    if (!descriptor) return h('li', {}, `${host} · ${activity.session}: reporting coverage unknown.`);
    const caps = descriptor.capabilities ?? {};
    const available = (flag) => flag ? 'available' : 'unavailable';
    const usage = (caps.usage ?? []).length ? `Usage: ${caps.usage.join(', ')}.` : 'Usage unavailable.';
    return h('li', {}, `${host} · ${activity.session} (${descriptor.version}): ${usage} Activity ${available((caps.events ?? []).length)}. Native questions ${available(caps.nativeQuestions)}. Native plans ${available(caps.nativePlans)}. Task mirroring ${available(caps.taskMirroring)}.`);
  })));
}
