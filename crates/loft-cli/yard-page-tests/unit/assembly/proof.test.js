// QA's proof: its head and bar, a fold for each Feature or Interface with what is not proven first, and each
// criterion with the reason it is not proven and its tests.

import { forget } from '../dom.js';
import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import * as kept from '../../../yard-page/drawing/kept.js';
import { NODES, delivered, heard, view } from './delivered.js';
import { declared } from '../stylesheet.js';

beforeEach(() => {
  forget();
  kept.reset();
});

const TESTS = [
  { file: 'crates/shelf/tests/import.rs', name: 'an_import_keeps_empty_shelves', locations: [{ firstLine: 12, lastLine: 20 }] },
  { file: 'crates/shelf/tests/order.rs', name: 'an_import_keeps_the_order' },
  { file: 'crates/shelf/tests/import.rs', name: 'an_import_twice_changes_nothing', locations: [{ firstLine: 31, lastLine: 40 }] },
];

/** A criterion of the proof as the read gives it, with a Feature key or an Interface key. */
const criterion = (key, feature, fields = {}) => ({ key, label: null, name: `Criterion ${key} of \`shelf\`.`, ...(feature ? { feature } : {}), tests: [TESTS[0]], rules: [], passes: true, ...fields });

/** An Assembly whose proof holds `criteria`, its `trace` view giving the names of `features` rendered. */
function proving(criteria, features = { done: 'Sort the shelf', left: 'Import a shelf' }) {
  const made = delivered();
  const block = made.stages.check.blocks.find(({ key }) => key === made.assembly.qa.proof.view);
  block.version.body = {
    ...block.version.body,
    view: 'trace',
    report: {
      features: Object.entries(features).map(([key, name]) => ({
        key,
        label: key === 'left' ? 'F-12' : null,
        name: `${name} \`v2\``,
        nameHtml: `${name} <code>v2</code>`,
        criteria: criteria.filter(({ feature }) => feature === key).map(({ key }) => ({ key, nameHtml: `Criterion ${key} of <code>shelf</code>.` })),
      })),
    },
  };
  made.assembly.qa.proof.criteria = criteria;
  return made;
}

const proofOf = (made) => view(made, 'qa', 'c8').shown.querySelector('.qa-proof');
const keysOf = (list) => [...list.querySelectorAll(':scope > li')].map((row) => row.dataset.key);

const MIXED = [
  criterion('a', 'done'),
  criterion('b', 'left'),
  criterion('c', 'left', { passes: false, rules: ['TR-008'] }),
  criterion('d', 'left', { passes: false, tests: [], rules: ['TR-001'] }),
];

test("QA's proof counts the criteria proven of those the spec diff adds and changes, and shows them as a bar with its numbers in words", () => {
  const proof = proofOf(proving(MIXED));
  assert.deepEqual([...proof.querySelector('.strip-head').children].map((part) => part.textContent), ['Proof', '2 of 4 criteria proven']);
  const whole = proof.querySelector('.proof-whole');
  assert.deepEqual([...whole.querySelectorAll('.segment')].map((part) => [part.className, part.style.flexGrow]), [['segment segment--proven', '2'], ['segment segment--tested', '1'], ['segment segment--none', '1']]);
  assert.deepEqual([...whole.querySelectorAll('.segment-key li')].map((part) => part.textContent), ['2 proven', '1 with tests, not proven', '1 with no test']);
});

test('each Feature of the proof is a closed fold headed by its label, its name, its count and a bar, those with something not proven first', () => {
  const folds = [...proofOf(proving(MIXED)).querySelectorAll('.criteria-group')];
  assert.deepEqual(folds.map((fold) => [fold.dataset.key, fold.open]), [['left', false], ['done', false]]);
  const [head] = folds.map((fold) => fold.querySelector('summary'));
  assert.equal(head.querySelector('.criteria-group-name').textContent.trim(), 'F-12 Import a shelf v2');
  assert.equal(head.querySelector('.criteria-count').textContent, '1 of 3');
  assert.equal(head.querySelectorAll('.segment').length, 3);
});

