// The ties between the criteria of an Assembly and the tasks that build them: the list in the spec
// diff's card, how far each criterion is, and what a node and a criterion lead to when picked.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { NODES, T, delivered, view } from './delivered.js';
import { open } from '../fixtures.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

/** A second criterion of the fixture's Requirement, which no task serves by itself. */
const SECOND = { key: '01a2f000-0000-7000-8000-000000000004', kind: 'criterion', label: 'AC-41', name: 'An import keeps the order of the books.', parent: NODES.requirement.key };
/** A criterion of another Feature. */
const ELSEWHERE = { key: '01a2f000-0000-7000-8000-000000000006', kind: 'criterion', label: 'AC-50', name: 'A list is shared by a link.', parent: '01a2f000-0000-7000-8000-000000000005' };
const OTHER = { key: '01a2f000-0000-7000-8000-000000000005', kind: 'feature', label: 'F-10', name: 'Share a list', parent: null };

/**
 * An Assembly whose tasks `states` gives, by their names, as their state and the nodes they serve,
 * with every node known and none of them proven at QA.
 */
function building(states) {
  const made = delivered();
  for (const name of ['store', 'importing', 'sync']) {
    const [state, serves] = states[name] ?? ['dropped', []];
    const task = made.blocks[name];
    Object.assign(task.version.body, { state, serves: serves.map((node) => node.key) });
    if (state === 'open') task.executions = [];
  }
  made.assembly.nodes = [NODES.feature, NODES.requirement, NODES.criterion, SECOND, OTHER, ELSEWHERE];
  made.assembly.qa.proof.criteria = [];
  return made;
}

/** The list of `made`'s spec diff card. */
function listOf(made, more) {
  return view(made, 'build', 'c5', more).shown.querySelector('.document.spec-diff .criteria-list');
}

/** The row of `node` in `list`. */
const rowOf = (list, node) => list.querySelector(`#node-${node.key}`);

/** How far the criterion `node` reads to be. */
const standing = (list, node) => rowOf(list, node).querySelector('.criterion-state').title;

/** The titles of the tasks listed at `node` itself, and at no node under it. */
const listedAt = (list, node) =>
  [...rowOf(list, node).querySelectorAll(':scope > .built-by .task-link-title, :scope > .criterion-words > .built-by .task-link-title, :scope > .criteria-group-body > .built-by .task-link-title')].map((title) => title.textContent);

/** The titles of every task listed. */
const listed = (list) => [...list.querySelectorAll('.task-link-title')].map((title) => title.textContent);

/** Has the spec diff of `made` add `nodes`. */
function adding(made, ...nodes) {
  for (const version of made.blocks.view.versions) version.body.report.graph.nodes = nodes.map((node) => ({ ...node, change: 'added' }));
  return made;
}

test('a task that serves a Requirement builds each criterion under it, whether the spec diff changes it or not', () => {
  const list = listOf(building({ store: ['done', [NODES.requirement]] }));
  assert.deepEqual([NODES.criterion, SECOND].map((node) => standing(list, node)), ['Built', 'Built']);
  assert.equal(rowOf(list, NODES.requirement).querySelectorAll('.criterion').length, 2);
  assert.ok(!rowOf(list, ELSEWHERE), 'a criterion no task serves and the diff leaves alone is not listed');
});

test('a task that serves a Feature builds each criterion under it that the list holds', () => {
  const list = listOf(adding(building({ store: ['active', [NODES.feature]] }), NODES.criterion));
  assert.equal(standing(list, NODES.criterion), 'In work');
  assert.ok(!rowOf(list, SECOND), 'the criteria of a Feature served are listed where the spec diff changes them');
});

