// What the spec diff's card tells from what `loft` recorded with the view: how far the change
// reaches and how much it adds, and the Components, decisions and tests it concerns.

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

/** What `loft` records of a change that reaches no Feature. */
const REACHES_NONE = { ...IMPACT, products: [{ ...IMPACT.products[1] }], components: [], decisions: [], tests: [] };

/** An Assembly whose spec diff has `impact`, and touches no node and `files` alone. */
function touching(impact, ...files) {
  const made = reaching(impact);
  Object.assign(made.assembly.specDiff, { files, blastRadius: { changed: [], removed: [], superseded: [], retired: [] } });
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
  assert.equal(words(panelOf(touching(REACHES_NONE))), 'ImpactIt changes nothing that is already approved.');
});

const LINT = { path: 'spec/lint.yaml', change: 'changed' };
const MONITORING = { path: 'spec/berth.yaml', change: 'removed' };

test('the impact names each file the spec diff changes or removes by its path, marked changed or removed, and leaves one it adds to the scope', () => {
  const filesOf = (panel) => [...panel.querySelectorAll('.changed-files > li')].map(words);
  for (const impact of [IMPACT, REACHES_NONE]) {
    assert.deepEqual(filesOf(panelOf(touching(impact, LINT, MONITORING))), ['changed spec/lint.yaml', 'removed spec/berth.yaml']);
    assert.deepEqual(filesOf(panelOf(touching(impact, LINT, { ...MONITORING, change: 'added' }))), ['changed spec/lint.yaml']);
  }
});

test('the impact of a spec diff that changes or removes only a file does not say that nothing approved changes, and that of one that only adds a file does', () => {
  const says = (file) => /changes nothing that is already approved/.test(panelOf(touching(REACHES_NONE, file)).textContent);
  assert.deepEqual([LINT, MONITORING, { ...MONITORING, change: 'added' }].map(says), [false, false, true]);
});
