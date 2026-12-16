// How the intent and the spec diff's answer to it are drawn on the two documents above an
// Assembly's records: the numbered points of the intent, and each beside the nodes that meet it,
// with what the change holds beyond the intent and what it leaves open.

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

const KEPT = { key: 'n-kept', kind: 'requirement', label: 'RQ-31', name: 'The shelf keeps its order.', parent: NODES.feature.key };
const ORDERED = { key: 'n-ordered', kind: 'criterion', label: 'AC-41', name: 'Books keep their places.', parent: KEPT.key };
const LISTED = { key: 'n-listed', kind: 'criterion', label: 'AC-42', name: 'The list names each `book`.', nameHtml: 'The list names each <code>book</code>.', parent: NODES.requirement.key };
const DROPPED = { key: 'n-dropped', kind: 'criterion', label: 'AC-43', name: 'A shelf is blue.', parent: NODES.requirement.key };
const LENT = { key: 'n-lent', kind: 'requirement', label: null, name: 'The shelf lends a book.', parent: NODES.feature.key };
const RETURNED = { key: 'n-returned', kind: 'criterion', label: null, name: 'A book comes back.', parent: LENT.key };

/** An Assembly whose agreed intent holds two aims and two things it keeps, and whose spec diff answers them. */
function answering() {
  const made = delivered();
  const agreed = made.blocks.intent.versions[1];
  Object.assign(agreed.body, {
    aims: [
      { number: 1, aim: 'An import keeps all.', aimHtml: '<p>An <code>import</code> keeps all.</p>', because: 'Shelves got lost.', becauseHtml: '<p>Shelves got <em>lost</em>.</p>' },
      { number: 2, aim: 'A reader lends.', aimHtml: '<p>A reader lends.</p>', because: 'They asked.', becauseHtml: '<p>They asked.</p>' },
    ],
    keeps: [{ number: 3, what: 'The order stays.', whatHtml: '<p>The order stays.</p>' }, { number: 4, what: 'The server.', whatHtml: '<p>The server.</p>' }],
    leavesOut: [{ what: 'Late fees.', whatHtml: '<p>Late fees.</p>', because: 'Nobody asked.', becauseHtml: '<p>Nobody asked.</p>' }],
  });
  // A later draft of the intent is not what the spec diff answers.
  made.blocks.intent.versions.push({ ...agreed, key: 'later', number: 3, body: { ...agreed.body, aims: [{ number: 1, aim: 'Another.' }], keeps: [] } });
  made.blocks.intent.version = made.blocks.intent.versions.at(-1);
  const spec = made.blocks.spec.version.body;
  delete spec.html;
  Object.assign(spec, {
    answers: [
      { to: 1, metBy: [NODES.requirement.key, DROPPED.key] },
      { to: 2, metBy: [LENT.key], because: 'A loan has an end.', becauseHtml: '<p>A <em>loan</em> has an end.</p>' },
      { to: 3, metBy: [KEPT.key] },
      { to: 4, metBy: [], because: 'Nothing states it.', becauseHtml: '<p>Nothing states it.</p>' },
    ],
    open: [{ what: 'The color.', whatHtml: '<p>The color.</p>', because: 'Later.', becauseHtml: '<p>Later.</p>' }],
  });
  const at = (node, change) => ({ ...node, change });
  for (const version of made.blocks.view.versions) {
    version.body.report.graph.nodes = [NODES.feature, NODES.requirement, at(NODES.criterion, 'added'), at(LISTED, 'changed'), at(DROPPED, 'removed'), at(LENT, 'added'), at(RETURNED, 'added')];
  }
  made.assembly.nodes = [NODES.feature, NODES.requirement, NODES.criterion, LISTED, KEPT, ORDERED, LENT, RETURNED];
  const consequence = 'A book has `one` reader. The rest wait.';
  Object.assign(made.blocks.local.version.body, { consequence, consequenceHtml: '<p>A book has <code>one</code> reader. The rest wait.</p>' });
  made.assembly.specDiff.answered = {
    intent: { block: made.blocks.intent.key, version: agreed.key },
    beyond: [{ node: LISTED, decisions: [made.blocks.local.key] }, { node: RETURNED, decisions: [made.blocks.format.key] }],
  };
  return made;
}

const shownOf = (made) => view(made, 'specify', 'c2').shown;
const panelOf = (made) => shownOf(made).querySelector('.card-panel.answered');
const words = (element) => element?.textContent.replace(/\s+/g, ' ').trim();
const rowsIn = (panel, title) => {
  const list = title ? [...panel.querySelectorAll('.answer-part')].find((each) => words(each.querySelector('h4')) === title) : panel;
  return [...list.querySelector(':scope > .answers').children];
};

test('the answer is the first panel of the spec diff, and gives each aim by its number with its reason beside the nodes that meet it', () => {
  const made = answering();
  assert.equal(words(shownOf(made).querySelector('.spec-diff .card-panel h3')), 'The intent, answered');
  const rows = rowsIn(panelOf(made));
  assert.deepEqual(rows.map((row) => words(row.querySelector('.answer-number'))), ['1', '2']);
  assert.equal(rows[0].querySelector('.point-said code').textContent, 'import');
  assert.equal(rows[0].querySelector('.point-reason em').textContent, 'lost');
  assert.match(words(rows[0].querySelector('.answer-met')), /RQ-30 The shelf keeps what is imported\./);
});

test('the points are those of the intent agreed when the spec diff was sent, though another version came since', () => {
  assert.equal(rowsIn(panelOf(answering())).length, 2);
});

