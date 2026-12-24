// The list of a `trace` view: each Feature folded to its count and a bar, its Requirements by
// their statements, and its criteria as a table; and the labels of every `loft` view.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { beforeEach, test } from 'node:test';

import { add, h } from '../../../yard-page/dom.js';
import { named } from '../../../yard-page/loft/index.js';
import { linkState, traceView } from '../../../yard-page/loft/trace.js';

beforeEach(forget);

/** Draws `children` into one element. */
function drawn(children) {
  const at = h('div');
  add(at, children);
  return at;
}

/**
 * A trace report of one Feature with two Requirements, as `loft` records it and the page server
 * renders its Markdown: one Requirement in an EARS form, one in plain text.
 */
function report() {
  return {
    base: 'develop',
    features: [
      {
        key: 'f',
        label: 'F-3',
        name: 'Share a list',
        requirements: [
          {
            key: 'r1',
            label: 'RQ-6',
            name: 'While a list is shared, the shelf shall refuse edits made through the link.',
            statement: {
              form: 'state_driven',
              condition: 'a list is shared',
              system: 'the shelf',
              shall: 'refuse edits made through the `link`.',
              shallHtml: 'refuse edits made through the <code>link</code>.',
            },
          },
          { key: 'r2', label: null, name: 'Lists stay private unless shared.' },
        ],
        criteria: [
          { key: 'a', label: 'AC-7', name: 'An edit made through the link is refused.', requirement: 'r1' },
          { key: 'b', label: 'AC-8', name: 'The link says so.', requirement: 'r1' },
          { key: 'c', label: null, name: 'A list starts private.', requirement: 'r2', unverified: 'Read by hand' },
          { key: 'd', label: 'AC-9', name: 'Nobody else sees it.', requirement: 'r2' },
          { key: 'e', label: 'AC-10', name: 'A shared list can be private again.', requirement: 'r2' },
        ],
      },
    ],
    reconcile: {
      tests: [
        { key: 'a', file: 'tests/share.rs', name: 'an_edit_is_refused', locations: [{ firstLine: 12 }] },
        { key: 'b', file: 'tests/share.rs', name: 'the_link_says_so', locations: [{ firstLine: 30 }] },
        { key: 'd', file: 'tests/private.rs', name: 'nobody_else_sees_it' },
      ],
      findings: [
        { key: 'b', rule: 'TR-002', message: 'not yet reviewed' },
        { key: 'e', rule: 'TR-001', message: 'no link' },
      ],
    },
  };
}

/** The view's Feature folds. */
const features = (view) => [...view.querySelectorAll('details.trace-feature')];

test('each Feature of a trace view starts folded to its label, its name, the number of its criteria linked and a bar', () => {
  const [feature] = features(drawn(traceView(report(), {}, {})));
  assert.equal(feature.open, false);
  const summary = feature.querySelector('summary');
  assert.equal(summary.querySelector('.label').textContent, 'F-3');
  assert.match(summary.textContent, /Share a list/);
  assert.equal(summary.querySelector('.feature-count').textContent, '4 of 5 linked');
  assert.equal(parseFloat(summary.querySelector('.coverage-linked').style.width), 80);
  assert.ok(summary.querySelector('.coverage').getAttribute('aria-label'));
});

test('a Feature the person opened stays open when the page draws it again', () => {
  const [first] = features(drawn(traceView(report(), {}, { key: 'trace-9' })));
  first.open = true;
  first.dispatchEvent(new Event('toggle'));
  assert.equal(features(drawn(traceView(report(), {}, { key: 'trace-9' })))[0].open, true);
  assert.equal(features(drawn(traceView(report(), {}, { key: 'trace-10' })))[0].open, false);
});

test('each Requirement shows its label and its statement with its EARS keywords set apart, above its criteria', () => {
  const groups = [...drawn(traceView(report(), {}, {})).querySelectorAll('tbody.requirement')];
  const head = groups[0].querySelector('.requirement-row');
  assert.equal(head.querySelector('.label').textContent, 'RQ-6');
  assert.equal(head.querySelector('.statement').textContent, 'While a list is shared, the shelf shall refuse edits made through the link.');
  assert.deepEqual([...head.querySelectorAll('.ears-word')].map((word) => word.textContent), ['While', 'shall']);
  assert.equal(head.querySelector('.statement code').textContent, 'link');
  assert.equal(groups[0].querySelector('tr'), head);
  assert.equal(groups[1].querySelector('.statement').textContent, 'Lists stay private unless shared.');
  assert.ok(!groups[1].querySelector('.ears-word'));
});

