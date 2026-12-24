// QA's record: each check declared at QA by its last run in QA's last cycle; its proof; its last
// `findings` view; and its issues, how many are closed, each with what it stands on, the station the
// person sent it to and what closed it.

import { h } from '../../dom.js';
import { issuesOf, checksAtQa, lastFindings, runsByKey } from '../records.js';
import { stripHead } from '../../drawing/strip.js';
import { loftView } from '../../loft/index.js';
import { checksPart } from '../checks.js';
import { proof } from './proof.js';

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
 * @param {import('../build/criteria.js').Links} links
 */
export function qaRecord(log, assembly, links) {
  const findings = lastFindings(log);
  const checks = checksPart(log, 'qa', checksAtQa(log, assembly));
  return h(
    'section',
    { class: 'station-part qa-record', parts: true },
    checks ?? h('section', { class: 'qa-checks strip' }, stripHead('Checks', ''), h('p', { class: 'empty' }, 'No check is declared at QA.')),
    proof(log, assembly, links),
    h('section', { class: 'qa-findings', parts: true }, h('h3', {}, 'Findings'), findings ? loftView(findings.version.body, { branch: log.yardLog?.branch, key: findings.key }) : h('p', { class: 'empty' }, 'No findings view is recorded at QA.')),
    issues(log, assembly),
  );
}
