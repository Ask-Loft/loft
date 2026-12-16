// The list of a spec diff's card: every change once, marked, under its Feature or in the group of
// what lies under none, opening to its words; and the diagram, where a Component or an Interface
// changes.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { beforeEach, test } from 'node:test';
import { gunzipSync } from 'node:zlib';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { NODES, delivered, view } from './delivered.js';

globalThis.requestAnimationFrame = (callback) => setTimeout(callback, 0);

/** The ELK the page server serves, run as the page runs it, so that the diagram is laid out. */
/** @type {any} */ (globalThis).ELK = (() => {
  const code = gunzipSync(readFileSync(new URL('../../../yard-page/vendor/elk.bundled.js.gz', import.meta.url))).toString('utf8');
  const module = { exports: {} };
  new Function('module', 'exports', code)(module, module.exports);
  return module.exports;
})();

/** Waits for a diagram to be laid out and drawn. @param {number} ms */
const settled = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

const node = (key, kind, label, name, change, parent = null) => ({ key, kind, label, name, change, parent });
const REQUIREMENT = { ...NODES.requirement, change: 'changed' };
const ADDED = node('c-new', 'criterion', null, 'A shelf holds a hundred books.', 'added', NODES.requirement.key);
const REMOVED = node('c-old', 'criterion', 'AC-8', 'Books list by author.', 'removed', NODES.requirement.key);
const COMPONENT = node('cmp', 'component', 'CMP-1', 'Shelf store', 'changed');
const DECISION = { key: 'd', kind: 'decision', label: null, name: 'Keep it locally', change: 'added' };

/** Each change of the diff with its words, as `loft` records it. */
const ENTRIES = [
  { ...REQUIREMENT, words: { before: 'The shelf keeps what is typed.', after: REQUIREMENT.name } },
  { ...ADDED, words: { after: ADDED.name } },
  { ...REMOVED, words: { before: REMOVED.name } },
  { ...COMPONENT, words: { before: 'Shelf store', after: 'Shelf store' } },
  { ...DECISION, words: { after: 'Keep it locally\n\nNo server is needed.' }, subjects: [
    { key: NODES.feature.key, kind: 'feature', label: 'F-9', name: 'Keep a shelf', role: 'outcome', change: 'added' },
    { key: 'gone', kind: 'feature', label: 'F-2', name: 'Sync', role: 'affected', change: 'removed' },
  ] },
  { key: 'document:shelves', kind: 'document', label: null, name: 'shelves', change: 'added', words: { after: 'https://example.test' } },
];

/** An Assembly whose spec diff holds `entries`, and whose tasks serve nothing unless `serves` says so. */
function changing(entries = ENTRIES, serves = []) {
  const made = delivered();
  made.assembly.nodes = [];
  made.assembly.qa.proof.criteria = [];
  for (const name of ['store', 'importing', 'sync']) made.blocks[name].version.body.serves = name === 'store' ? serves : [];
  const decisions = entries.filter((entry) => entry.kind === 'decision');
  const nodes = [NODES.feature, NODES.requirement, ...entries.filter((entry) => !['decision', 'document'].includes(entry.kind))];
  const graph = { nodes: [...new Map(nodes.map((each) => [each.key, each])).values()], decisions, edges: [], diff: entries };
  for (const version of made.blocks.view.versions) version.body.report.graph = graph;
  return made;
}

const cardOf = (made, more) => view(made, 'specify', 'c2', more).shown.querySelector('.document.spec-diff');
const rowOf = (card, key) => card.querySelector(`[id="node-${key}"]`);

test('the spec diff lists each node and decision it changes once, marked new, changed or removed, under its Feature or in the group of what lies under none', () => {
  const card = cardOf(changing());
  const groups = [...card.querySelectorAll('.criteria-group')];
  assert.deepEqual(groups.map((group) => group.querySelector('.criteria-group-name').textContent.trim()), ['F-9 Keep a shelf', 'Components and Interfaces', 'Decisions', 'Other nodes']);
  assert.deepEqual(ENTRIES.map(({ key }) => card.querySelectorAll(`[id="node-${key}"]`).length), ENTRIES.map(() => 1));
  const mark = (key) => rowOf(card, key).querySelector('.chip').textContent;
  assert.deepEqual(ENTRIES.map(({ key }) => mark(key)), ['changed', 'new', 'removed', 'changed', 'new', 'new']);
  assert.ok(groups[0].contains(rowOf(card, ADDED.key)) && groups[1].contains(rowOf(card, COMPONENT.key)) && groups[2].contains(rowOf(card, DECISION.key)));
  assert.ok(!groups[0].querySelector('summary .chip'), 'a node left as it is carries no mark');
});