test('the criteria table gives each criterion’s label, name, state and tests, those that need a look first and the accepted behind one line', () => {
  const table = drawn(traceView(report(), {}, {})).querySelector('table.criteria-table');
  assert.deepEqual([...table.querySelectorAll('thead th')].map((cell) => cell.textContent), ['Label', 'Criterion', 'State', 'Tests']);
  const [first] = [...table.querySelectorAll('tbody.requirement')];
  const rows = [...first.querySelectorAll('tr.criterion')];
  assert.deepEqual(rows.map((row) => [...row.cells].map((cell) => cell.textContent)), [['AC-8', 'The link says so.', 'not yet reviewed', 'tests/share.rs:30the_link_says_so']]);
  const toggle = first.querySelector('button.accepted-toggle');
  assert.equal(toggle.textContent, '1 accepted');
  const accepted = toggle.closest('table').querySelectorAll('tbody.accepted')[0];
  assert.equal(accepted.hidden, true);
  assert.match(accepted.textContent, /AC-7.*An edit made through the link is refused\..*accepted.*tests\/share\.rs:12/);
  toggle.click();
  assert.equal(accepted.hidden, false);
  assert.equal(toggle.getAttribute('aria-expanded'), 'true');
});

test('a criterion with no label yet reads new where its label would be', () => {
  const row = [...drawn(traceView(report(), {}, {})).querySelectorAll('tr.criterion')].find((each) => /starts private/.test(each.textContent));
  const label = row.cells[0].querySelector('.label');
  assert.equal(label.textContent, 'new');
  assert.ok(label.classList.contains('label--new'));
  assert.equal(row.querySelector('.reason').textContent, 'Read by hand');
});

test('a trace view whose report gives no Requirement lists each Feature’s criteria in one table', () => {
  const flat = report();
  delete flat.features[0].requirements;
  for (const criterion of flat.features[0].criteria) delete criterion.requirement;
  const view = drawn(traceView(flat, {}, {}));
  assert.equal(view.querySelectorAll('table.criteria-table').length, 1);
  assert.ok(!view.querySelector('.requirement-row'));
  assert.equal(view.querySelectorAll('tr.criterion').length, 5);
});

test('a label is drawn in monospace and muted, apart from the name beside it, which keeps the page’s ink', () => {
  const tag = drawn(named({ label: 'F-3', name: 'A node' })).querySelector('.label');
  assert.equal(tag.textContent, 'F-3');
  assert.equal(tag.nextSibling.textContent, ' ');
  const css = readFileSync(new URL('../../../yard-page/yard.css', import.meta.url), 'utf8');
  const rule = css.match(/\n\.label \{([^}]*)\}/)?.[1] ?? '';
  assert.match(rule, /color: var\(--muted\)/);
  assert.match(css, /code, \.label \{ font-family: var\(--mono\)/);
});

