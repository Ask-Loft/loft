// QA's proof: how many of the spec diff's criteria are proven, with a bar of how far they are; and a
// fold for each Feature, those with something not proven first, that holds what is not proven with
// the reason and, folded beneath it, what is, with a note where a literal of its name is in none of
// its tests. The tests of a criterion open beneath its name, under the files that hold them, with
// the tasks that build it.

import { h } from '../../dom.js';
import { count } from '../../format.js';
import * as kept from '../../drawing/kept.js';
import { marked } from '../../drawing/icons.js';
import { stripHead } from '../../drawing/strip.js';
import { nameOf, slotted } from '../../loft/index.js';
import { blocksByKey } from '../../activity/yard-log.js';
import { segmentBar, segmentKey } from '../build/bar.js';
import { opened, opener } from '../build/opening.js';

/**
 * @typedef {'proven' | 'tested' | 'none'} Standing
 * @typedef {{ key: string, node: any, criteria: any[] }} Feature its criteria each with its standing
 */

/** How far a criterion is, the furthest first: its icon, its words, and those that follow a number of them. @type {Record<Standing, [import('../../drawing/icons.js').IconName, string, string]>} */
const STANDINGS = {
  proven: ['shipped', 'Proven', 'proven'],
  tested: ['flagged', 'Has a test, not proven', 'tested, not proven'],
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

/** The rule that holds no criterion back, and stands as a note of one that is proven. */
const NOTED = 'TR-008';

/** Whether `criterion` is proven with a note. @param {any} criterion */
const noted = ({ passes, rules }) => Boolean(passes && rules?.includes(NOTED));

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
  /** @type {Map<string, Feature>} */
  const features = new Map();
  for (const criterion of held.criteria ?? []) {
    const key = criterion.feature ?? '';
    const feature = features.get(key) ?? { key, node: { name: 'Other criteria', ...named.get(key) }, criteria: [] };
    features.set(key, feature);
    feature.criteria.push({ ...criterion, kind: 'criterion', nameHtml: named.get(criterion.key)?.nameHtml, standing: standingOf(criterion) });
  }
  const proven = (/** @type {Feature} */ feature) => Number(feature.criteria.every(({ standing }) => standing === 'proven'));
  return [...features.values()].sort((a, b) => proven(a) - proven(b));
}

/** How many of `criteria` are at each standing, those with none left out. @param {any[]} criteria */
function counted(criteria) {
  return Object.entries(STANDINGS)
    .map(([kind, [, , words]]) => ({ kind, words, amount: criteria.filter(({ standing }) => standing === kind).length }))
    .filter(({ amount }) => amount);
}

/** How many of `criteria` are proven, in words. @param {any[]} criteria */
const provenOf = (criteria) => `${criteria.filter(({ standing }) => standing === 'proven').length} of ${criteria.length}`;

/** How many of `criteria` are proven with a note, after an icon, and then `words`; none where none is. @param {any[]} criteria @param {string} [words] */
function notes(criteria, words = '') {
  const amount = criteria.filter(noted).length;
  return amount ? h('span', { class: 'proof-noted' }, marked('flagged', 'Note'), `${amount}${words}`) : null;
}

/**
 * Why a criterion is not proven, or the note of one that is; nothing of one that waits on the
 * checks alone, of which the proof says so once.
 * @param {any} criterion
 */
function reasons(criterion) {
  const { standing, unverified, rules = [] } = criterion;
  if (noted(criterion)) return h('p', { class: 'proof-note' }, marked('flagged', 'Note'), h('span', {}, RULES[NOTED], ' ', h('span', { class: 'proof-rule' }, NOTED)));
  if (standing === 'proven') return null;
  const reported = rules.filter((/** @type {string} */ rule) => rule !== 'TR-001');
  return [
    unverified ? h('p', { class: 'proof-reason' }, `Unverified: ${unverified}`) : null,
    standing === 'none' && !unverified ? h('p', { class: 'proof-reason' }, RULES['TR-001']) : null,
    reported.map((/** @type {string} */ rule) => h('p', { class: 'proof-reason' }, RULES[rule] ?? 'loft reconcile reports a rule of its link.', ' ', h('span', { class: 'proof-rule' }, rule))),
  ];
}

/**
 * The tests linked to a criterion, under the files that hold them, each with the line it begins at.
 * @param {any[]} tests
 */
function testsByFile(tests) {
  /** @type {Map<string, any[]>} */
  const files = new Map();
  for (const test of tests) {
    const each = typeof test === 'string' ? { name: test } : test;
    files.set(each.file ?? '', [...(files.get(each.file ?? '') ?? []), each]);
  }
  return [...files].map(([file, its]) =>
    h(
      'div',
      { class: 'proof-file' },
      file ? h('p', { class: 'proof-path' }, file) : null,
      h('ul', { class: 'proof-tests' }, its.map(({ name, locations }) => h('li', {}, h('code', {}, name), locations?.[0]?.firstLine ? h('span', { class: 'proof-line' }, `line ${locations[0].firstLine}`) : null))),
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
  if (!held?.view) return h('section', { class: 'qa-proof strip' }, stripHead('Proof', ''), h('p', { class: 'empty' }, held ? held.note ?? 'No trace view is recorded yet.' : 'QA has not begun.'));
  const root = log.yardLog?.key ? `${log.yardLog.key}/proof` : null;
  const features = featuresOf(log, held);
  const all = features.flatMap(({ criteria }) => criteria);
  const counts = counted(all);
  const words = `${provenOf(all)} criteria proven`;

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
  const fold = ({ key, node, criteria }) => {
    const proven = criteria.filter(({ standing }) => standing === 'proven').sort((a, b) => Number(noted(b)) - Number(noted(a)));
    const left = criteria.filter(({ standing }) => standing !== 'proven');
    return kept.details(
      { path: root && `${root}/${key}`, open: features.length === 1 },
      { class: 'fold criteria-group', dataset: { key }, parts: true },
      h('summary', {}, h('span', { class: 'criteria-group-name' }, node.key ? slotted({ ...node, kind: 'feature' }) : nameOf(node)), h('span', { class: 'criteria-count' }, provenOf(criteria)), segmentBar(counted(criteria), `${provenOf(criteria)} criteria proven`)),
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
    h('div', { class: 'proof-whole' }, segmentBar(counts, words), h('div', { class: 'proof-key' }, segmentKey(counts.map(({ kind, words, amount }) => ({ kind, words: `${amount} ${words}` }))), notes(all, ' proven with a note')), unchecked(assembly.qa.checks ?? [])),
    h('div', { class: 'criteria-list', parts: true }, features.map(fold)),
  );
}

/** What the proof waits on where a check declared at QA has not passed, or none is. @param {any[]} checks */
function unchecked(checks) {
  if (checks.length && checks.every(({ passed }) => passed)) return null;
  return h('p', { class: 'proof-waits' }, checks.length ? 'No criterion is proven until every check declared at QA passes.' : 'No criterion is proven until a check is declared at QA and passes.');
}