test('the proof of one Feature alone is drawn open', () => {
  assert.equal(proofOf(proving(MIXED.slice(1))).querySelector('.criteria-group').open, true);
});

test('what is not proven stands first in its Feature, and what is folded beneath it, or as it is where nothing else is', () => {
  const [left, done] = proofOf(proving(MIXED)).querySelectorAll('.criteria-group-body');
  assert.deepEqual(keysOf(left.querySelector(':scope > .criteria')), ['c', 'd']);
  const proven = left.querySelector(':scope > details.proof-proven');
  assert.deepEqual([proven.open, proven.querySelector('summary').textContent.trim(), keysOf(proven.querySelector('.criteria'))], [false, '1 proven', ['b']]);
  assert.deepEqual(keysOf(done.querySelector(':scope > .criteria')), ['a']);
  assert.ok(!done.querySelector('.proof-proven'));
});

test('an icon of its own gives whether a criterion is proven, tested or without a test', () => {
  const proof = proofOf(proving(MIXED));
  const marks = ['b', 'c', 'd'].map((key) => {
    const mark = proof.querySelector(`li[data-key="${key}"] > .criterion-state`);
    assert.equal(mark.querySelector('.sr-only').textContent.trim(), mark.title);
    return [mark.title, mark.querySelector('.icon').getAttribute('class').split('--')[1]];
  });
  assert.deepEqual(marks, [['Proven', 'shipped'], ['Has a test, not proven', 'flagged'], ['No test', 'untasked']]);
});

test('a criterion not proven gives its reason: no test, the reason it is unverified, or each rule reported of its link', () => {
  const reasons = (fields) => [...proofOf(proving([criterion('c', 'left', { passes: false, ...fields })])).querySelectorAll('.proof-reason')].map((each) => each.textContent);
  assert.deepEqual(reasons({ tests: [], rules: ['TR-001'] }), ['No test is linked to it.']);
  assert.deepEqual(reasons({ tests: [], unverified: 'Checked by hand.' }), ['Unverified: Checked by hand.']);
  assert.deepEqual(reasons({ rules: ['TR-003', 'TR-008'] }), ['It changed after its tests were reviewed. TR-003'], 'the rule that holds nothing back is no reason');
  assert.deepEqual(reasons({ rules: ['TR-008'] }), []);
  assert.deepEqual(reasons({ rules: ['TR-099'] }), ['loft reconcile reports a rule of its link. TR-099']);
  assert.deepEqual(reasons({ passes: true }), []);
});

const NOTED = [
  criterion('a', 'left'),
  criterion('b', 'left', { rules: ['TR-008'] }),
  criterion('c', 'left', { passes: false, rules: ['TR-003'] }),
  criterion('d', 'left', { passes: false, rules: ['TR-003', 'TR-008'] }),
];

test('a criterion with a literal of its name in none of its tests, proven or not, gives that as a note, after an icon', () => {
  const proof = proofOf(proving(NOTED));
  const row = proof.querySelector('li[data-key="b"]');
  assert.equal(row.querySelector('.criterion-state').title, 'Proven');
  const note = row.querySelector('.proof-note');
  assert.equal(note.querySelector('.told-icon').title, 'Note');
  assert.equal(heard(note), 'Note Its text writes a term as code that none of its tests holds. TR-008');
  assert.ok(!row.querySelector('.proof-reason'));
  assert.deepEqual([...proof.querySelectorAll('.proof-note')].map((each) => each.closest('li').dataset.key), ['d', 'b']);
});

test('the proof counts the criteria proven with a note, beneath its bar and where a Feature folds what is proven', () => {
  const proof = proofOf(proving(NOTED));
  assert.equal(proof.querySelector('.proof-whole .proof-noted').textContent, 'Note 1 proven with a note');
  assert.equal(proof.querySelector('.proof-proven > summary').textContent, '2 proven Note 1');
  assert.ok(!proofOf(proving(MIXED)).querySelector('.proof-noted'), 'nothing where none has one');
});