test('each kind of node has a square of its own color before its label', () => {
  const css = readFileSync(new URL('../../../yard-page/yard.css', import.meta.url), 'utf8');
  assert.match(css, /\.label::before \{[^}]*width: 6px; height: 6px; background: var\(--kind, /);
  const kinds = { P: 'product', FG: 'group', F: 'feature', RQ: 'requirement', AC: 'criterion', CON: 'constraint', QA: 'quality', CMP: 'component' };
  const colors = new Set();
  for (const [prefix, kind] of Object.entries(kinds)) {
    const tag = drawn(named({ label: `${prefix}-1`, name: 'A node' })).querySelector('.label');
    assert.deepEqual([...tag.classList], ['label', `label--${prefix.toLowerCase()}`]);
    assert.match(css, new RegExp(`\\.label--${prefix.toLowerCase()} \\{ --kind: var\\(--kind-${kind}\\); \\}`));
    colors.add(css.match(new RegExp(`--kind-${kind}: (#[0-9a-f]{6});`))?.[1]);
  }
  assert.equal(colors.size, Object.keys(kinds).length, 'each kind has a color of its own');
});

test('a label of another document’s node takes the color of its kind, after the handle of its copy', () => {
  for (const [label, prefix] of [['shelves:IF-1', 'if'], ['shelf-store:AC-2', 'ac']]) {
    const tag = drawn(named({ label, name: 'A node' })).querySelector('.label');
    assert.deepEqual([...tag.classList], ['label', `label--${prefix}`]);
  }
});

test('a criterion’s state comes from its own tests and rules, though the report’s lists left them out', () => {
  const none = new Map();
  const test = { file: 'tests/share.rs', name: 'an_edit_is_refused', locations: [{ firstLine: 12 }] };
  assert.equal(linkState({ key: 'a', tests: [test], rules: [] }, none, none), 'accepted');
  assert.equal(linkState({ key: 'a', tests: [], rules: ['TR-001'] }, none, none), 'unlinked');
  assert.equal(linkState({ key: 'a', tests: [test], rules: ['TR-002'] }, none, none), 'unreviewed');
  const own = report();
  own.reconcile = { tests: [], findings: [] };
  own.features[0].criteria = own.features[0].criteria.map((criterion) => ({ ...criterion, tests: [test], rules: [] }));
  own.leftOut = { 'reconcile.tests': 3408, 'reconcile.findings': 206 };
  const view = drawn(traceView(own, {}, {}));
  assert.match(view.querySelector('.coverage-words').textContent, /^5 of 5 .* 4 of those accepted/);
  assert.match(view.querySelector('tr.criterion--accepted .criterion-tests').textContent, /tests\/share\.rs:12/);
  assert.ok(!view.querySelector('.short'));
});

test('a view recorded without each criterion’s tests and rules, whose lists were shortened, says its counts may fall short', () => {
  const old = report();
  old.leftOut = { 'reconcile.tests': 3408 };
  assert.match(drawn(traceView(old, {}, {})).querySelector('.short').textContent, /older loft/);
  assert.ok(!drawn(traceView(report(), {}, {})).querySelector('.short'));
});

/** The lines of a view's fold of the findings of loft reconcile, and its summary. */
function findingsFold(view) {
  const fold = [...view.querySelectorAll('details.fold')].find((each) => /findings of loft reconcile/.test(each.querySelector('summary').textContent));
  return fold ? { summary: fold.querySelector('summary').textContent, lines: [...fold.querySelectorAll('ul.findings li')].map((li) => li.textContent) } : null;
}

test('a slim view lists each rule reported of the branch’s criteria with the criterion’s label and name', () => {
  const slim = report();
  slim.reconcile = { schema: 'loft-reconcile/3', outcome: 'passed', inScope: 4161, linked: 3738 };
  const rules = { a: [], b: ['TR-002'], c: [], d: [], e: ['TR-001'] };
  slim.features[0].criteria = slim.features[0].criteria.map((criterion) => ({ ...criterion, tests: [], rules: rules[criterion.key] }));
  const fold = findingsFold(drawn(traceView(slim, {}, {})));
  assert.equal(fold.summary, '2 findings of loft reconcile');
  assert.deepEqual(fold.lines, ['TR-002 AC-8: The link says so.', 'TR-001 AC-10: A shared list can be private again.']);
});

test('a view recorded with reconcile’s findings and without each criterion’s rules lists those findings with their rule and message', () => {
  const fold = findingsFold(drawn(traceView(report(), {}, {})));
  assert.deepEqual(fold.lines, ['TR-002 not yet reviewed', 'TR-001 no link']);
});

test('a view recorded with both each criterion’s rules and reconcile’s findings lists only the rules of the branch’s criteria', () => {
  const both = report();
  both.reconcile.findings.push({ key: 'elsewhere', rule: 'TR-003', label: 'AC-400', message: 'a criterion of another Feature' });
  both.features[0].criteria = both.features[0].criteria.map((criterion) => ({ ...criterion, tests: [], rules: criterion.key === 'e' ? ['TR-001'] : [] }));
  const fold = findingsFold(drawn(traceView(both, {}, {})));
  assert.deepEqual(fold.lines, ['TR-001 AC-10: A shared list can be private again.']);
});

test('trace names an on-demand test without changing the state of its link', () => {
  const data = report();
  data.features[0].criteria[0].tests = [{ ...data.reconcile.tests[0], onDemand: true }];
  const page = drawn(traceView(data, {}, {}));
  const names = [...page.querySelectorAll('.test-name')].map((node) => node.textContent);
  assert.ok(names.includes('an_edit_is_refused (on demand)'));
  assert.ok(names.includes('the_link_says_so'));
});

test('trace counts a changed Interface beside a Feature and opens it to its Requirements and tests', () => {
  const data = report();
  data.interfaces = [{
    key: 'lookup', name: 'Shelf lookup', label: 'IF-1',
    requirements: [{ key: 'lookup-r', name: 'The store shall return the book.' }],
    criteria: [{ key: 'answer', requirement: 'lookup-r', name: 'The title matches.', rules: [], tests: [{ file: 'lookup.rs', name: 'matches', onDemand: true }] }],
  }];
  const draw = () => drawn(traceView(data, {}, { key: 'trace-lookup' }));
  const view = draw();
  assert.equal(view.querySelector('.trace-list > summary').textContent, '6 criteria under 1 Feature and 1 Interface');
  const lookup = features(view)[1];
  assert.equal(lookup.open, false);
  assert.match(lookup.querySelector('summary').textContent, /IF-1 Shelf lookup.*1 of 1 linked/);
  lookup.open = true;
  lookup.dispatchEvent(new Event('toggle'));
  const [feature, again] = features(draw());
  assert.equal(feature.open, false);
  assert.equal(again.open, true);
  assert.match(again.querySelector('.requirement').textContent, /return the book.*1 accepted/);
  assert.match(again.querySelector('.accepted').textContent, /The title matches.*lookup.rs/);
  assert.equal(again.querySelector('.test-name').textContent, 'matches (on demand)');
});

test('trace shows zero Features or Interfaces when the report records both lists', () => {
  const summary = (data) => drawn(traceView(data)).querySelector('.trace-list > summary').textContent;
  const lookup = { key: 'lookup', name: 'Shelf lookup', criteria: [{ key: 'answer', name: 'The title matches.' }] };
  assert.equal(summary({ features: [], interfaces: [lookup] }), '1 criterion under 0 Features and 1 Interface');
  assert.equal(summary({ ...report(), interfaces: [] }), '5 criteria under 1 Feature and 0 Interfaces');
  assert.equal(summary(report()), '5 criteria under 1 Feature');
  assert.equal(summary({ ...report(), interfaces: {} }), '5 criteria under 1 Feature');
});
