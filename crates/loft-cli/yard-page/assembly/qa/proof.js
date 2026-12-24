// QA's proof: how many of the criteria the branch adds or changes are proven, with a bar of how far
// they are, or in words that there is none; and a fold for each Feature, those with something not
// proven first, that holds what is not proven with the reason and, folded beneath it, what is, with
// a note where a literal of its name is in none of its tests. The tests of a criterion open beneath
// its name, under the files that hold them, with the tasks that build it.

import { h } from '../../dom.js';
import { count } from '../../format.js';
import * as kept from '../../drawing/kept.js';
import { marked } from '../../drawing/icons.js';
import { stripHead } from '../../drawing/strip.js';
import { nameOf, slotted } from '../../loft/index.js';
import { blocksByKey } from '../../activity/yard-log.js';
import { segmentBar, segmentKey, tally } from '../build/bar.js';
import { opened, opener } from '../build/opening.js';

/**
 * @typedef {'proven' | 'tested' | 'none'} Standing
 * @typedef {{ key: string, node: any, proven: any[], left: any[] }} Feature its criteria each with its standing, those proven with a note first
 */

/** How far a criterion is, the furthest first: its icon, its words, and those that follow a number of them. @type {Record<Standing, [import('../../drawing/icons.js').IconName, string, string]>} */
const STANDINGS = {
  proven: ['shipped', 'Proven', 'proven'],
  tested: ['flagged', 'Has a test, not proven', 'with tests, not proven'],
  none: ['untasked', 'No test', 'with no test'],
};

/** What each rule of `loft reconcile` says of a criterion's link. @type {Record<string, string>} */
const RULES = {
  'TR-001': 'No test is linked to it.',
  'TR-002': 'Its tests have not been reviewed against it.',
  'TR-003': 'It changed after its tests were reviewed.',
  'TR-004': 'A test linked to it cannot be found.',
  'TR-005': 'Its link names a node that is not in scope.',
  'TR-006': 'A test linked to it changed after it was reviewed.',
  'TR-007': 'A test linked to it is found only as a word, so its content is not tracked.',
  'TR-008': 'Its text writes a term as code that none of its tests holds.',
  'TR-009': 'A test linked to it can no longer be located.',
  'TR-010': 'A test linked to it stands in a file that does not parse there.',
};

/** The rule that holds no criterion back: what it says is a note, and never a reason. */
const NOTED = 'TR-008';

/** Whether `criterion` is proven with a note, as one is that passes though a rule is reported of it. @param {any} criterion */
const noted = ({ passes, rules, onDemand }) => Boolean(passes && (rules?.length || onDemand));

/** What `rule` says of a criterion's link, and its name. @param {string} rule */
const told = (rule) => [RULES[rule] ?? 'loft reconcile reports a rule of its link.', ' ', h('span', { class: 'proof-rule' }, rule)];

/** @param {any} criterion @returns {Standing} */
function standingOf(criterion) {
  if (criterion.passes) return 'proven';
  return criterion.tests?.length ? 'tested' : 'none';
}

/**
 * The proof's criteria under their Features, a Feature with one not proven before the others. The
 * view recorded gives each its name as Markdown rendered, and the Feature's name.
 * @param {any} log
 * @param {any} held
 * @returns {Feature[]}
 */
function featuresOf(log, held) {
  const report = blocksByKey(log).get(held.view)?.version.body.report;
  /** @type {Map<string, any>} */
  const named = new Map((report?.features ?? []).flatMap((/** @type {any} */ feature) => [feature, ...(feature.criteria ?? [])].map((node) => [node.key, node])));
  /** @type {Map<string, { key: string, node: any, criteria: any[] }>} */
  const features = new Map();
  for (const criterion of held.criteria ?? []) {
    const key = criterion.feature ?? '';
    const feature = features.get(key) ?? { key, node: { name: 'Other criteria', ...named.get(key) }, criteria: [] };
    features.set(key, feature);
    const onDemand = (criterion.tests ?? []).filter((test) => test.onDemand).length;
    feature.criteria.push({ ...criterion, onDemand, kind: 'criterion', nameHtml: named.get(criterion.key)?.nameHtml, standing: standingOf(criterion) });
  }
  return [...features.values()]
    .map(({ criteria, ...feature }) => ({
      ...feature,
      proven: criteria.filter(({ passes }) => passes).sort((a, b) => Number(noted(b)) - Number(noted(a))),
      left: criteria.filter(({ passes }) => !passes),
    }))
    .sort((a, b) => Number(!a.left.length) - Number(!b.left.length));
}

/** How many of `criteria` are at each standing, those with none left out. @param {any[]} criteria */
const counted = (criteria) => tally(criteria, Object.entries(STANDINGS).map(([kind, [, , words]]) => [kind, words]), ({ standing }) => standing);

/** How many of `criteria` are proven with a note, after an icon, and then `words`; none where none is. @param {any[]} criteria @param {string} [words] */
function notes(criteria, words = '') {
  const amount = criteria.filter(noted).length;
  return amount ? h('span', { class: 'proof-noted' }, marked('flagged', 'Note'), `${amount}${words}`) : null;
}

/**
 * Why a criterion is not proven, and the note of one, proven or not, that `NOTED` is reported of;
 * no reason of one that waits on the checks alone, of which the proof says so once.
 * @param {any} criterion
 */
