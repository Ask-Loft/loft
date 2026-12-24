// What the spec diff's card tells from what `loft` recorded with the view: how far the change
// reaches and how much it adds, and the Components, decisions and tests it concerns; and from what
// a read measures of it: the size it measures, each part's of a main Assembly, and in the card's
// header what a flagged spec diff calls for.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { NODES, delivered, view } from './delivered.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

const feature = (key, label, name, change, touched, criteria) => ({ key, label, name, change, touched, criteria: { held: 0, added: 0, changed: 0, removed: 0, ...criteria } });
const SHELF = feature(NODES.feature.key, 'F-9', 'Keep a shelf', null, true, { held: 6, added: 1, changed: 2 });
const GROWN = feature('f-grown', 'F-11', 'Lend a book', null, true, { held: 3, added: 1 });
const LEFT = feature('f-left', 'F-12', 'Find a book', null, false, { held: 2 });
const NEW = feature('f-new', null, 'Share a shelf', 'added', true, { added: 4 });
const CHANGED = { key: 'c-old', kind: 'criterion', label: 'AC-7', name: 'Books list by title.' };
const UNTESTED = { key: 'c-bare', kind: 'criterion', label: 'AC-8', name: 'Books list by author.' };
const TEST = { file: 'tests/shelf.rs', name: 'books_list_by_title' };

/** What `loft` records of the change these tests draw. */
const IMPACT = {
  base: { features: 20, requirements: 40, criteria: 200 },
  products: [
    { key: 'p', label: 'P-1', name: 'Reading List', held: 3, criteria: 11, features: [SHELF, GROWN, LEFT, NEW] },
    { key: 'p2', label: 'P-2', name: 'Book store', held: 17, criteria: 189 },
  ],
  components: [
    { key: 'cmp', label: 'CMP-1', name: 'Shelf store', change: null, touched: [SHELF], others: [LEFT] },
    { key: 'cmp2', label: 'CMP-2', name: 'Link service', change: null, touched: [SHELF], others: [] },
  ],
  decisions: [{ key: 'd1', label: 'ADR-1', name: 'Keep it in one file', on: [{ ...NODES.requirement, change: null }] }],
  tests: [{ ...CHANGED, tests: [TEST, { ...TEST, name: 'titles_sort' }] }],
};

/** An Assembly whose spec diff has `impact`, and touches two criteria. */
function reaching(impact = IMPACT) {
  const made = delivered();
  made.assembly.specDiff.blastRadius = { changed: [CHANGED, UNTESTED], removed: [], superseded: [], retired: [] };
  for (const version of made.blocks.view.versions) version.body.report.impact = impact;
  return made;
}

const cardOf = (made) => view(made, 'specify', 'c2').shown.querySelector('.document.spec-diff');
const panelOf = (made) => cardOf(made).querySelector('.card-panel.touched');
const sectionOf = (panel, title) => [...panel.querySelectorAll('.touched-group')].find((each) => each.querySelector('h4').textContent.startsWith(title));
const words = (element) => element.textContent.replace(/\s+/g, ' ').trim();

test('the impact gives how many approved Features the change touches, how many approved criteria it alters and how many it adds, each beside what it is of', () => {
  const figures = [...panelOf(reaching()).querySelectorAll('.impact-figures > li')].map(words);
  assert.deepEqual(figures, ['2 of 20 approved Features touched2 of 3 in Reading List', '2 of 200 approved criteria changed or removed1%', '6 new criteria3% more']);
});

test('each Product touched is a strip of its Features, as wide as their criteria and told apart by what the change does to them, and the others are named', () => {
  const panel = panelOf(reaching());
  const strips = [...panel.querySelectorAll('.impact-strip')];
  assert.equal(strips.length, 1);
  const parts = [...strips[0].querySelectorAll('.segments > .segment')];
  assert.deepEqual(parts.map((part) => [part.className.split('--')[1], part.getAttribute('style'), part.title]), [
    ['changed', 'flex-grow:7', 'F-9 Keep a shelf. 6 criteria: 2 changed, 1 new'],
    ['grown', 'flex-grow:4', 'F-11 Lend a book. 3 criteria: 1 new'],
    ['left', 'flex-grow:2', 'F-12 Find a book. 2 criteria'],
    ['added', 'flex-grow:4', 'Share a shelf. 0 criteria: 4 new'],
  ]);
  assert.deepEqual([...strips[0].querySelectorAll('.segment-key > li')].map(words), ['1 with changes', '1 with new criteria only', '1 new', '1 not touched']);
  assert.match(panel.textContent, /Not touched: Book store\./);
});

