// QA's record: its proof, how many of the spec diff's criteria have a passing test with each
// criterion, the tests linked to it and the tasks that build it; each check declared at QA with
// its last run in QA's last cycle and its earlier runs beneath it; its last `findings` view; and its
// issues, how many are closed, each with what it stands on, the station the person sent it to and
// what closed it.

import { h } from '../dom.js';
import * as kept from '../drawing/kept.js';
import { issuesOf, checksAtQa, lastFindings, runsByKey } from './records.js';
import { loftView } from '../loft/index.js';
import { runItem } from './build/build.js';

/**
 * A test as the trace view recorded it, by its name and its file.
 * @param {any} test
 */
function testName(test) {
  if (typeof test === 'string') return test;
  return [test.name, test.file ? ` in ${test.file}` : ''].join('');
}

/**
 * QA's proof: the count of criteria with a passing test, out of those the spec diff adds and
 * changes, and each criterion with its tests and the tasks that build it, to which it leads.
 * @param {any} assembly
 * @param {import('./build/criteria.js').Links} links
 */
function proof(assembly, links) {
  const held = assembly.qa?.proof;
  if (!held) return h('p', { class: 'empty' }, 'QA has not begun.');
  const criteria = held.criteria ?? [];
  if (!held.view) return h('section', { class: 'qa-proof' }, h('h3', {}, 'Proof'), h('p', { class: 'empty' }, held.note ?? 'No trace view is recorded yet.'));
  const passing = criteria.filter((/** @type {any} */ criterion) => criterion.passes).length;
  return h(
    'section',
    { class: 'qa-proof', parts: true },
    h('h3', {}, `Proof: ${passing} of ${criteria.length} criteria have a passing test`),
    h(
      'ul',
      { class: 'proof-criteria', parts: true },
      criteria.map((/** @type {any} */ criterion) =>
        h(
          'li',
          { class: criterion.passes ? 'passes' : 'fails', dataset: { key: criterion.key ?? '' } },
          h('span', { class: 'proof-mark' }, criterion.passes ? 'Passes' : 'Not yet'),
          ' ',
          links.criterion({ key: criterion.key ?? '', label: criterion.label, name: criterion.name ?? '' }),
          criterion.tests?.length
            ? h('ul', { class: 'proof-tests' }, criterion.tests.map((/** @type {any} */ test) => h('li', {}, h('code', {}, testName(test)))))
            : h('p', { class: 'proof-none' }, criterion.unverified ? `Unverified: ${criterion.unverified}` : 'No test is linked.'),
          links.built(criterion.key),
        ),
      ),
    ),
  );
}

/**
 * Each check declared at QA, with its last run in QA's last cycle and its earlier runs beneath it.
 * @param {any} log
 * @param {any} assembly
 */
function checks(log, assembly) {
  const declared = checksAtQa(log, assembly);
  if (!declared.length) return h('section', { class: 'qa-checks' }, h('h3', {}, 'Checks'), h('p', { class: 'empty' }, 'No check is declared at QA.'));
  return h(
    'section',
    { class: 'qa-checks', parts: true },
    h('h3', {}, 'Checks'),
    h(
      'ul',
      { class: 'checks', parts: true },
      declared.map(({ check, state, last, earlier }) =>
        h(
          'li',
          { class: ['check', `state--${state.replaceAll(' ', '-')}`] },
          h('code', {}, check),
          ' ',
          h('span', { class: 'check-state' }, state),
          last ? h('ul', { class: 'runs' }, runItem(last)) : null,
          earlier.length
            ? kept.details(
                { path: log.yardLog?.key ? `${log.yardLog.key}/check/${check}/earlier` : null, open: false },
                { class: 'fold earlier-runs' },
                h('summary', {}, `${earlier.length} earlier`),
                h('ul', { class: 'runs' }, earlier.map(runItem)),
              )
            : null,
        ),
      ),
    ),
  );
}

/**
 * What an issue stands on, in words: a run, a finding of a view, or a review's finding.
 * @param {any} issue
 * @param {Map<string, any>} runs
 */
function standsOn(issue, runs) {
  const on = issue.version.body.issue ?? {};
  if (on.run) return ['the run of ', h('code', {}, runs.get(on.run)?.check ?? on.run)];
  if (on.view) return [`the finding ${on.rule ?? ''}`.trimEnd(), on.node ? [' on ', h('code', {}, on.node)] : null];
  return ['a review: ', h('q', {}, on.review ?? '')];
}

/**
 * What closed an issue: a later passing run, a later findings view, or a task with its commit.
 * @param {any} closure
 * @param {Map<string, any>} runs
 */
function closedBy(closure, runs) {
  if (!closure) return 'open';
  if (closure.by === 'run') return ['closed by the passing run of ', h('code', {}, runs.get(closure.run)?.check ?? closure.run)];
  if (closure.by === 'view') return 'closed by a later findings view without its finding';
  return ['closed by a task, commit ', h('code', {}, String(closure.commit ?? '').slice(0, 10))];
}

/**
 * Where the person sent `issue`, in words: to the station before QA their answer picked, which
 * issues answered together reach in turn from the earliest of them, or kept at QA. An issue raised
 * before the station `order` was titled Intent was answered with the title it had then, Order.
 * @param {any} issue
 * @param {any} assembly
 */
function sentTo(issue, assembly) {
  if (!issue.answer) return 'not answered yet';
  const picked = issue.answer.labels?.[0];
  const station = (assembly.line?.stations ?? []).find((/** @type {any} */ each) => (
    each.title === picked || (each.id === 'order' && picked === 'Order')
  ));
  return station && station.id !== 'qa' ? `sent to ${station.title}` : 'kept at QA';
}

/**
 * QA's issues: how many are closed out of those raised, each with what it stands on, the station
 * the person sent it to and what closed it.
 * @param {any} log
 * @param {any} assembly
 */
function issues(log, assembly) {
  const { issues: raised, closed } = issuesOf(log);
  const runs = runsByKey(log);
  return h(
    'section',
    { class: 'qa-issues', parts: true },
    h('h3', {}, `Issues: ${closed} of ${raised.length} closed`),
    raised.length
      ? h(
          'ul',
          { class: 'issues', parts: true },
          raised.map((issue) => {
            const sent = sentTo(issue, assembly);
            return h(
              'li',
              { class: ['issue', issue.closure ? 'is-closed' : 'is-open'], dataset: { key: issue.key } },
              h('strong', {}, issue.version.body.header ?? issue.version.body.prompt),
              h('p', { class: 'issue-facts' }, 'Stands on ', standsOn(issue, runs), `; ${sent}; `, closedBy(issue.closure, runs), '.'),
            );
          }),
        )
      : h('p', { class: 'empty' }, 'No issue is raised.'),
  );
}

/**
 * QA's record.
 * @param {any} log
 * @param {any} assembly
 * @param {import('./build/criteria.js').Links} links
 */
export function qaRecord(log, assembly, links) {
  const findings = lastFindings(log);
  return h(
    'section',
    { class: 'station-part qa-record', parts: true },
    proof(assembly, links),
    checks(log, assembly),
    h('section', { class: 'qa-findings', parts: true }, h('h3', {}, 'Findings'), findings ? loftView(findings.version.body, { branch: log.yardLog?.branch, key: findings.key }) : h('p', { class: 'empty' }, 'No findings view is recorded at QA.')),
    issues(log, assembly),
  );
}