test('the list stands in place of the diagram and the diff of the view the spec diff was sent with', () => {
  const card = cardOf(changing(ENTRIES.filter(({ kind }) => kind !== 'component')));
  assert.ok(card.querySelector('.criteria-list'));
  assert.ok(!card.querySelector('.loft-view, .change-tree, .spec-drawing'));
  assert.match(card.querySelector('.recorded').textContent, /^Recorded abcdef0123 on feat\/shelf/);
});

test('a node changed opens to its words with what was removed and added marked, and one added only where its words say more than its name', () => {
  const made = changing();
  const card = cardOf(made);
  const words = (key) => rowOf(card, key).querySelector(':scope > .node-words, :scope > .criterion-words > .node-words');
  const changed = words(REQUIREMENT.key);
  const toggle = rowOf(card, REQUIREMENT.key).querySelector(':scope > h4 > .words-toggle');
  assert.equal(toggle.title, 'What changed');
  const state = () => [toggle.getAttribute('aria-expanded'), changed.hasAttribute('hidden')];
  assert.deepEqual([toggle.getAttribute('aria-controls'), ...state()], [changed.id, 'false', true]);
  toggle.click();
  assert.deepEqual(state(), ['true', false]);
  assert.ok(!cardOf(made).querySelector(`[id="${changed.id}"]`).hasAttribute('hidden'), 'it stays open as the page draws again');
  toggle.click();
  assert.deepEqual(state(), ['false', true]);
  assert.deepEqual([changed.querySelector('del').textContent.trim(), changed.querySelector('ins').textContent.trim()], ['typed.', 'imported.']);
  assert.ok(!words(ADDED.key));
  assert.equal(rowOf(card, COMPONENT.key).querySelector('.change-note').textContent, 'Only its other fields changed.');
});

test('the words of a new decision stand beneath its title, with nothing to open', () => {
  const decided = rowOf(cardOf(changing()), DECISION.key).querySelector('.criterion-words');
  assert.ok(!decided.querySelector('details'));
  assert.deepEqual([...decided.children].map((part) => part.className), ['is-decision', 'node-text', 'node-subjects']);
  assert.equal(decided.querySelector('.node-text').textContent, 'No server is needed.', 'its name is not said again');
});

test('a node changed is given among the functional changes with what changed in its words and no mark, and one removed with its mark', () => {
  const made = changing();
  const named = ({ key, kind, label, name }) => ({ key, kind, label, name });
  made.assembly.specDiff.blastRadius = { changed: [named(REQUIREMENT)], removed: [named(REMOVED)], superseded: [], retired: [] };
  const touched = cardOf(made).querySelector('.touched');
  const [changed, removed] = [REQUIREMENT, REMOVED].map(({ key }) => touched.querySelector(`[data-key="${key}"]`));
  assert.ok(!changed.querySelector('.chip'));
  assert.ok(changed.querySelector('.is-touched > .words-toggle'), 'after its name');
  assert.ok(changed.querySelector('.node-words del'));
  assert.equal(removed.querySelector('del .chip').textContent, 'removed');
});

test('a decision gives each subject it gained or lost, leading to its row where the list holds it', () => {
  const made = changing();
  const { shown, asked } = view(made, 'specify', 'c2');
  const subjects = [...shown.querySelectorAll('.document.spec-diff .node-subjects > li')];
  assert.deepEqual(subjects.map((each) => each.querySelector('.node-role').textContent), ['Outcome', 'No longer affects']);
  assert.match(subjects[1].textContent, /F-2 Sync/);
  assert.ok(!subjects[1].querySelector('.node-link'), 'the list holds no row for it');
  subjects[0].querySelector('.node-link').click();
  assert.deepEqual(asked.nodes, [NODES.feature.key]);
});

test('a node the spec diff removes is struck through, with no state and no task, and is not among the criteria counted', () => {
  const card = cardOf(changing(ENTRIES, [REMOVED.key]));
  const row = rowOf(card, REMOVED.key);
  assert.match(row.querySelector('del').textContent, /AC-8 removed Books list by author\./);
  assert.ok(!row.querySelector('.criterion-state'));
  assert.ok(!row.querySelector('.label-slot'));
  assert.equal(card.querySelector('.criteria-list > header .criteria-count').textContent, '0 of 1 criterion built');
});