test('the criteria proven with a note stand before the others a Feature proves', () => {
  assert.deepEqual(keysOf(proofOf(proving(NOTED)).querySelector('.proof-proven .criteria')), ['b', 'a']);
  assert.deepEqual(keysOf(proofOf(proving(NOTED.slice(0, 2))).querySelector('.criteria-group-body > .criteria')), ['b', 'a']);
});

test('a proof whose checks have not passed says so once, and not at each criterion', () => {
  const made = proving([criterion('a', 'left', { passes: false }), criterion('b', 'left', { passes: false })]);
  assert.ok(!proofOf(made).querySelector('.proof-waits'), 'nothing where every check passed');
  made.assembly.qa.checks = [{ check: 'cargo nextest run', passed: false }];
  const proof = proofOf(made);
  assert.deepEqual([...proof.querySelectorAll('.proof-waits')].map((each) => each.textContent), ['No criterion is proven until every check declared at QA passes.']);
  assert.ok(!proof.querySelector('.proof-reason'));
  made.assembly.qa.checks = [];
  assert.equal(proofOf(made).querySelector('.proof-waits').textContent, 'No criterion is proven until a check is declared at QA and passes.');
});

test("a criterion's tests open beneath its name, under the files that hold them", () => {
  const row = proofOf(proving([criterion('a', 'left', { tests: TESTS })])).querySelector('li[data-key="a"]');
  const [control, tests] = [row.querySelector('.opener'), row.querySelector('.proof-opened')];
  assert.deepEqual([control.textContent, tests.hidden], ['3 tests', true]);
  assert.equal(declared('.proof-opened:not([hidden])', 'display'), 'grid', 'the style leaves what is closed hidden');
  document.body.replaceChildren(row);
  control.click();
  assert.equal(tests.hidden, false);
  const files = [...tests.querySelectorAll('.proof-file')].map((file) => [file.querySelector('.proof-path').textContent, [...file.querySelectorAll('li')].map((test) => [...test.children].map((part) => part.textContent))]);
  assert.deepEqual(files, [
    ['crates/shelf/tests/import.rs', [['an_import_keeps_empty_shelves', 'line 12'], ['an_import_twice_changes_nothing', 'line 31']]],
    ['crates/shelf/tests/order.rs', [['an_import_keeps_the_order']]],
  ]);
});