test('each node of the list with no label yet stands after the slot for one, its kind’s prefix: a Feature, a Requirement and a criterion', () => {
  const made = building({ store: ['active', [NODES.feature]] });
  made.assembly.nodes = [NODES.feature, NODES.requirement, NODES.criterion].map((node) => ({ ...node, label: null }));
  const slots = [...listOf(adding(made, NODES.criterion)).querySelectorAll('.label-slot')];
  assert.deepEqual(slots.map((slot) => slot.textContent), ['F', 'RQ', 'AC']);
  const words = listOf(adding(building({ store: ['dropped', []] }), NODES.criterion)).querySelector('.criterion-words');
  assert.deepEqual([...words.children].map((part) => part.textContent.trim()), ['ACCriterion, no label yet new An import keeps empty shelves.'], 'on the line of its name');
  assert.ok(![...listOf(building({ store: ['active', [SECOND]] })).querySelectorAll('.criteria-group-name')].some((name) => name.querySelector('.label-slot')), 'a Feature with a label has none');
});

test('each task is listed once, at the node it serves', () => {
  const list = listOf(building({ store: ['done', [NODES.feature]], importing: ['done', [NODES.requirement]], sync: ['done', [NODES.criterion]] }));
  assert.deepEqual([NODES.feature, NODES.requirement, NODES.criterion, SECOND].map((node) => listedAt(list, node)), [['Store the shelf'], ['Import a shelf'], ['Sync shelves'], []]);
  assert.equal(listed(list).length, 3);
});

test('a criterion reads as built once each task that builds it is done, as in work while one has begun, as planned while none has and as with no task yet where none builds it', () => {
  const states = (store, importing) => building({ store: [store, [NODES.criterion]], importing: [importing, [NODES.criterion]] });
  assert.deepEqual(
    [states('done', 'done'), states('done', 'open'), states('active', 'open'), states('open', 'open')].map((made) => standing(listOf(made), NODES.criterion)),
    ['Built', 'In work', 'In work', 'Planned'],
  );
  assert.equal(standing(listOf(adding(building({ store: ['done', [NODES.criterion]] }), NODES.criterion, ELSEWHERE)), ELSEWHERE), 'No task yet');
});

test('how far a criterion is stands as an icon of its own, its word given on hover and to a reader', () => {
  const state = (list, node) => rowOf(list, node).querySelector('.criterion-state');
  const proven = building({ store: ['done', [NODES.criterion]] });
  proven.assembly.qa.proof.criteria = [{ key: NODES.criterion.key, passes: true }];
  const shown = [
    state(listOf(proven), NODES.criterion),
    state(listOf(building({ store: ['done', [NODES.criterion]] })), NODES.criterion),
    state(listOf(building({ store: ['active', [NODES.criterion]] })), NODES.criterion),
    state(listOf(building({ store: ['open', [NODES.criterion]] })), NODES.criterion),
    state(listOf(adding(building({ store: ['done', [NODES.criterion]] }), NODES.criterion, ELSEWHERE)), ELSEWHERE),
  ];
  assert.deepEqual(shown.map((each) => each.title), ['Proven', 'Built', 'In work', 'Planned', 'No task yet']);
  assert.ok(shown.every((each) => each.querySelector('.sr-only').textContent.trim() === each.title));
  const icons = shown.map((each) => each.querySelector('.icon').getAttribute('class'));
  assert.equal(new Set(icons).size, 5, 'none shares its icon with another');
  assert.equal(icons[4], 'icon icon--untasked');
});

/** The list of an Assembly whose tasks stand at `states` and whose spec diff changes `files`. */
const changing = (states, ...files) => {
  const made = building(states);
  made.assembly.specDiff.files = files;
  return listOf(made);
};

test('the list names each file the spec diff changes by its path, marked new, changed or removed, and outside any fold', () => {
  const filesOf = (list) => [...list.querySelectorAll('.changed-files > li')].map((item) => item.textContent);
  const [lint, monitoring] = [{ path: 'spec/lint.yaml', change: 'changed' }, { path: 'spec/berth.yaml', change: 'added' }];
  const both = changing({ store: ['done', [NODES.criterion]] }, lint, monitoring);
  assert.deepEqual(filesOf(both), ['changed spec/lint.yaml', 'new spec/berth.yaml']);
  assert.ok(!both.querySelector('.changed-files').closest('details'));
  const alone = changing({}, { ...monitoring, change: 'removed' });
  assert.deepEqual([alone.querySelector('header h3').textContent, filesOf(alone)], ['Scope', ['removed spec/berth.yaml']], 'where the list holds no node');
});