function reasons(criterion) {
  const { standing, unverified, rules = [], tests = [], onDemand } = criterion;
  const note = (words) => h('p', { class: 'proof-note' }, marked('flagged', 'Note'), h('span', {}, words));
  const allMarked = onDemand > 0 && onDemand === tests.length;
  const annotations = [
    rules.includes(NOTED) ? note(told(NOTED)) : null,
    onDemand && !allMarked ? note(`${onDemand} of ${tests.length} tests marked on demand.`) : null,
  ];
  if (standing === 'proven') return annotations;
  const reported = rules.filter((/** @type {string} */ rule) => rule !== 'TR-001' && rule !== NOTED);
  return [
    unverified ? h('p', { class: 'proof-reason' }, `Unverified: ${unverified}`) : null,
    standing === 'none' && !unverified ? h('p', { class: 'proof-reason' }, RULES['TR-001']) : null,
    reported.map((/** @type {string} */ rule) => h('p', { class: 'proof-reason' }, told(rule))),
    allMarked ? h('p', { class: 'proof-reason' }, 'All linked tests are marked on demand. QA has no individual test results.') : null,
    annotations,
  ];
}

/**
 * The tests linked to a criterion, under the files that hold them, each with the line it begins at.
 * @param {any[]} tests
 */
function testsByFile(tests) {
  /** @type {Map<string, any[]>} */
  const files = new Map();
  for (const test of tests) files.set(test.file, [...(files.get(test.file) ?? []), test]);
  return [...files].map(([file, its]) =>
    h(
      'div',
      { class: 'proof-file' },
      h('p', { class: 'proof-path' }, file),
      h('ul', { class: 'proof-tests' }, its.map(({ name, locations, onDemand }) => h('li', {}, h('code', {}, name), onDemand ? h('span', { class: 'proof-line' }, 'on demand') : null, locations?.[0]?.firstLine ? h('span', { class: 'proof-line' }, `line ${locations[0].firstLine}`) : null))),
    ),
  );
}

/**
 * QA's proof.
 * @param {any} log
 * @param {any} assembly
 * @param {import('../build/criteria.js').Links} links
 */
export function proof(log, assembly, links) {
  const held = assembly.qa?.proof;
  if (!held?.criteria?.length) return h('section', { class: 'qa-proof strip' }, stripHead('Proof', ''), h('p', { class: 'empty' }, held ? held.note ?? 'No trace view is recorded yet.' : 'QA has not begun.'), held?.view ? unchecked(assembly.qa.checks ?? []) : null);
  const root = log.yardLog?.key ? `${log.yardLog.key}/proof` : null;
  const features = featuresOf(log, held);
  const proven = features.flatMap((feature) => feature.proven);
  const all = [...proven, ...features.flatMap(({ left }) => left)];
  const counts = counted(all);
  const words = `${proven.length} of ${all.length} criteria proven`;

  /** @param {any} criterion */
  const row = (criterion) => {
    const { key, standing, tests = [] } = criterion;
    const [mark, word] = STANDINGS[/** @type {Standing} */ (standing)];
    const place = { id: `proof-${key}`, path: root && `${root}/tests/${key}` };
    return h(
      'li',
      { class: ['criterion', `is-${standing}`], dataset: { key: key ?? '' } },
      marked(mark, word, 'criterion-state'),
      h(
        'div',
        { class: 'criterion-words' },
        h('span', {}, links.criterion(criterion), tests.length ? opener(place, { title: count(tests.length, 'test'), worded: true }) : null),
        reasons(criterion),
        tests.length ? opened(place, 'proof-opened', testsByFile(tests), links.built(key)) : links.built(key),
      ),
    );
  };

  /** @param {any[]} criteria */
  const rows = (criteria) => h('ul', { class: 'criteria', parts: true }, criteria.map(row));

  /** @param {Feature} feature */
  const fold = ({ key, node, proven, left }) => {
    const amount = `${proven.length} of ${proven.length + left.length}`;
    return kept.details(
      { path: root && `${root}/${key}`, open: features.length === 1 },
      { class: 'fold criteria-group', dataset: { key }, parts: true },
      h('summary', {}, h('span', { class: 'criteria-group-name' }, node.key ? slotted({ ...node, kind: 'feature' }) : nameOf(node)), h('span', { class: 'criteria-count' }, amount), segmentBar(counted([...proven, ...left]), `${amount} criteria proven`)),
      h(
        'div',
        { class: 'criteria-group-body', parts: true },
        left.length ? rows(left) : null,
        left.length && proven.length
          ? kept.details({ path: root && `${root}/${key}/proven`, open: false }, { class: 'fold proof-proven', parts: true }, h('summary', {}, `${proven.length} proven `, notes(proven)), rows(proven))
          : null,
        left.length ? null : rows(proven),
      ),
    );
  };

  return h(
    'section',
    { class: 'qa-proof strip', parts: true },
    stripHead('Proof', words),
    h('div', { class: 'proof-whole' }, segmentBar(counts, words), h('div', { class: 'proof-key' }, segmentKey(counts), notes(proven, ' proven with a note')), unchecked(assembly.qa.checks ?? [])),
    h('div', { class: 'criteria-list', parts: true }, features.map(fold)),
  );
}

/** What the proof waits on where a check declared at QA has not passed, or none is. @param {any[]} checks */
function unchecked(checks) {
  if (checks.length && checks.every(({ passed }) => passed)) return null;
  return h('p', { class: 'proof-waits' }, checks.length ? 'No criterion is proven until every check declared at QA passes.' : 'No criterion is proven until a check is declared at QA and passes.');
}