test('what the intent keeps stands under What stays with its numbers', () => {
  const rows = rowsIn(panelOf(answering()), 'What stays');
  assert.deepEqual(rows.map((row) => words(row.querySelector('.answer-point'))), ['3The order stays.', '4The server.']);
});

test('a node the change removes is marked and struck through, one it changes is marked, and a new one carries no mark', () => {
  const panel = panelOf(answering());
  const met = rowsIn(panel)[0].querySelectorAll('.node-list > li');
  assert.equal(met[1].querySelector('.chip').textContent, 'removed');
  assert.match(met[1].querySelector('del').textContent, /A shelf is blue\./);
  const [changed, added] = rowsIn(panel, 'Beyond the intent');
  assert.equal(changed.querySelector('.chip').textContent, 'changed');
  assert.equal(added.querySelectorAll('.chip').length, 0);
});

test('a Requirement gives the number of its criteria, and one that is not new how the change alters them', () => {
  const rows = rowsIn(panelOf(answering()));
  assert.equal(words(rows[0].querySelector('.node-path')), '2 criteria, 1 new, 1 changed, 1 removed');
  assert.equal(words(rows[1].querySelector('.node-path')), '1 criterion');
});

test('the nodes the change leaves as they are fold behind their number until the person opens them', () => {
  const still = rowsIn(panelOf(answering()), 'What stays')[0].querySelector('.answer-still');
  const [button, held] = [still.querySelector('button'), still.querySelector('.answer-opened')];
  assert.equal(words(button), '1 already in the specification');
  assert.equal(held.hidden, true);
  button.click();
  assert.equal(held.hidden, false);
  assert.match(words(held), /RQ-31 The shelf keeps its order\. 1 criterion/);
});

test('how the nodes meet a point stands beneath them, and alone where none meets it', () => {
  const panel = panelOf(answering());
  const met = rowsIn(panel)[1].querySelector('.answer-met');
  assert.deepEqual([...met.children].map((each) => each.className), ['node-list', 'point-reason prose']);
  assert.equal(met.querySelector('em').textContent, 'loan');
  const none = rowsIn(panel, 'What stays')[1].querySelector('.answer-met');
  assert.equal(words(none), 'Nothing states it.');
  assert.equal(none.children.length, 1);
});

test('a node beyond the intent stands beside the first sentence of its decision, its number and who took it', () => {
  const [byPerson, byAgent] = rowsIn(panelOf(answering()), 'Beyond the intent');
  assert.match(words(byPerson.querySelector('.answer-why')), /^A book has one reader\. D/);
  assert.equal(byPerson.querySelector('.answer-why code').textContent, 'one');
  const [person, agent] = [byPerson, byAgent].map((row) => row.querySelector('.answer-taken'));
  assert.equal(person.title, 'Decided by Ada Reader: Keep the shelf locally');
  assert.match(words(person.querySelector('.sr-only')), /Decided by Ada Reader: Keep the shelf locally/);
  assert.ok(person.querySelector('.icon--person'));
  assert.equal(agent.title, 'Decided by Plan: Import as CSV');
  assert.ok(agent.querySelector('.icon--agent'));
});

test('each thing left open stands beside its reason, and the header counts each part that holds anything', () => {
  const made = answering();
  const [open] = rowsIn(panelOf(made), 'Left open');
  assert.deepEqual([...open.children].map(words), ['The color.', 'Later.']);
  assert.equal(words(panelOf(made).querySelector('header .criteria-count')), '2 aims, 2 to keep, 2 beyond the intent, 1 left open');
  made.assembly.specDiff.answered.beyond = [];
  delete made.blocks.spec.version.body.open;
  assert.equal(words(panelOf(made).querySelector('header .criteria-count')), '2 aims, 2 to keep');
  assert.equal(panelOf(made).querySelectorAll('.answer-part').length, 1);
});

test('choosing a node of the answer leads to its row in the Scope', () => {
  const shown = shownOf(answering());
  const link = shown.querySelector('.answered .node-link');
  assert.equal(link.dataset.node, NODES.requirement.key);
  assert.ok(shown.querySelector(`.criteria-list [id="node-${NODES.requirement.key}"]`));
});

test('a spec diff with an answer opens to its title and what it is compared with, and one with words has no such panel', () => {
  const card = shownOf(answering()).querySelector('.document.spec-diff');
  assert.equal(words(card.querySelector('.document-name')), 'The spec diff');
  assert.match(words(card.querySelector('.document-compared')), /^Compared with develop/);
  assert.equal(card.querySelectorAll('.document-words').length, 0);
  assert.equal(shownOf(delivered()).querySelectorAll('.answered').length, 0);
});

test('an agreed intent opens to its words and its aims, then gives what stays and what is left out', () => {
  const made = answering();
  made.blocks.intent.version = made.blocks.intent.versions[1];
  const card = shownOf(made).querySelector('.document.intent');
  const opening = card.querySelector('.document-body');
  const titles = (held) => [...held].map((each) => words(each.querySelector('h4')));
  assert.match(words(opening), /Readers keep a shelf of books\.They share it by a link\./);
  assert.deepEqual(titles(opening.querySelectorAll(':scope > .intent-points')), ['What it takes']);
  assert.deepEqual(titles(card.querySelectorAll('.document-whole > .intent-points')), ['What stays', 'Left out']);
  const [aims, stays] = card.querySelectorAll('.intent-points ol');
  assert.equal(aims.children[0].querySelector('.point-reason em').textContent, 'lost');
  assert.equal(stays.getAttribute('start'), '3');
  assert.equal(words(card.querySelector('.intent-points ul li')), 'Late fees.Nobody asked.');
});