test('the list marks a file whose change this page does not know, as a later loft may record, with the recorded word, in a plain chip', () => {
  for (const change of ['renamed', 'constructor']) {
    const mark = changing({}, { path: 'spec/lint.yaml', change }).querySelector('.changed-files .chip');
    assert.deepEqual([mark.textContent, mark.className], [change, 'chip chip--plain']);
  }
});

test('a dropped task builds nothing', () => {
  const list = listOf(building({ store: ['done', [NODES.criterion]], importing: ['dropped', [NODES.criterion]] }));
  assert.deepEqual(listedAt(list, NODES.criterion), ['Store the shelf']);
  assert.equal(standing(list, NODES.criterion), 'Built');
  const alone = listOf(building({ store: ['dropped', [NODES.criterion]] }));
  assert.deepEqual([listed(alone),standing(alone, NODES.criterion)], [[], 'No task yet']);
});

test("a criterion QA's proof shows with a passing test reads as proven", () => {
  const made = building({ store: ['done', [NODES.requirement]] });
  made.assembly.qa.proof.criteria = [{ key: NODES.criterion.key, passes: true }, { key: SECOND.key, passes: false }];
  const list = listOf(made);
  assert.deepEqual([standing(list, NODES.criterion), standing(list, SECOND)], ['Proven', 'Built']);
});

test("the list's head gives how many of the criteria listed are built", () => {
  const made = building({ store: ['done', [NODES.criterion]], importing: ['open', [SECOND]] });
  const card = view(made, 'build', 'c5').shown.querySelector('.document.spec-diff');
  assert.equal(card.querySelector('.criteria-list > header .criteria-count').textContent, '1 of 2 criteria built');
  const bar = card.querySelector('.criteria-list > .segments');
  assert.deepEqual([...bar.children].map((segment) => segment.className), ['segment segment--built', 'segment segment--planned']);
  assert.deepEqual([...card.querySelectorAll('.criteria-list > .segment-key > li')].map((item) => item.textContent), ['1 built', '1 planned']);
});

test('each task of the list shows its title and its state, and once done the commit that completed it', () => {
  const list = listOf(building({ store: ['done', [NODES.criterion]], importing: ['active', [NODES.criterion]] }));
  assert.deepEqual(
    [...rowOf(list, NODES.criterion).querySelectorAll('.task-link')].map((task) => ['.task-link-title', '.task-link-state', 'code'].map((part) => task.querySelector(part)?.textContent)),
    [['Store the shelf', 'Done', '1111111111'], ['Import a shelf', 'In work', undefined]],
  );
});

test("the plan shows how many of the spec diff's criteria its tasks build", () => {
  const made = adding(building({ store: ['open', [NODES.criterion]] }), NODES.criterion, ELSEWHERE);
  const plan = (made) => view(made, 'build', 'c5').shown.querySelector('.build-plan .plan-covers')?.textContent;
  assert.equal(plan(made), 'Its tasks build 1 of the 2 criteria the specification adds or changes.');
  delete made.blocks.plan.outcome;
  made.blocks.plan.responses = [];
  made.log.submissions = [open([made.blocks.plan], T('11:58'))];
  assert.equal(plan(made), 'Its tasks build 1 of the 2 criteria the specification adds or changes.', 'while it waits as well');
  assert.equal(plan(building({ store: ['open', [NODES.criterion]] })), undefined, 'a spec diff that changes no criterion has none to count');
});

test("only the plan as it stands now shows how many of the spec diff's criteria its tasks build", () => {
  const made = adding(building({ store: ['open', [NODES.criterion]] }), NODES.criterion, ELSEWHERE);
  const { plan } = made.blocks;
  const again = { ...plan.version, key: `${plan.key}-2`, number: 2, act: { ...plan.version.act, at: T('13:12'), revision: 100 }, body: { ...plan.version.body, title: 'Again', markdown: 'Again.' } };
  plan.versions = [...plan.versions, again];
  plan.version = again;
  delete plan.outcome;
  const covers = (cycle) => [...view(made, 'build', cycle).shown.querySelectorAll('.plan-item')].map((row) => [row.querySelector('h3').textContent, Boolean(row.querySelector('.plan-covers'))]);
  assert.deepEqual(covers('c5'), [['Build the shelf', false]]);
  assert.deepEqual(covers('c7'), [['Build the shelf', false], ['Again', true]]);
});