test('each approved Feature touched gives the numbers of its criteria and a bar of them, one that only gains criteria included and a new one left to the scope', () => {
  const panel = panelOf(reaching());
  const heads = [...panel.querySelectorAll('.touched-group > h4')].filter((head) => head.querySelector('.impact-bar'));
  assert.deepEqual(heads.map((head) => [words(head.querySelector('.criteria-count')), head.querySelector('.segments').style.width]), [['6 criteria: 2 changed, 1 new', '100%'], ['3 criteria: 1 new', `${(100 * 4) / 7}%`]]);
  assert.ok(!panel.querySelector('[data-key="f-new"]'));
});

test('a Component of a touched Feature is given where other Features share it, with them behind a control that the page keeps open', () => {
  const made = reaching();
  const shared = () => sectionOf(panelOf(made), 'Components shared with other Features');
  const section = shared();
  assert.deepEqual([...section.querySelectorAll(':scope > .node-list > li')].map((row) => row.dataset.key), ['cmp']);
  const control = section.querySelector('.opener');
  const opens = (within) => within.querySelector(`[id="${control.getAttribute('aria-controls')}"]`);
  assert.deepEqual([words(control), opens(section).hasAttribute('hidden'), words(opens(section))], ['1 other Feature', true, 'F-12 Find a book']);
  control.click();
  assert.ok(!opens(section).hasAttribute('hidden'));
  assert.ok(!opens(shared()).hasAttribute('hidden'), 'as the page draws again');
});

test('each accepted decision on what the change touches is given with what it decided on', () => {
  const [row] = sectionOf(panelOf(reaching()), 'Decisions to keep to').querySelectorAll(':scope > .node-list > li');
  assert.match(words(row), /^ADR-1 Keep it in one file ?on RQ-30 ?RQ-30 The shelf keeps what is imported\.$/);
});

test('the tests linked to each criterion the change alters are given with their files, and a criterion with none says so', () => {
  const tests = sectionOf(panelOf(reaching()), 'Tests to check');
  assert.equal(words(tests.querySelector('h4')), 'Tests to check2 tests in 1 file');
  const [tested, bare] = tests.querySelectorAll(':scope > .node-list > li');
  assert.deepEqual([...tested.querySelectorAll('.impact-tests > li')].map(words), ['books_list_by_title tests/shelf.rs', 'titles_sort tests/shelf.rs']);
  assert.match(words(bare), /AC-8 Books list by author\. ?No test is linked to it\.$/);
});

test('a spec diff recorded before its impact was shows what it touches and no figures, and one that reaches nothing says so alone', () => {
  const older = panelOf(reaching(undefined));
  const without = reaching();
  for (const version of without.blocks.view.versions) delete version.body.report.impact;
  assert.ok(older.querySelector('.impact-figures'));
  assert.ok(!panelOf(without).querySelector('.impact-figures, .impact-strip'));
  assert.ok(panelOf(without).querySelector('[data-key="c-old"]'));
  const none = reaching({ ...IMPACT, products: [{ ...IMPACT.products[1] }], components: [], decisions: [], tests: [] });
  none.assembly.specDiff.blastRadius = { changed: [], removed: [], superseded: [], retired: [] };
  assert.equal(words(panelOf(none)), 'ImpactIt changes nothing that is already approved.');
});

/** The size a read measures of the spec diff, beside the size the intent holds. */
const MEASURE = { size: 'M', features: 1, requirements: 10, criteria: 46, intentSize: 'XL' };

/** Each part of a main Assembly's spec diff with its measure: three sub-assemblies, one dropped and one the split names not, then the main's own. */
const PARTS = [
  { subAssembly: 1, name: 'Import shelves', size: 'S', features: 1, requirements: 3, criteria: 12, splitSize: 'M' },
  { subAssembly: 2, name: 'Share shelves', dropped: true },
  { subAssembly: 3, size: 'XL', features: 7, requirements: 31, criteria: 140 },
  { main: true, size: 'L', features: 4, requirements: 20, criteria: 60 },
];

/** An Assembly whose spec diff a read gives `measure` and, where given, `flag`. */
function measured(measure = MEASURE, flag = undefined) {
  const made = reaching();
  made.assembly.specDiff.measure = measure;
  if (flag) made.assembly.specDiff.flag = flag;
  return made;
}

/** The words of each part of `element`, apart. */
const partsOf = (element) => [...element.children].map(words);