test("the names of the proof's Features and criteria are drawn from the HTML loft gives of their Markdown", () => {
  const proof = proofOf(proving(MIXED));
  assert.equal(proof.querySelector('.criteria-group-name code').textContent, 'v2');
  assert.equal(proof.querySelector('li[data-key="c"] .criterion-words code').textContent, 'shelf');
  assert.doesNotMatch(proof.textContent, /`/);
});

test('a proof whose view is no longer held still lists its criteria by their names', () => {
  const made = delivered();
  made.assembly.qa.proof.view = 'gone';
  const proof = proofOf(made);
  assert.equal(proof.querySelectorAll('li.criterion').length, made.assembly.qa.proof.criteria.length);
  assert.ok(proof.textContent.includes(NODES.criterion.name));
});

test('a proof of a branch that adds and changes no criterion gives the words of the read in place of a bar', () => {
  const made = proving([]);
  made.assembly.qa.proof.note = 'The branch adds and changes no criterion.';
  const proof = proofOf(made);
  assert.equal(proof.querySelector('.empty').textContent, 'The branch adds and changes no criterion.');
  assert.ok(!proof.querySelector('.proof-whole'));
  assert.ok(!proof.querySelector('.proof-waits'));
  made.assembly.qa.checks = [{ check: 'cargo nextest run', passed: false }];
  assert.match(proofOf(made).querySelector('.proof-waits').textContent, /until every check declared at QA passes/);
});

test('on-demand tests explain an unproven criterion and count once beside a proven one', () => {
  const live = { ...TESTS[0], onDemand: true };
  const proof = proofOf(proving([
    criterion('only', 'left', { passes: false, tests: [live] }),
    criterion('plain', 'left'),
    criterion('mixed', 'left', { tests: [live, TESTS[1]] }),
    criterion('both', 'left', { tests: [live, TESTS[1]], rules: ['TR-008'] }),
  ]));
  assert.match(proof.querySelector('.strip-head').textContent, /3 of 4 criteria proven/);
  const only = proof.querySelector('[data-key="only"]');
  assert.equal(only.querySelector('.criterion-state').title, 'Has a test, not proven');
  assert.match(only.querySelector('.proof-reason').textContent, /Feature criterion.*on demand.*no individual test results/);
  assert.match(only.querySelector('.proof-tests').textContent, /on demand/);
  assert.equal(proof.querySelector('.proof-whole .proof-noted').textContent, 'Note 2 proven with a note');
  assert.deepEqual(keysOf(proof.querySelector('.proof-proven .criteria')), ['mixed', 'both', 'plain']);
  assert.match(proof.querySelector('[data-key="mixed"] .proof-note').textContent, /1 of 2 tests marked on demand/);
  assert.equal(proof.querySelectorAll('[data-key="both"] .proof-note').length, 2);
});

test('the proof explains an Interface criterion with only on-demand tests beside a proven Feature', () => {
  const answer = criterion('answer', undefined, { interface: 'lookup', passes: false, tests: [{ ...TESTS[0], onDemand: true }] });
  const made = proving([criterion('a', 'done'), answer]);
  const trace = made.stages.check.blocks.find(({ key }) => key === made.assembly.qa.proof.view);
  trace.version.body.report.interfaces = [{ key: 'lookup', name: 'Shelf lookup', criteria: [answer] }];
  const proof = proofOf(made);
  assert.match(proof.querySelector('.strip-head').textContent, /1 of 2 criteria proven/);
  const lookup = proof.querySelector('.criteria-group');
  assert.equal(lookup.dataset.key, 'lookup');
  assert.equal(lookup.querySelector('.criteria-count').textContent, '0 of 1');
  assert.match(lookup.querySelector('.proof-reason').textContent, /Interface criterion.*on demand.*no individual test results/);
  assert.match(lookup.querySelector('.proof-tests').textContent, /on demand/);
});

test('the proof groups an untested criterion under its Interface before a proven Feature', () => {
  const missing = criterion('answer', undefined, { interface: 'lookup', tests: [], passes: false, rules: ['TR-001'] });
  const made = proving([criterion('a', 'done'), missing]);
  const trace = made.stages.check.blocks.find(({ key }) => key === made.assembly.qa.proof.view);
  trace.version.body.report.interfaces = [{
    key: 'lookup', nameHtml: 'Shelf <code>lookup</code>',
    criteria: [{ key: 'answer', nameHtml: 'The <code>title</code> matches.' }],
  }];
  const [lookup, done] = proofOf(made).querySelectorAll('.criteria-group');
  assert.deepEqual([lookup.dataset.key, done.dataset.key], ['lookup', 'done']);
  assert.equal(lookup.open, false);
  assert.equal(lookup.querySelector('.label-slot').textContent, 'IF');
  assert.equal(lookup.querySelector('summary code').textContent, 'lookup');
  assert.equal(lookup.querySelector('.criterion-words code').textContent, 'title');
  assert.match(lookup.querySelector('.proof-reason').textContent, /No test/);
  made.assembly.qa.proof.criteria = [missing];
  assert.equal(proofOf(made).querySelector('.criteria-group').open, true);
});

test('a proof recorded before Interface coverage shows its note alongside the recorded results', () => {
  const made = proving([criterion('a', 'done')]);
  const note = 'Record a new trace view to cover Interfaces.';
  made.assembly.qa.proof.note = note;
  const proof = proofOf(made);
  assert.ok(proof.textContent.includes(note));
  assert.equal(proof.querySelectorAll('li.criterion').length, 1);
});