test('a spec node a task or a decision names leads to its row of the spec diff, shown whole with its Feature unfolded', () => {
  const made = building({ store: ['active', [NODES.criterion]], importing: ['active', [ELSEWHERE]] });
  const first = view(made, 'build', 'c5');
  const row = first.shown.querySelector(`#block-${made.blocks.store.id}`);
  row.querySelector('.task-nodes .node-link').click();
  assert.deepEqual(first.asked.nodes, [NODES.criterion.key]);
  assert.ok(!first.shown.querySelector('.document.spec-diff').classList.contains('is-whole'));

  const picked = { node: NODES.criterion.key, arriving: true };
  const card = view(made, 'build', 'c5', picked).shown.querySelector('.document.spec-diff');
  assert.ok(card.classList.contains('is-whole'));
  assert.ok(card.querySelector(`.criteria-group[open] [id="node-${NODES.criterion.key}"]`));
  assert.deepEqual([...card.querySelectorAll('.criteria-group')].map((fold) => [fold.querySelector('.criteria-group-name').textContent.trim(), fold.open]), [['F-9 Keep a shelf', true], ['F-10 Share a list', false]]);

  const specify = view(made, 'specify', 'c2');
  specify.shown.querySelector(`#block-${made.blocks.format.id} .bears-on .node-link`).click();
  assert.deepEqual(specify.asked.nodes, [NODES.criterion.key], "a decision's node as well");
});

test('the card a node led to stays as the person folds it while the page draws again at the same address', () => {
  const made = building({ store: ['active', [NODES.criterion]], importing: ['active', [ELSEWHERE]] });
  const at = (arriving) => view(made, 'build', 'c5', { node: NODES.criterion.key, arriving }).shown.querySelector('.document.spec-diff');
  at(true).querySelector('.document-toggle').click();
  assert.ok(!at(false).classList.contains('is-whole'), 'folded by the person, it stays folded');
  assert.ok(at(true).classList.contains('is-whole'), 'and shows again once the node is picked again');
});

test("a label written in the plan or in a task leads to its node's row, and one the list does not hold stays as it is written", () => {
  const made = building({ store: ['active', [SECOND]] });
  made.blocks.plan.version.body.html = '<p>First AC-41, then AC-99, as <a href="#x">AC-41</a> and <code>AC-41</code> say.</p>';
  made.blocks.store.version.body.detailHtml = '<p>Meets AC-41.</p>';
  const { shown, asked } = view(made, 'build', 'c5');
  const plan = shown.querySelector('.plan-words');
  assert.equal(plan.textContent, 'First AC-41, then AC-99, as AC-41 and AC-41 say.');
  assert.deepEqual([...plan.querySelectorAll('.node-link')].map((link) => [link.textContent, link.parentElement.tagName]), [['AC-41', 'P'], ['AC-41', 'CODE']]);
  plan.querySelector('.node-link').click();
  shown.querySelector(`#block-${made.blocks.store.id} .task-detail .node-link`).click();
  assert.deepEqual(asked.nodes, [SECOND.key, SECOND.key]);
});

test('a node the list does not hold is named with nothing to pick, as each is before the spec diff is sent', () => {
  const made = building({ store: ['active', [NODES.criterion]] });
  made.blocks.format.version.body.bearsOn = [ELSEWHERE.key];
  const bears = view(made, 'specify', 'c2').shown.querySelector(`#block-${made.blocks.format.id} .bears-on`);
  assert.equal(bears.textContent, 'AC-50 A list is shared by a link.');
  assert.ok(!bears.querySelector('.node-link'));
  delete made.blocks.spec.outcome;
  made.blocks.spec.responses = [];
  const task = view(made, 'build', 'c5').shown.querySelector(`#block-${made.blocks.store.id} .task-nodes`);
  assert.match(task.textContent, /An import keeps empty shelves\./);
  assert.ok(!task.querySelector('.node-link'));
});