test('the diagram stands in a closed fold beneath the list only where a Component or an Interface changes, and choosing a box of it leads to its row', async () => {
  const { shown, asked } = view(changing(), 'specify', 'c2');
  document.body.append(shown);
  const fold = shown.querySelector('.document.spec-diff .criteria-list ~ .connects');
  assert.equal(fold.open, false);
  assert.equal(fold.querySelector('summary').textContent, 'How it connects');
  await settled(400);
  fold.querySelector(`.spec-diagram [data-key="${COMPONENT.key}"]`).dispatchEvent(new Event('click', { bubbles: true }));
  assert.deepEqual(asked.nodes, [COMPONENT.key]);
  shown.remove();
  const others = ENTRIES.filter(({ kind }) => kind !== 'component');
  assert.ok(!cardOf(changing(others)).querySelector('.connects'));
  const made = changing(others);
  for (const version of made.blocks.view.versions) version.body.report.graph.nodes.push({ ...COMPONENT, change: null });
  assert.ok(!cardOf(made).querySelector('.connects'), 'a Component drawn for context alone');
});

test('a new node is marked new once, and what it holds is not marked again, while a new node under one already approved is', () => {
  const feature = node('f-new', 'feature', null, 'Share a shelf', 'added');
  const requirement = node('r-new', 'requirement', null, 'The shelf shall be shared by a link.', 'added', feature.key);
  const under = node('c-under', 'criterion', null, 'The link opens the shelf.', 'added', requirement.key);
  const entries = [feature, requirement, under, ADDED].map((each) => ({ ...each, words: { after: each.name } }));
  const card = cardOf(changing(entries));
  const marks = entries.map(({ key }) => (key === feature.key ? rowOf(card, key).querySelector('summary .chip') : rowOf(card, key).querySelector(':scope > h4 .chip, :scope > .criterion-words .chip'))?.textContent ?? null);
  assert.deepEqual(marks, ['new', null, null, 'new']);
});

test('each subject of a decision is marked by the icon of its role, whose words are given on hover and to a reader, the outcome first', () => {
  const subject = (key, role) => ({ key, kind: 'feature', label: `F-${key}`, name: `Feature ${key}`, role, change: 'added' });
  const decision = { ...DECISION, words: { after: DECISION.name }, subjects: [subject('1', 'affected'), subject('2', 'affected'), subject('3', 'outcome')] };
  const rows = [...cardOf(changing([decision])).querySelectorAll('.node-subjects > li')];
  const role = (row) => row.querySelector('.node-role');
  assert.deepEqual(rows.map((row) => [role(row).title, role(row).querySelector('.sr-only').textContent]), [['Outcome', 'Outcome'], ['Affects', 'Affects'], ['Affects', 'Affects']]);
  const drawn = rows.map((row) => role(row).querySelector('.icon').innerHTML);
  assert.equal(drawn[1], drawn[2]);
  assert.notEqual(drawn[0], drawn[1], 'each role has its own icon');
});

test("the icon that opens a Feature's words stands within its fold and shows its title, and one after a name gives its title on hover and to a reader", () => {
  const feature = node('f-new', 'feature', null, 'Share a shelf', 'added');
  const card = cardOf(changing([...ENTRIES, { ...feature, words: { after: 'Share a shelf\n\nBy a link.' } }]));
  const titleOf = (toggle) => [toggle.title, toggle.querySelector('span').textContent, toggle.querySelector('span').className];
  const within = rowOf(card, feature.key).querySelector('.criteria-group-body > .words-toggle');
  assert.deepEqual(titleOf(within), ['Description', 'Description', '']);
  const after = rowOf(card, REQUIREMENT.key).querySelector(':scope > h4 > .words-toggle');
  assert.deepEqual(titleOf(after), ['What changed', 'What changed', 'sr-only']);
  assert.notEqual(within.querySelector('.icon').innerHTML, after.querySelector('.icon').innerHTML, 'each has its own icon');
});

test('a Product or a Feature Group that changes stands before the Features', () => {
  const group = node('fg', 'feature_group', null, 'Shelves', 'added');
  const card = cardOf(changing([...ENTRIES, { ...group, words: { after: 'Shelves\n\nWhat a reader\nkeeps.' } }]));
  assert.equal(card.querySelector('.criteria-group-name').textContent, 'Products and Feature Groups');
  const row = rowOf(card, group.key);
  const [toggle, words] = [row.querySelector('.criterion-words > span > .words-toggle'), row.querySelector('.node-words')];
  assert.deepEqual([toggle.title, words.hasAttribute('hidden'), words.textContent], ['Description', true, 'What a reader keeps.']);
  toggle.click();
  assert.ok(!words.hasAttribute('hidden'));
});