test('the Impact first gives the size the spec diff measures, from its numbers of Features, Requirements and criteria, beside the size the intent holds', () => {
  const panel = panelOf(measured());
  const measure = panel.querySelector(':scope > header + .impact-measure');
  assert.deepEqual(partsOf(measure.querySelector('.measure-whole')), ['Measures M', 'from 1 Feature, 10 Requirements and 46 criteria', 'The intent holds XL']);
  assert.ok(!measure.querySelector('.measure-parts'), 'an Assembly with no split gives no parts');
  assert.ok(panel.querySelector('.impact-figures'), 'the figures follow');
  assert.ok(!panelOf(reaching()).querySelector('.impact-measure'), "a spec diff that a read gives no measure, as a sub-assembly's, shows none");
});

test('where the intent holds no size, the measure stands alone', () => {
  const alone = { ...MEASURE };
  delete alone.intentSize;
  const whole = panelOf(measured(alone)).querySelector('.impact-measure .measure-whole');
  assert.deepEqual(partsOf(whole), ['Measures M', 'from 1 Feature, 10 Requirements and 46 criteria']);
});

test('the Impact of a view recorded without what the change reaches gives the measure too', () => {
  const made = measured();
  for (const version of made.blocks.view.versions) delete version.body.report.impact;
  const panel = panelOf(made);
  assert.ok(!panel.querySelector('.impact-figures, .impact-strip'));
  assert.deepEqual(partsOf(panel.querySelector('.impact-measure .measure-whole')), ['Measures M', 'from 1 Feature, 10 Requirements and 46 criteria', 'The intent holds XL']);
  assert.ok(panel.querySelector('[data-key="c-old"]'), 'beside what it touches');
});

test("a main Assembly's Impact gives each sub-assembly by its number and name with its part's measure beside the size the split gives it, then the main's own part with its measure", () => {
  const measure = panelOf(measured({ ...MEASURE, size: 'XL', parts: PARTS })).querySelector('.impact-measure');
  assert.deepEqual(partsOf(measure.querySelector('.measure-whole')), ['Measures XL', 'from 1 Feature, 10 Requirements and 46 criteria', 'The intent holds XL']);
  const rows = [...measure.querySelectorAll('.measure-parts > li')];
  assert.deepEqual(rows.map(partsOf), [
    ['1.', 'Import shelves', 'Measures S', 'from 1 Feature, 3 Requirements and 12 criteria', 'The split gives M'],
    ['2.', 'Share shelves', 'Dropped, so not measured'],
    ['3.', 'Measures XL', 'from 7 Features, 31 Requirements and 140 criteria'],
    ["The main's own part", 'Measures L', 'from 4 Features, 20 Requirements and 60 criteria'],
  ]);
  assert.deepEqual(
    rows.map((row) => row.className),
    ['measure-part', 'measure-part is-dropped', 'measure-part', 'measure-part is-main'],
  );
});

test("the header of a flagged spec diff with no split says that its measure calls for a split, with the size it measures, beside the card's state", () => {
  const head = cardOf(measured({ ...MEASURE, size: 'L' }, { calls: 'split', size: 'L' })).querySelector('.document-head');
  assert.deepEqual([...head.children].map((part) => part.className), ['document-title', 'document-state', 'actor actor--person', 'document-flag', 'document-toggle']);
  assert.equal(words(head.querySelector('.document-flag')), 'Measures L, which calls for a split');
  assert.ok(head.querySelector('.document-flag .icon--size'));
});

test("the header of a flagged main Assembly's spec diff says that its split calls for a change, naming each part that measures L or XL with the size it measures", () => {
  const flag = { calls: 'change of split', parts: [{ subAssembly: 1, name: 'Import shelves', size: 'L' }, { subAssembly: 3, size: 'XL' }, { main: true, size: 'L' }] };
  const head = cardOf(measured({ ...MEASURE, parts: PARTS }, flag)).querySelector('.document-head');
  assert.equal(words(head.querySelector('.document-flag')), "Its split calls for a change: 1. Import shelves measures L, sub-assembly 3 measures XL, the main's own part measures L");
});

test('the header of a spec diff that is not flagged says nothing of its size', () => {
  for (const made of [measured(), measured({ ...MEASURE, parts: PARTS }), reaching()]) {
    const head = cardOf(made).querySelector('.document-head');
    assert.deepEqual([...head.children].map((part) => part.className), ['document-title', 'document-state', 'actor actor--person', 'document-toggle']);
    assert.doesNotMatch(words(head), /Measures|split|\b(S|M|L|XL)\b/);
  }
});