/** The names of the tasks of `made` that the page was asked to show once `pick` picks in its list. */
function leads(made, pick) {
  const { shown, asked } = view(made, 'build', 'c5');
  pick(shown.querySelector('.criteria-list'));
  const names = new Map(['store', 'importing', 'sync'].map((name) => [made.blocks[name].key, name]));
  return asked.tasks.map((key) => names.get(key));
}

/** Picks the fixture's criterion in `list`. */
const pickCriterion = (list) => rowOf(list, NODES.criterion).querySelector('.criterion-link').click();

test('a criterion leads to the last task done of those that serve it, else to the one active, else to the first planned', () => {
  const both = (store, importing) => building({ store: [store, [NODES.criterion]], importing: [importing, [NODES.criterion]] });
  assert.deepEqual(leads(both('done', 'done'), pickCriterion), ['importing'], 'the import ended last');
  assert.deepEqual(leads(both('done', 'active'), pickCriterion), ['store']);
  assert.deepEqual(leads(both('open', 'active'), pickCriterion), ['importing']);
  assert.deepEqual(leads(both('open', 'open'), pickCriterion), ['store']);
});

test('a criterion leads to a task that serves it before one that serves its Requirement, and to that before one that serves its Feature', () => {
  const of = (...serves) => building(Object.fromEntries(['store', 'importing'].map((name, index) => [name, ['done', [serves[index]]]])));
  assert.deepEqual(leads(of(NODES.criterion, NODES.requirement), pickCriterion), ['store'], 'though the import ended last');
  assert.deepEqual(leads(of(NODES.requirement, NODES.feature), pickCriterion), ['store']);
  assert.deepEqual(leads(building({ importing: ['done', [NODES.feature, NODES.requirement]] }), pickCriterion), ['importing']);
});

test('each task of the list is picked by itself', () => {
  const made = building({ store: ['done', [NODES.feature]], importing: ['done', [NODES.requirement]], sync: ['open', [NODES.criterion]] });
  assert.deepEqual(leads(made, (list) => list.querySelectorAll('.task-link').forEach((task) => task.click())), ['store', 'importing', 'sync']);
});

test("a criterion of the list and one in QA's proof lead to the tasks that build it", () => {
  const made = adding(building({ store: ['done', [NODES.criterion]] }), NODES.criterion);
  made.assembly.qa.proof.criteria = [{ key: NODES.criterion.key, label: null, name: NODES.criterion.name, tests: [], passes: true }];
  const { shown, asked } = view(made, 'qa', 'c8');
  shown.querySelector('.document.spec-diff .criteria-list .task-link').click();
  shown.querySelector('.qa-proof .criterion-link').click();
  shown.querySelector('.qa-proof .task-link').click();
  assert.deepEqual(asked.tasks, Array(3).fill(made.blocks.store.key));
});

test('a task that serves a Requirement shows the criteria under it in a fold, each leading to its row', () => {
  const made = building({ store: ['active', [NODES.requirement]], importing: ['active', [ELSEWHERE]] });
  const { shown, asked } = view(made, 'build', 'c5');
  const fold = shown.querySelector(`#block-${made.blocks.store.id} details.served-criteria`);
  assert.deepEqual([fold.open, fold.querySelector('summary').textContent], [false, '2 criteria']);
  assert.deepEqual([...fold.querySelectorAll('li')].map((item) => item.textContent.trim()), ['ACCriterion, no label yet An import keeps empty shelves.', 'AC-41 An import keeps the order of the books.']);
  fold.querySelectorAll('.node-link')[1].click();
  assert.deepEqual(asked.nodes, [SECOND.key]);
  assert.ok(!shown.querySelector(`#block-${made.blocks.importing.id} details.served-criteria`), 'a criterion served has none under it');
});
