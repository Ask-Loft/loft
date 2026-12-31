// The record of each station of an Assembly: the intent and the spec diff above it, the head of
// the cycle picked, the blocks of the station's stages in that cycle with their study, and Build's,
// QA's and Ship's own parts, drawn from an Assembly that went through every station.

import { forget, root } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import { readFileSync } from 'node:fs';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { foldDocuments } from '../../../yard-page/assembly/documents.js';
import { submissionPanel } from '../../../yard-page/answers/answering.js';
import { begin } from '../../../yard-page/answers/question-form.js';
import { waitingModal } from '../../../yard-page/activity/waiting.js';
import * as modal from '../../../yard-page/shell/modal.js';
import { assemblyHead } from '../../../yard-page/assembly/head/head.js';
import { placeOfBlock } from '../../../yard-page/assembly/record.js';
import { checksAtBuild } from '../../../yard-page/assembly/records.js';
import { stationsOf } from '../../../yard-page/assembly/assembly.js';
import { NODES, T, atQa, delivered, drawing, heard, returnFold, view } from './delivered.js';
import { EXPLORE, MAIN, open } from '../fixtures.js';

const css = readFileSync(new URL('../../../yard-page/yard.css', import.meta.url), 'utf8');

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

/** Takes the person's verdict off `block` and has its submission wait on the person. */
function waitOn(made, block, at) {
  delete block.outcome;
  block.responses = [];
  made.log.submissions = [open([block], at)];
}

test('an intent not yet sent reads as not written yet, and says that the agent writes it from the discussion and sends it for approval', () => {
  const made = delivered();
  delete made.blocks.intent.outcome;
  made.blocks.intent.responses = [];
  const intent = view(made).shown.querySelector('.document.intent');
  assert.equal(intent.querySelector('.document-state').textContent, 'Not written yet');
  assert.match(intent.querySelector('.document-body').textContent, /The agent writes the intent from the discussion and sends it here for your approval\./);
  assert.ok(!intent.querySelector('.decision-bar, .document-toggle'));
});

test("an intent sent and not decided waits on the person's approval, with when it was sent and the control to approve or reject it", () => {
  const made = delivered();
  waitOn(made, made.blocks.intent, T('10:20'));
  const intent = view(made).shown.querySelector('.document.intent');
  const state = intent.querySelector('.document-state');
  assert.match(state.textContent, /^Waits on your approvalSent at /);
  assert.equal(state.querySelector('time').getAttribute('datetime'), T('10:20'));
  assert.deepEqual(decidedAtFoot(intent, made.blocks.intent), ['Approve', 'Reject…']);
});

/**
 * The controls of the bar that decides `block` at the foot of the card `part`, which shows the
 * whole of it while it waits.
 */
function decidedAtFoot(part, block) {
  const bar = part.lastElementChild;
  assert.ok(bar?.matches(`.decision-bar[data-key="${block.key}"]`), "the bar stands at the card's foot");
  assert.ok(part.classList.contains('is-whole'), 'shown whole');
  assert.ok(!part.querySelector('.document-toggle'), 'with nothing to fold');
  return [...bar.querySelectorAll('.decision-row button')].map((control) => control.textContent);
}

test('an agreed intent reads as agreed, with when and who agreed it, and opens to its title and its first part, the part after it fading out', () => {
  const made = delivered();
  const intent = view(made).shown.querySelector('.document.intent');
  const head = intent.querySelector('.document-head');
  assert.match(head.querySelector('.document-state').textContent, /^Agreed /);
  assert.equal(head.querySelector('.document-state time').getAttribute('datetime'), T('10:30'));
  assert.equal(head.querySelector('.actor--person').textContent, 'Ada Reader');
  const body = intent.querySelector('.document-body');
  assert.deepEqual(
    [...body.children].map((part) => part.className),
    ['document-name', 'prose', 'document-whole'],
  );
  assert.equal(body.querySelector(':scope > .prose').textContent, 'Readers keep a shelf of books.');
  const whole = body.querySelector('.document-whole');
  assert.match(whole.textContent, /^They share it by a link\./, 'the part after it, which fades out');
  assert.ok(!intent.classList.contains('is-whole'));
  assert.ok(whole.hasAttribute('inert'), 'out of reach until the whole is shown');
});

test('each earlier version of the intent is offered after it, with its outcome, who decided it and when', () => {
  const made = delivered();
  const earlier = view(made).shown.querySelector('.document.intent details.earlier-versions');
  assert.equal(earlier.querySelector('summary').textContent, '1 earlier version of the intent');
  const [first] = earlier.querySelectorAll('li');
  assert.match(first.textContent, /^Version 1, sent .*: Rejected by Ada Reader .*: Say who shares it\.$/);
  assert.equal(first.querySelector('.verdict time').getAttribute('datetime'), T('10:10'));
});

test("the intent and the spec diff stand above every station's record", () => {
  const made = delivered();
  for (const station of ['order', 'specify', 'build', 'qa', 'ship']) {
    const shown = view(made, station).shown;
    const parts = [...shown.children].map((child) => child.className);
    assert.deepEqual(parts.slice(1, 4), ['document intent is-approved', 'document spec-diff is-approved', 'station-record'], station);
  }
});

/** The Assembly's view drawn as the page draws it, its Yard Log the one drawn, at `station` where one is picked. */
function drawn(made, station) {
  kept.begin(made.log);
  const { shown } = view(made, station);
  root().replaceChildren(shown);
  return shown;
}

/** The intent and the spec diff of a view drawn, each a card. */
function documentsOf(shown) {
  return [shown.querySelector('.document.intent'), shown.querySelector('.document.spec-diff')];
}

/** Whether each of `cards` shows its whole, as its control says too. */
function whole(cards) {
  return cards.map((card) => {
    const toggle = card.querySelector('.document-toggle');
    const shown = card.classList.contains('is-whole');
    if (toggle) assert.equal(toggle.getAttribute('aria-expanded'), String(shown));
    return shown;
  });
}

/** Shows the whole of `card` as the person does. */
function showWhole(card) {
  card.querySelector('.document-toggle').click();
}

test("the Assembly's view opened with no station picked shows each decided document to its opening, as a pick does", () => {
  const made = delivered();
  assert.deepEqual(whole(documentsOf(drawn(made))), [false, false]);
  assert.deepEqual(whole(documentsOf(drawn(made, 'build'))), [false, false]);
});

test('a decided intent or spec diff shows a header line of its title, its state, when and who decided it, then the control that shows the whole of it, above its opening alone, fading out', () => {
  const made = delivered();
  const [intent, diff] = documentsOf(drawn(made, 'build'));
  for (const card of [intent, diff]) {
    assert.deepEqual([...card.children].map((part) => part.className), ['document-head', 'document-body']);
    const head = card.querySelector('.document-head');
    assert.deepEqual([...head.children].map((part) => part.className), ['document-title', 'document-state', 'actor actor--person', 'document-toggle']);
    assert.ok(card.querySelector('.document-whole').hasAttribute('inert'));
  }
  assert.match(intent.querySelector('.document-head').textContent, /^The intentAgreed .*Ada Reader/);
  assert.match(diff.querySelector('.document-head').textContent, /^SpecificationApproved .*Ada Reader/);
});

test('the control is a chevron that turns over, its words, Show the whole intent or Show the whole specification, and then Show only its opening, given on hover and to a reader', () => {
  const made = delivered();
  const says = (card) => {
    const toggle = card.querySelector('.document-toggle');
    assert.ok(toggle.querySelector('.icon--chevron'));
    assert.equal(toggle.title, toggle.querySelector('.sr-only').textContent);
    return toggle.title;
  };
  const [intent, diff] = documentsOf(drawn(made, 'build'));
  assert.deepEqual([intent, diff].map(says), ['Show the whole intent', 'Show the whole specification']);
  showWhole(intent);
  assert.equal(says(intent), 'Show only its opening');
  assert.match(css, /\.document-toggle\[aria-expanded="true"\] \.icon \{ transform: rotate\(180deg\); \}/);
  assert.deepEqual(whole([intent, diff]), [true, false]);
  assert.ok(!intent.querySelector('.document-whole').hasAttribute('inert'));
  intent.querySelector('.document-toggle').click();
  assert.equal(says(intent), 'Show the whole intent');
  assert.deepEqual(whole([intent, diff]), [false, false]);
});

test("an intent or a spec diff that waits on the person is shown whole, whichever station is picked, with its bar at the card's foot", () => {
  const made = delivered();
  waitOn(made, made.blocks.spec, T('11:50'));
  for (const station of [undefined, 'order', 'build']) {
    kept.begin(made.log);
    const [, diff] = documentsOf(view(made, station).shown);
    assert.deepEqual(decidedAtFoot(diff, made.blocks.spec), ['Approve', 'Reject…'], station);
  }
});

test('a document the person shows whole stays whole while the page draws again, until the next station picked', () => {
  const made = delivered();
  showWhole(documentsOf(drawn(made, 'build'))[0]);
  assert.deepEqual(whole(documentsOf(drawn(made, 'build'))), [true, false], 'a change of the Yard Log draws the page again');
  foldDocuments(made.log);
  assert.deepEqual(whole(documentsOf(drawn(made, 'qa'))), [false, false]);
});

test('each pick folds both documents to their openings again, whichever of them the person showed whole, the pick of the station already shown included', () => {
  const made = delivered();
  for (const card of documentsOf(drawn(made, 'build'))) showWhole(card);
  foldDocuments(made.log);
  assert.deepEqual(whole(documentsOf(drawn(made, 'build'))), [false, false]);
});

test('the impact stands apart: each approved node the spec diff changes or removes, each decision it supersedes with its successor, and each it retires', () => {
  const made = delivered();
  const touched = () => view(made).shown.querySelector('.document.spec-diff .touched');
  const said = (node) => touched().querySelector(`[data-key="${node}"]`).textContent;
  assert.equal(touched().querySelector('h3').textContent, 'Impact');
  assert.deepEqual([...touched().querySelectorAll('h4')].map((title) => title.textContent), ['Decisions', 'Other nodes']);
  assert.match(said('n-old'), /^AC-7\s*Books list by title\.$/);
  assert.match(said('n-gone'), /^AC-8\s*removed\s*Books list by author\.$/);
  assert.match(said('d-old'), /^ADR-2\s*superseded\s*Keep shelves on a server\s*Superseded by .*Keep the shelf locally$/);
  assert.match(said('d-ret'), /^ADR-3\s*retired\s*Sync nightly$/);
  made.assembly.specDiff.blastRadius = { changed: [], removed: [], superseded: [], retired: [] };
  assert.equal(touched().querySelector('p').textContent, 'It changes nothing that is already approved.');
});

test('a node the impact holds stands under its Feature and its Requirement, which carry no mark', () => {
  const made = delivered();
  const { feature, requirement } = NODES;
  made.assembly.nodes = [...made.assembly.nodes, { key: 'fg', kind: 'feature_group', label: 'FG-2', name: 'Shelves', parent: null }, { key: 'n-old', kind: 'criterion', label: 'AC-7', name: 'Books list by title.', parent: requirement.key }];
  made.assembly.nodes = made.assembly.nodes.map((node) => (node.key === feature.key ? { ...node, parent: 'fg' } : node));
  made.assembly.specDiff.blastRadius = { changed: [{ key: 'n-old', kind: 'criterion', label: 'AC-7', name: 'Books list by title.' }], removed: [], superseded: [], retired: [] };
  const group = view(made).shown.querySelector('.document.spec-diff .touched-group');
  const heads = [group.querySelector('h4'), group.querySelector('.touched-head')];
  assert.match(heads[0].textContent, /^F-9\s*Keep a shelf\s*Shelves$/, 'the Feature, with what it lies in');
  assert.match(heads[1].textContent, /^RQ-30\s*The shelf keeps what is imported\.$/);
  assert.ok(heads[1].querySelector('.is-context'));
  assert.ok(heads.every((head) => !head.querySelector('.chip')));
  assert.equal(group.querySelector('.touched-part > .node-list > li').dataset.key, 'n-old');
});

test('the parts of the specification are panels, each headed by its title', () => {
  const panels = [...view(delivered()).shown.querySelectorAll('.document.spec-diff .document-whole > .card-panel')];
  assert.deepEqual(panels.map((panel) => panel.querySelector('header > h3, :scope > summary').textContent), ['Scope', 'Impact', '1 earlier version of the specification']);
});

test('a spec diff sent and not decided offers the control to approve or reject it', () => {
  const made = delivered();
  waitOn(made, made.blocks.spec, T('11:50'));
  const diff = view(made).shown.querySelector('.document.spec-diff');
  assert.match(diff.querySelector('.document-state').textContent, /^Waits on your approvalSent at /);
  assert.deepEqual(decidedAtFoot(diff, made.blocks.spec), ['Approve', 'Reject…']);
});

test('the spec diff opens to the words the agent sent it with, the base revision and commit it is compared with, and no count of its changes', () => {
  const made = delivered();
  const body = view(made).shown.querySelector('.document.spec-diff .document-body');
  const opening = [...body.children].filter((part) => !part.matches('.document-whole'));
  assert.deepEqual(
    opening.map((part) => part.className),
    ['prose document-words', 'document-compared', 'document-pin'],
  );
  assert.equal(opening[0].textContent, 'See the diff, with the import.');
  assert.equal(opening[1].textContent, 'Compared with develop at 0123456789.');
  made.blocks.spec.version.body.html = '<h2>The diff</h2><p>See the diff.</p><p>It keeps the import apart.</p>';
  const longer = view(made).shown.querySelector('.document.spec-diff .document-body');
  assert.equal(longer.querySelector('.document-words').textContent, 'The diffSee the diff.', 'only the first part opens it');
  const more = longer.querySelector('.document-words + .document-more');
  assert.equal(more.textContent, 'It keeps the import apart.');
  assert.ok(more.hasAttribute('inert'), 'the rest follows once the whole is shown');
  made.assembly.specDiff.unchanged = true;
  assert.equal(view(made).shown.querySelector('.document.spec-diff .clean').textContent, 'It adds, changes and removes nothing.');
});

test('the card of a spec diff that changes only a file says that it adds, changes and removes no node, with each file that differs, and not that nothing else does', () => {
  const made = delivered();
  const says = (files) => {
    Object.assign(made.assembly.specDiff, { files, counts: [] });
    return view(made).shown.querySelector('.document.spec-diff .document-body > .clean').textContent;
  };
  const [lint, monitoring] = ['spec/lint.yaml', 'spec/berth.yaml'].map((path) => ({ path, change: 'changed' }));
  assert.equal(says([monitoring]), 'It adds, changes and removes no node; spec/berth.yaml differs from the base revision.');
  assert.equal(says([lint, monitoring]), 'It adds, changes and removes no node; spec/lint.yaml and spec/berth.yaml differ from the base revision.');
});

test('the card says nothing of the nodes where its view lists a copy of another document’s Interface that moved, which no count holds', () => {
  const made = delivered();
  const copy = { key: 'l', kind: 'interface', label: 'shelves:IF-1', name: 'Shelf lookup', change: 'changed', pin: { before: 1, after: 2 } };
  for (const version of made.blocks.view.versions) version.body.report.graph.diff = [copy];
  const says = (diff) => {
    Object.assign(made.assembly.specDiff, { counts: [], ...diff });
    return view(made).shown.querySelector('.document.spec-diff .document-body > .clean')?.textContent ?? null;
  };
  assert.equal(says({ files: [{ path: 'spec/lint.yaml', change: 'changed' }], unchanged: false }), null);
  assert.equal(says({ files: [], unchanged: true }), null, 'nor that it changes nothing');
});

test('the spec diff gives the note the agent wrote on its view beneath what it is compared with', () => {
  const made = delivered();
  const note = () => view(made).shown.querySelector('.document.spec-diff .document-compared + .document-note');
  assert.equal(note(), null);
  for (const each of made.blocks.view.versions) each.body.noteHtml = '<p>The criteria are split.</p>';
  assert.equal(note().textContent, 'The criteria are split.');
  assert.ok(!note().closest('.document-whole'), 'in the opening');
});

test('an approved spec diff names the state root and the commit that pin it', () => {
  const made = delivered();
  const pin = view(made).shown.querySelector('.document.spec-diff .document-pin');
  assert.equal(pin.textContent, 'Pinned at the state root f00dfeed0123 and the commit c0ffee0123.');
  made.assembly.specDiff.pinned = false;
  assert.ok(!view(made).shown.querySelector('.document.spec-diff .document-pin'));
});

test('each earlier version of the spec diff is offered with its outcome, and one approved after the first shows the nodes it holds that the first did not', () => {
  const made = delivered();
  const diff = view(made).shown.querySelector('.document.spec-diff');
  assert.match(diff.querySelector('details.earlier-versions li').textContent, /^Version 1, sent .*: Approved by Ada Reader /);
  const grew = diff.querySelector('.spec-growth > li');
  assert.match(grew.textContent, /^Approved again at f00dfeed01, holding 1 node the first did not/);
  assert.equal(grew.querySelector('li .label-slot').textContent, 'AC', 'with the slot for its label');
  assert.match(grew.querySelector('ul').textContent, /An import keeps empty shelves\./);
});

test('a spec diff rejected and sent again as another block stays among the earlier versions, with the reason it was rejected for', () => {
  const made = delivered();
  const { spec } = made.blocks;
  const stage = Object.values(made.stages).find((each) => each.blocks.includes(spec));
  const again = { ...spec, id: 'spec-again', key: 'k-spec-again', outcome: undefined, responses: [] };
  again.version = { ...spec.version, key: 'v-spec-again', number: 1, act: { ...spec.version.act, at: T('12:10'), revision: 40 } };
  again.versions = [again.version];
  const reason = 'The criteria hold more than one outcome.';
  spec.outcome = { ...spec.responses.at(-1), verdict: 'rejected', reason };
  spec.responses = [spec.responses[0], spec.outcome];
  stage.blocks.push(again);
  waitOn(made, again, T('12:10'));
  const earlier = view(made).shown.querySelector('.document.spec-diff details.earlier-versions');
  assert.equal(earlier.querySelector('summary').textContent, '2 earlier versions of the specification');
  const [last, first] = earlier.querySelectorAll('li');
  assert.match(last.textContent, /^Version 2, sent .*: Rejected by Ada Reader /);
  assert.equal(last.querySelector('q').textContent, reason);
  assert.match(first.textContent, /^Version 1, sent .*: Approved by /);
});

test('an earlier version the agent withdrew before the person decided it says so, and one sent again after that does not', () => {
  const made = delivered();
  const { spec } = made.blocks;
  spec.responses = [spec.responses[1]];
  const sent = made.log.sent.find((each) => each.blocks.includes(spec.key));
  const words = () => view(made).shown.querySelector('.document.spec-diff .earlier-versions li').textContent;
  assert.match(words(), /^Version 1, sent .*: not decided$/);
  const answered = sent.changes[1];
  sent.changes[1] = { ...answered, what: 'withdrawn' };
  assert.match(words(), /^Version 1, sent .*: withdrawn by the agent$/);
  made.log.sent.splice(made.log.sent.indexOf(sent) + 1, 0, { ...sent, key: 'sent-again', changes: [{ what: 'sent', act: { ...sent.changes[0].act, revision: 12 } }] });
  assert.match(words(), /: not decided$/);
});

test('a person who acted is the same badge on a gate, in a document, on a decision, on a cycle and on the plan, and plain words in a tip', () => {
  const made = delivered();
  made.assembly.gates = [{ id: 'intent-agreed', station: 'order', state: 'passed', passed: { act: made.blocks.intent.outcome.act } }];
  const [specify, build] = [view(made, 'specify', 'c2').shown, view(made, 'build', 'c5').shown];
  const places = [
    specify.querySelector('.gate-who .actor'),
    specify.querySelector('.document-head > .actor'),
    specify.querySelector('.settled-by .actor'),
    specify.querySelector('.cycle-event > .actor'),
    build.querySelector('.plan-item .actor'),
  ];
  for (const badge of places) assert.equal(badge?.outerHTML, places[0].outerHTML);
  assert.ok(places[0].matches('.actor--person'));
  const tips = [...specify.querySelectorAll('.head-tip')];
  assert.ok(tips.some((tip) => /^Started by \S/.test(tip.textContent)));
  assert.ok(tips.every((tip) => !tip.querySelector('.actor')));
});

test('how a cycle started and ended is told by icons, each giving its words while pointed at and to a reader', () => {
  const made = delivered();
  /** @param {string} station @param {string} cycle */
  const marks = (station, cycle) =>
    [...view(made, station, cycle).shown.querySelectorAll('.cycle-facts > .cycle-event')].map((event) => [...event.querySelectorAll('.cycle-mark')].map((mark) => {
      assert.equal(mark.querySelector('.sr-only').textContent.trim(), mark.title);
      return [mark.querySelector('.icon').getAttribute('class').split('--')[1], mark.title];
    }));
  const [from, to] = [[['returned', 'Sent back from'], ['start', 'Started']], [['returned', 'Sent back to'], ['shipped', 'Ended']]];
  assert.deepEqual(marks('specify', 'c2'), [[['gate', 'Passed the gate'], ['shipped', 'Ended']]]);
  assert.deepEqual(marks('build', 'c3'), [to]);
  assert.deepEqual(marks('build', 'c7')[0], from);
  assert.deepEqual(marks('build', 'c5').at(-1), [['next', 'Went on to'], ['shipped', 'Ended']]);
  assert.equal(view(made, 'build', 'c5').shown.querySelector('.cycle-facts > .cycle-event:last-child > strong').textContent, 'QA');
});

test('a cycle that ended by a gate names the gate, who passed it and when', () => {
  const made = delivered();
  const head = view(made, 'specify', 'c2').shown.querySelector('.cycle-head');
  const facts = head.querySelector('.cycle-facts');
  assert.match(heard(facts), /^Passed the gate spec approved by Ada Reader, Ended /);
  assert.equal(facts.querySelector('strong').textContent, 'spec approved');
  assert.equal(head.querySelector('.cycle-facts time').getAttribute('datetime'), T('11:00'));
});

/**
 * Each figure in `row`: its number, and what it gives while it is pointed at or has the focus, which
 * a reader is given as its description.
 * @param {HTMLElement} row
 */
function figuresIn(row) {
  return [...row.querySelectorAll('.telling')].filter((each) => each.querySelector('.figure')).map((each) => {
    const tip = each.querySelector('[role="tooltip"]');
    assert.ok(each.querySelector(':scope > .icon'), 'a figure follows its icon');
    assert.equal(each.getAttribute('aria-describedby'), tip.id);
    assert.ok(each.tagName === 'BUTTON' || each.getAttribute('tabindex') === '0', 'a figure takes the focus');
    assert.equal(each.querySelector('.sr-only').textContent.trim(), tip.firstElementChild.textContent, 'a reader is given its name');
    return [each.querySelector('.figure').textContent, ...[...tip.children].map((line) => line.textContent)];
  });
}

/** The head of the Assembly `made` holds. */
function headOf(made, context = {}) {
  return /** @type {HTMLElement} */ (assemblyHead(made.log, made.assembly, /** @type {any} */ ({ ...drawing().context, ...context }))[0]);
}

test('beside the title of a station stand the figures of the cycle shown, its people given with the time waiting on them', () => {
  const made = delivered();
  const row = view(made, 'specify', 'c2').shown.querySelector('.station-record-head .cycle-figures');
  assert.deepEqual(figuresIn(row), [
    ['25 min', 'At work'],
    ['5 min', 'Waiting on you', 'People: Ada Reader'],
    ['6', 'Revisions'],
    ['5.8k', 'Tokens', '1.0k input', '4.0k cache read', '300 cache write', '500 output'],
  ]);
  const start = row.querySelector('.cycle-start');
  assert.equal(start.querySelector('[role="tooltip"]').textContent, 'Started by Ada Reader');
  assert.equal(start.querySelector('time').getAttribute('datetime'), made.assembly.cycles[1].started.at);
});

test('the time paused and the revisions are shown only where they are more than zero', () => {
  const made = delivered();
  const cycle = made.assembly.cycles[1];
  const names = () => figuresIn(view(made, 'specify', 'c2').shown.querySelector('.cycle-figures')).map(([, name]) => name);
  Object.assign(cycle, { paused: 0, revisions: 0 });
  assert.deepEqual(names(), ['At work', 'Waiting on you', 'Tokens']);
  Object.assign(cycle, { paused: 60, revisions: 1 });
  assert.deepEqual(names(), ['At work', 'Waiting on you', 'Paused', 'Revisions', 'Tokens']);
});

test("the record of an Assembly's only cycle shows no figures, which its head gives", () => {
  const made = delivered();
  const { assembly } = made;
  assembly.cycles = [{ ...assembly.cycles[0], end: undefined }];
  Object.assign(assembly, { state: 'at work', station: 'order', pauses: [] });
  const { shown } = view(made, 'order', 'c1');
  assert.ok(!shown.querySelector('.cycle-figures, .cycle-head'));
  assert.equal(figuresIn(headOf(made))[0][1], 'At work');
});

test("the Assembly's head gives the sums of its cycles' times and revisions, and its tokens as one number", () => {
  const made = delivered();
  made.assembly.cycles = made.assembly.cycles.slice(0, 3);
  for (const [index, cycle] of made.assembly.cycles.entries()) Object.assign(cycle, { atWork: 60 * (index + 1), waiting: 120, paused: 60 * index, revisions: index });
  assert.deepEqual(figuresIn(headOf(made)), [
    ['6 min', 'At work'],
    ['6 min', 'Waiting on you'],
    ['3 min', 'Paused'],
    ['3', 'Revisions'],
    ['57k', 'Tokens', '9.0k input', '40k cache read', '3.0k cache write', '4.5k output'],
  ]);
  made.log.tokenSums = { counted: false };
  assert.ok(!headOf(made).querySelector('.assembly-tokens'), 'none counted, none shown');
});

test("picking the tokens in the Assembly's head opens its costs at no cycle", () => {
  const opened = [];
  headOf(delivered(), { onCosts: (...at) => opened.push(at) }).querySelector('.assembly-tokens').click();
  assert.deepEqual(opened, [[]]);
});

test('a cycle that ended by a return names the station it went to, who sent it back and why', () => {
  const made = delivered();
  const facts = view(made, 'build', 'c3').shown.querySelector('.cycle-facts');
  assert.match(heard(facts), /^Sent back to Specify by Ada Reader, Ended .* ?The spec misses the import\.$/);
  assert.equal(facts.querySelector('strong').textContent, 'Specify');
});

test("a cycle that a return started names the station it was sent back from and who sent it back, and shows the return's reason in a fold that is open until the person closes it", () => {
  const made = delivered();
  delete made.assembly.returns[1].issues;
  kept.begin(made.log);
  const shown = view(made, 'build', 'c7').shown;
  root().replaceChildren(shown);
  assert.match(heard(shown.querySelector('.cycle-facts')), /^Sent back from QA by Ada Reader, Started /);
  const fold = returnFold(shown);
  assert.equal(fold?.open, true);
  assert.equal(fold.querySelector(':scope > summary').textContent, 'Prompt for the stage');
  assert.equal(fold.querySelector('.return-reason').textContent, 'Fix the failing tests.');
  fold.open = false;
  fold.dispatchEvent(new Event('toggle'));
  kept.begin(made.log);
  assert.equal(returnFold(view(made, 'build', 'c7').shown)?.open, false, 'the page drawn again keeps it closed');
  assert.equal(returnFold(view(made, 'specify', 'c4').shown)?.querySelector('.return-reason').textContent, 'The spec misses the import.');
  const opened = view(made, 'specify', 'c2').shown;
  assert.equal(returnFold(opened), null, 'a cycle its gate started shows no return');
  assert.match(heard(opened.querySelector('.cycle-facts')), /^Passed the gate /);
});

test('each pause of a cycle shows who or what paused it, when and why, and when it resumed, in which session, on which host and model', () => {
  const made = delivered();
  const pause = view(made, 'build', 'c5').shown.querySelector('.cycle-pauses li');
  assert.match(heard(pause), /^Paused by Ada Reader, .*Lunch\. ?Resumed .* ?in session s2resume, Claude Code, claude-opus-5-5$/);
  assert.deepEqual([...pause.querySelectorAll('.icon')].map((mark) => mark.getAttribute('class').split('--')[1]), ['pause', 'person', 'start']);
  assert.deepEqual([...pause.querySelectorAll('time')].map((time) => time.getAttribute('datetime')), [T('12:10'), T('12:15')]);
  made.assembly.pauses[0].cause = 'interruption';
  delete made.assembly.pauses[0].resumed;
  assert.match(heard(view(made, 'build', 'c5').shown.querySelector('.cycle-pauses li')), /^Paused by an interruption, .* ?not resumed yet$/);
});

test('an interruption the merge ended reads as ended with the merge when the Assembly was merged, and as resumed by no one', () => {
  const made = delivered();
  const recorded = { act: made.assembly.merged.act };
  made.assembly.pauses.push({ key: 'idle', cause: 'interruption', paused: recorded, since: T('14:12'), resumed: { ...recorded, model: 'claude-opus-5-5' } });
  const pause = view(made, 'ship', 'c9').shown.querySelector('.cycle-pauses li');
  assert.match(heard(pause), /^Paused by an interruption, .* ?Ended with the merge/);
  assert.doesNotMatch(heard(pause), /Resumed| in session /);
  assert.deepEqual([...pause.querySelectorAll('time')].map((time) => time.getAttribute('datetime')), [T('14:12'), T('14:25')]);
});

test('an interruption the drop ended reads as ended with the drop when the Assembly was dropped, and as resumed by no one', () => {
  const made = delivered();
  const act = { ...made.assembly.merged.act, at: T('14:40') };
  delete made.assembly.merged;
  made.assembly.dropped = { act, reason: 'Not wanted.' };
  made.assembly.pauses.push({ key: 'idle', cause: 'interruption', paused: { act }, since: T('14:12'), resumed: { act, model: 'claude-opus-5-5' } });
  const pause = view(made, 'ship', 'c9').shown.querySelector('.cycle-pauses li');
  assert.match(heard(pause), /^Paused by an interruption, .* ?Ended with the drop/);
  assert.doesNotMatch(heard(pause), /Resumed| in session /);
  assert.deepEqual([...pause.querySelectorAll('time')].map((time) => time.getAttribute('datetime')), [T('14:12'), T('14:40')]);
});

test('each commit of a cycle shows its hash, subject, author, time and the lines it added and removed', () => {
  const made = delivered();
  const commits = view(made, 'build', 'c5').shown.querySelector('.cycle-commits');
  assert.equal(commits.querySelector('summary').textContent, '1 commit');
  const commit = commits.querySelector('li.commit');
  assert.equal(commit.querySelector('code').textContent, '5555555555');
  assert.equal(commit.querySelector('code').getAttribute('title'), '5555555555eeeeee');
  assert.equal(commit.querySelector('.subject').textContent, 'Store the shelf');
  assert.match(commit.textContent, / by Ada Reader /);
  assert.equal(commit.querySelector('.actor--person > .who').textContent, 'Ada Reader');
  assert.equal(commit.querySelector('time').getAttribute('datetime'), T('12:20'));
  assert.equal(commit.querySelector('ins').textContent, '+52');
  assert.equal(commit.querySelector('del').textContent, '−3');
});

test("picking a cycle's tokens opens the Assembly's costs at that cycle", () => {
  const made = delivered();
  const { shown, asked } = view(made, 'build', 'c5');
  shown.querySelector('.cycle-tokens').click();
  assert.deepEqual(asked.costs, ['c5']);
  made.log.tokenSums.cycles = [];
  assert.ok(!view(made, 'build', 'c5').shown.querySelector('.cycle-tokens'), 'none counted, none shown');
});

test('the study counts the reads of code and of the specification, and lists each subagent run and each note', () => {
  const made = delivered();
  const study = view(made, 'specify', 'c2').shown.querySelector('.study');
  assert.equal(study.querySelector('.study-reads').textContent, '5 reads of code · 5 reads of the spec');
  const rows = () => [...view(made, 'specify', 'c2').shown.querySelectorAll('.study-rows > li')].map((row) => row.querySelector('strong, summary').textContent);
  assert.deepEqual(rows(), ['Explore', 'The import format matters'], 'in the order they began');
  made.blocks.why.version.act.at = T('10:35');
  assert.deepEqual(rows(), ['The import format matters', 'Explore']);
  for (const stage of made.log.consultationSums.stages) stage.counts.codeReads = 0;
  assert.equal(view(made, 'specify', 'c2').shown.querySelector('.study-reads').textContent, '5 reads of the spec', 'no count of zero');
});

test('a study with no reads, no subagent run and no note is left out', () => {
  const made = delivered();
  made.log.activity = [];
  made.log.consultationSums = { stages: [] };
  for (const stage of Object.values(made.stages)) stage.blocks = stage.blocks.filter((block) => block.kind !== 'note');
  assert.ok(!view(made, 'specify', 'c2').shown.querySelector('.study'));
});

test('the station’s blocks stand in one column across the record, with no list of stages, each stage after its title, status and owner where the record holds more than one', () => {
  const made = delivered();
  const lone = view(made, 'specify', 'c2').shown.querySelector('.station-record');
  assert.ok(lone.querySelector(':scope > .station-column'), 'one column');
  assert.ok(!lone.querySelector('.timeline, .stage-list, .stage-pane'), 'no list of stages beside it');
  assert.ok(!lone.querySelector('.column-stage-head'), 'a lone stage takes no head of its own');
  const again = { ...made.stages.specify, id: 'specify-again', key: 'k-specify-again', version: { ...made.stages.specify.version, body: { ...made.stages.specify.version.body, title: 'Specify again', status: 'planned' } }, blocks: [] };
  made.log.stages.splice(2, 0, again);
  prefs.set('order', 'oldest');
  const heads = [...view(made, 'specify', 'c2').shown.querySelectorAll('.station-column .column-stage-head')];
  assert.deepEqual(heads.map((head) => head.querySelector('.column-stage-title').textContent), ['Specify', 'Specify again']);
  assert.match(heads[1].querySelector('.pane-kicker').textContent, /^Planned/);
  assert.match(heads[0].querySelector('.pane-kicker .owner').textContent, /main agent/);
});

test('the study follows the station’s blocks, headed by its name in small monospace capitals with its counts of reads beside it', () => {
  const made = delivered();
  const record = view(made, 'specify', 'c2').shown.querySelector('.station-record');
  assert.ok(record.querySelector(':scope > .station-column + .study'), 'beneath the blocks');
  const head = record.querySelector('.study > .study-head');
  assert.deepEqual([...head.children].map((each) => each.className), ['study-label', 'study-reads']);
  assert.equal(head.querySelector('.study-label').textContent, 'Study');
  assert.match(css, /\.study-label \{ font-family: var\(--mono\); font-size: 11px;[^}]*text-transform: uppercase;/);
});

test('each subagent run of the study gives its type and at its right how long it ran, or a spinner while it runs, with its agent, its host and when it started on hover', () => {
  const made = delivered();
  const run = () => view(made, 'specify', 'c2').shown.querySelector('.study-rows > .study-run');
  const row = run();
  assert.ok(row.querySelector(':scope > .icon--search'), 'after a magnifier');
  assert.equal(row.querySelector('.run-what strong').textContent, 'Explore');
  assert.match(row.querySelector('.run-what').title, /^Subagent a1 in Claude Code, started .*\d/);
  assert.ok(row.querySelector('.run-what .sr-only').textContent.includes(row.querySelector('.run-what').title), 'and to a reader');
  assert.equal(row.querySelector('.run-what + .run-length').textContent, '3 min');
  delete made.log.activity[0].subagents[0].ended;
  const still = () => [run().querySelector('.run-length').title, run().querySelector('.run-length').classList.contains('is-turning'), Boolean(run().querySelector('.run-length > .icon--working'))];
  assert.deepEqual(still(), ['Runs still', true, true]);
  made.log.activity[0].stopped = true;
  assert.deepEqual(still(), ['No end recorded', false, true], 'its session stopped');
  assert.match(css, /\.study-rows > li \{[^}]*grid-template-columns: var\(--record-edge\) minmax\(0, 1fr\) auto;/, 'on one line');
});

test('each note of the study is folded to its title until the person opens it, and opened shows its Markdown, its tone and who wrote it, its version and when', () => {
  const made = delivered();
  made.blocks.why.version.body.tone = 'warning';
  const note = view(made, 'specify', 'c2').shown.querySelector(`.study-rows > li > .icon--pencil + details.note-fold#block-${made.blocks.why.id}`);
  assert.ok(note, 'after a pencil');
  assert.equal(note.open, false);
  assert.equal(note.querySelector('summary .note-title').textContent, 'The import format matters');
  assert.equal(note.querySelector('summary .tone-word').textContent, 'warning');
  assert.match(css, /\.note-fold:not\(\[open\]\) > summary \.tone-word \{ display: none; \}/, 'its tone only once opened');
  assert.equal(note.querySelector('.note-body .prose').textContent, 'Readers move shelves.');
  const meta = note.querySelector('.note-body .block-meta');
  assert.match(meta.textContent, /version 1/);
  assert.equal(meta.querySelector('time').getAttribute('datetime'), T('10:45'));
});

test('a note drawn in the study is not drawn again among the station’s blocks', () => {
  const made = delivered();
  const shown = view(made, 'specify', 'c2').shown;
  assert.equal(shown.querySelectorAll(`[data-key="${made.blocks.why.key}"]`).length, 1);
  assert.ok(shown.querySelector(`.study [data-key="${made.blocks.why.key}"]`));
  assert.ok(!shown.querySelector(`.station-column [data-key="${made.blocks.why.key}"]`));
});

test('the record shows only the blocks of its station written or decided in the cycle picked', () => {
  const made = delivered();
  const keys = (shown) => [...shown.querySelectorAll('.station-record .yard-log [data-key]')].map((card) => card.dataset.key);
  const second = keys(view(made, 'specify', 'c4').shown);
  assert.ok(!second.includes(made.blocks.view.key), 'the view the spec diff shows above');
  assert.ok(!second.includes(made.blocks.spec.key), 'the spec diff is decided above the record');
  assert.ok(!second.includes(made.blocks.storage.key), 'the question of the first cycle');
  const first = keys(view(made, 'specify', 'c2').shown);
  assert.ok(first.includes(made.blocks.storage.key));
});

test('a view of the specification’s change stands in the record only until the spec diff shows it', () => {
  const made = delivered();
  const held = () => Boolean(view(made, 'specify', 'c4').shown.querySelector(`.station-column [data-key="${made.blocks.view.key}"]`));
  assert.equal(held(), false);
  delete made.assembly.specDiff;
  assert.equal(held(), true, 'not sent yet');
});

test('what was written in spec mode stands in the record as any other block, with no band', () => {
  const made = delivered();
  const { format } = made.blocks;
  const by = format.version.act.by;
  const spec = [{ started: T('10:30'), ended: T('11:00') }];
  made.log.activity = [{ ...made.log.activity[0], session: by.session, host: by.host, spec }];
  const { shown } = view(made, 'specify', 'c2');
  assert.ok(shown.querySelector(`.station-column .blocks > [data-key="${format.key}"]`));
  assert.ok(!shown.querySelector('.mode-band'));
});

test("the record of a station not reached says so, and shows the blocks already written in the station's stages", () => {
  const made = atQa();
  const record = view(made, 'ship').shown.querySelector('.station-record');
  assert.equal(record.querySelector('.unreached').textContent, 'Not reached yet.');
  assert.ok(record.querySelector(`.station-column [data-key="${made.blocks.pushing.key}"]`), 'the delivery step QA wrote');
  assert.ok(record.querySelector('.ship-request'), 'and the ship request');
  assert.ok(!record.querySelector('.cycle-head, .cycle-picker'), 'no cycle of a station that had none');
  made.stages.shipping.blocks = [];
  const empty = view(made, 'ship').shown.querySelector('.station-record');
  assert.ok(empty.querySelector('.unreached'));
  assert.ok(!empty.querySelector('.ship-request, .station-column, .study'), 'nothing more where nothing is written');
});

test("a station's first cycle shows the blocks written in the station's stages before it began, and a later one does not", () => {
  const made = delivered();
  const held = (shown, block) => Boolean(shown.querySelector(`.station-column [data-key="${block.key}"]`));
  const { pushing } = atQa().blocks;
  made.stages.shipping.blocks.push(pushing);
  assert.ok(held(view(made, 'ship', 'c9').shown, pushing), 'a delivery step written at QA');
  made.assembly.cycles.push({ ...made.assembly.cycles.at(-1), key: 'c10', started: { ...made.assembly.cycles.at(-1).started, at: T('14:40') } });
  assert.ok(held(view(made, 'ship', 'c9').shown, pushing));
  assert.ok(!held(view(made, 'ship', 'c10').shown, pushing));
});

test('an answered question is the decision it became, after its title who decided it and when, and a fold headed by its prompt and its answer with the rest', () => {
  const made = delivered();
  const card = view(made, 'specify', 'c2').shown.querySelector(`article[data-key="${made.blocks.storage.key}"]`);
  assert.deepEqual([...card.children].map((part) => part.classList[0]), ['decision-line', 'fold'], 'and nothing more in view');
  assert.deepEqual([...card.firstElementChild.children].map((part) => part.classList[0]).slice(0, 3), ['decision-number', 'title-row', 'consequence']);
  assert.deepEqual([...card.querySelector('.title-row').children].map((part) => part.className), ['decision-title', 'settled-by']);
  assert.equal(card.querySelector('.decision-title').textContent, 'Keep the shelf locally');
  const line = card.querySelector('.settled-by');
  const { prompt } = made.blocks.storage.version.body;
  assert.equal(line.querySelector('.who').textContent, 'Ada Reader');
  assert.equal(line.querySelector('.byline').title, 'Decided by Ada Reader');
  assert.ok(line.querySelector('.byline .actor--person > .icon--person'));
  assert.equal(line.lastElementChild.getAttribute('datetime'), T('10:40'));
  assert.match(line.lastElementChild.title, /^Answered by Ada Reader (on the page|in the terminal)$/, 'the channel is given on hover');
  const fold = card.querySelector(':scope > .fold');
  assert.equal(fold.querySelector('summary > .answer-prompt').textContent, prompt);
  assert.ok(fold.querySelector('summary > .answer-text > .icon--check'));
  assert.equal(fold.querySelector('summary > .answer-text').textContent, 'Answer: Locally');
  assert.equal(fold.open, false);
  assert.deepEqual([...fold.querySelectorAll('.option-label')].map((label) => label.textContent), made.blocks.storage.version.body.options.map((option) => option.label), 'its options');
  assert.equal(fold.querySelector('.assembly-marks').textContent, 'Asked at Specify; for architect');
  assert.ok(fold.querySelector('.block-meta'), 'who wrote it');
});

test('an answered question that became no decision is titled by its prompt, which its fold does not repeat', () => {
  const made = delivered();
  for (const stage of Object.values(made.stages)) stage.blocks = stage.blocks.filter((block) => block.version.body.question !== made.blocks.storage.key);
  const card = view(made, 'specify', 'c2').shown.querySelector(`article[data-key="${made.blocks.storage.key}"]`);
  assert.equal(card.querySelector('.title-row > .prompt').textContent, made.blocks.storage.version.body.prompt);
  assert.ok(!card.querySelector('.answer-prompt, .replaced'));
  assert.equal(card.querySelector('.settled-by > .byline').title, 'Answered by Ada Reader');
  assert.equal(card.querySelector('.fold > summary').textContent, 'Answer: Locally');
});

test('an answered question whose decision was written again for another question is titled by the decision it had, and leads to the one that replaced it', () => {
  const made = delivered();
  const { local, storage, asked } = made.blocks;
  const [first] = local.versions;
  const next = { ...first, key: 'v-replaced', number: 2, body: { ...first.body, title: 'Keep the shelf on a server', question: asked.key } };
  Object.assign(local, { version: next, versions: [first, next], number: 1 });
  const drawn = view(made, 'specify', 'c2');
  const card = drawn.shown.querySelector(`article[data-key="${storage.key}"]`);
  const title = card.querySelector('.title-row > .replaced');
  assert.equal(title.querySelector('.decision-title').textContent, 'Keep the shelf locally');
  assert.equal(card.querySelector('.answer-prompt').textContent, storage.version.body.prompt);
  const lead = title.querySelector('button');
  assert.deepEqual([lead.textContent, lead.title], ['Replaced by D1', 'Replaced by D1: Keep the shelf on a server']);
  assert.ok(lead.querySelector('.icon--replaced + .sr-only'), 'by an icon that keeps its words');
  assert.match(css, /\.replaced \.decision-title \{[^}]*text-decoration: line-through;/, 'struck through');
  lead.click();
  assert.deepEqual(drawn.asked.blocks, [local.key]);
  next.body.question = undefined;
  const unnamed = view(made, 'specify', 'c2').shown.querySelector(`article[data-key="${storage.key}"]`);
  assert.ok(!unnamed.querySelector('.replaced'), 'a decision that settles no other question replaced none');
});

test('an open question is answered where it is asked, with one control that sends every answer of its submission', async () => {
  const made = delivered();
  const asked = made.blocks.asked;
  made.log.submissions = [open([asked], T('12:24'))];
  const at = root();
  at.append(view(made, 'build', 'c5').shown);
  const card = at.querySelector(`article[data-key="${asked.key}"]`);
  assert.ok(!card.querySelector('.assembly-marks, .block-meta'), 'it asks, and says neither where it was asked nor who wrote it');
  assert.ok(card.querySelector(':scope > .question-card fieldset.question-form[data-here]'), 'answered where it is asked');
  const send = /** @type {HTMLButtonElement} */ (at.querySelector(`article[data-key="${asked.key}"] + .send-block .send-row > button.primary`));
  assert.equal(send.disabled, true);
  /** @type {HTMLElement} */ (card.querySelector(`#here-answer-${asked.id}-0`)).click();
  assert.equal(send.disabled, false);
  const fetched = globalThis.fetch;
  /** @type {any[]} */
  const posted = [];
  globalThis.fetch = async (path, init) => {
    posted.push({ path, body: JSON.parse(String(init?.body ?? 'null')) });
    return new Response(JSON.stringify({ outcome: 'answered', errors: [] }), { status: 200 });
  };
  try {
    send.click();
    await new Promise((done) => setTimeout(done, 0));
  } finally {
    globalThis.fetch = fetched;
  }
  assert.deepEqual(posted.map((each) => each.body.answers), [[{ block: asked.key, labels: ['Yes'] }]]);
  // A submission that also waits on a block the record does not hold is answered in the panel.
  made.log.submissions = [open([asked, made.blocks.why], T('12:24'))];
  const elsewhere = view(made, 'build', 'c5');
  const waiting = elsewhere.shown.querySelector(`article[data-key="${asked.key}"]`);
  assert.ok(!waiting.querySelector('.question-form'));
  [...waiting.querySelectorAll('.waits button')].find((button) => button.textContent === 'Answer it').click();
  assert.deepEqual(elsewhere.asked.waiting, [asked.key]);
});

test('each open question that waits on the person is answered in the station’s record in the form the panel gives it, its submission’s questions followed by the control that sends them', () => {
  const made = delivered();
  const asked = made.blocks.asked;
  const other = { ...made.blocks.importing, kind: 'question', key: 'k-color', id: 'color', version: { ...asked.version, key: 'v-color', body: { ...asked.version.body, prompt: 'Which color?', header: 'Color' } } };
  made.stages.build.blocks.push(other);
  made.log.submissions = [open([asked, other], T('12:24'))];
  const column = view(made, 'build', 'c5').shown.querySelector('.station-column');
  const forms = [...column.querySelectorAll('article.block--question.is-answered-here')];
  assert.deepEqual(forms.map((each) => each.dataset.key), [asked.key, other.key]);
  const panel = submissionPanel(made.log.submissions[0].open[0], [asked, other], { tree: '', branch: '', refresh() {}, notify() {} });
  const shape = (/** @type {Element} */ form) => [...form.querySelectorAll('.question-head > *, .option-card, .own-words')].map((each) => each.className);
  assert.deepEqual(shape(forms[0].querySelector('.question-card')), shape(panel.querySelector('.question-card')), 'the form the panel gives it');
  const rows = [...column.querySelectorAll('.send-block')];
  assert.equal(rows.length, 1, 'one control for the submission');
  assert.equal(rows[0].previousElementSibling, forms[1], 'after the last of its questions');
});

test('opening an Assembly leaves the panel closed with the focus in the record, and no later submission opens it, whichever station holds what it waits on', () => {
  const made = delivered();
  const asked = made.blocks.asked;
  made.log.submissions = [open([asked], T('12:24'))];
  const at = root();
  at.append(view(made, 'build', 'c5').shown);
  const dialog = () => /** @type {any} */ (document.querySelector('dialog.modal[data-modal="waiting"]'));
  const where = { tree: '/work/shelf', branch: 'feat/shelf', refresh() {}, notify() {} };
  waitingModal(made.log, where);
  assert.ok(!dialog()?.open, 'the record answers it in place');
  assert.equal(document.activeElement?.closest('.question-form[data-here]')?.dataset.key, asked.key);
  // A submission sent later that the record answers in place leaves the panel closed.
  const other = { ...made.blocks.importing, kind: 'question', key: 'k-color', id: 'color', version: { ...asked.version, key: 'v-color', body: { ...asked.version.body, prompt: 'Which color?', header: 'Color' } } };
  made.stages.build.blocks.push(other);
  made.log.submissions.push(open([other], T('12:28')));
  at.replaceChildren(view(made, 'build', 'c5').shown);
  waitingModal(made.log, where);
  assert.ok(!dialog()?.open, 'the record answers the later one in place too');
  // A submission sent later that waits on a block of another station leaves it closed as well:
  // the record answers it at that station.
  delete made.blocks.storage.answer;
  waitOn(made, made.blocks.storage, T('12:30'));
  made.log.submissions.unshift(open([asked], T('12:24')));
  at.replaceChildren(view(made, 'build', 'c5').shown);
  waitingModal(made.log, where);
  assert.ok(!dialog()?.open, 'no panel for what another station holds');
});

test('what the person chooses or types in the station’s record or in the panel is shown in the other at once', () => {
  const made = delivered();
  const asked = made.blocks.asked;
  made.log.submissions = [open([asked], T('12:24'))];
  const at = root();
  begin('panel');
  const panel = submissionPanel({ ...made.log.submissions[0].open[0], agent: made.log.submissions[0].agent }, [asked], { tree: '', branch: '', refresh() {}, notify() {} });
  at.append(view(made, 'build', 'c5').shown, panel);
  const record = at.querySelector('.station-column');
  /** @type {HTMLElement} */ (record.querySelector(`#here-answer-${asked.id}-0`)).click();
  assert.equal(/** @type {HTMLInputElement} */ (panel.querySelector(`#answer-${asked.id}-0`)).checked, true, 'chosen in the record, shown in the panel');
  assert.equal(panel.querySelector('.question-state').textContent, 'Chosen');
  assert.equal(panel.querySelector('.send-count').textContent, '1 of 1 answered · You can also answer in the chat.');
  const words = /** @type {HTMLTextAreaElement} */ (panel.querySelector(`#words-${asked.id}`));
  words.value = 'Only for imports';
  words.dispatchEvent(new Event('input', { bubbles: true }));
  assert.equal(/** @type {HTMLTextAreaElement} */ (record.querySelector(`#here-words-${asked.id}`)).value, 'Only for imports', 'typed in the panel, shown in the record');
  assert.ok(record.querySelector(`#here-words-${asked.id}`).classList.contains('is-chosen'));
  assert.equal(/** @type {HTMLInputElement} */ (record.querySelector(`#here-answer-${asked.id}-0`)).checked, false, 'own words take the place of the option chosen');
});

test('a decision lists the spec nodes it bears on, a row for each after its label or a slot that holds its kind’s prefix, and names who took it where another gave the answer it is drawn with', () => {
  const made = delivered();
  const { local, format } = made.blocks;
  const shown = view(made, 'specify', 'c2').shown;
  // A decision that settles a question is drawn in the question's card.
  const marks = shown.querySelector(`.decision-line[data-key="${local.key}"] .assembly-marks`);
  const rows = (at) => [...at.querySelectorAll('ul.bears-on[aria-label="Bears on"] > li')].map((row) => [row.querySelector('.label').textContent, row.textContent.trim()]);
  assert.deepEqual(rows(marks), [['F-9', 'F-9 Keep a shelf']]);
  local.version.body.takenBy = { name: 'Grace Writer' };
  const other = view(made, 'specify', 'c2').shown.querySelector(`.decision-line[data-key="${local.key}"] .settled-by`);
  assert.equal(other.querySelector('.who').textContent, 'Grace Writer', 'another than who answered');
  assert.match(other.querySelector('time').title, /^Answered by Ada Reader /);
  const unlabeled = shown.querySelector(`article[data-key="${format.key}"] .bears-on > li .label`);
  assert.ok(unlabeled.classList.contains('label--ac'), 'the square of its kind');
  assert.equal(unlabeled.querySelector('.label-slot[aria-hidden="true"]').textContent, 'AC');
  assert.equal(unlabeled.querySelector('.sr-only').textContent, 'Criterion, no label yet');
  assert.equal(unlabeled.parentElement.textContent.replace(unlabeled.textContent, '').trim(), 'An import keeps empty shelves.');
  assert.ok(!marks.querySelector('.label-slot'), 'a label takes the place of its slot');
});

test('a decision that settles no question is drawn as one that does, who decided it and when after its title, with the rest on hover', () => {
  const made = delivered();
  const { format } = made.blocks;
  const card = () => view(made, 'specify', 'c2').shown.querySelector(`article[data-key="${format.key}"]`);
  assert.deepEqual([...card().children].map((part) => part.classList[0]), ['decision-line']);
  assert.ok(card().classList.contains('is-settled'));
  const by = card().querySelector('.title-row > .settled-by > .byline');
  assert.ok(by.querySelector('.actor--subagent > .subagent-mark'));
  assert.equal(by.querySelector('.who').textContent, 'Plan');
  assert.equal(by.title, 'Decided by the Plan subagent in Claude Code on claude-opus-5-5');
  assert.equal(by.querySelector('.sr-only').textContent, by.title, 'and to a reader');
  const time = card().querySelector('.settled-by > time');
  assert.equal(time.getAttribute('datetime'), format.version.act.at);
  assert.match(time.title, /^Version 1, written by /);
  format.version.body.takenBy = { host: 'claude-code', model: 'claude-opus-5-5' };
  assert.ok(card().querySelector('.byline .actor--agent > .icon--agent'));
  assert.deepEqual([card().querySelector('.who').textContent, card().querySelector('.byline').title], ['agent', 'Decided by the main agent in Claude Code on claude-opus-5-5']);
  format.version.body.takenBy = { name: 'Grace Writer' };
  assert.ok(card().querySelector('.byline .actor--person > .icon--person'), 'a person, where one took it');
  format.versions = [format.version, { ...format.version, key: 'v-again', number: 2 }];
  format.version = format.versions[1];
  assert.equal(card().querySelector(':scope > .versions > summary').textContent, '1 earlier version');
});

test('each version of a block sent for approval shows who approved or rejected it, when, and a rejection’s reason', () => {
  const made = delivered();
  // An approval that serves no gate is drawn in its station's record; the intent's versions are
  // offered after it above the record.
  delete made.blocks.intent.version.body.gate;
  const card = view(made, 'order', 'c1').shown.querySelector(`article[data-key="${made.blocks.intent.key}"]`);
  const verdict = card.querySelector('.versions .version-verdict');
  assert.match(verdict.textContent, /^Rejected by Ada Reader .*: Say who shares it\.$/);
  assert.equal(verdict.querySelector('time').getAttribute('datetime'), T('10:10'));
});

test("Build's record works from the pinned spec diff and shows its plan, and its tasks how many are done of the plan's", () => {
  const made = delivered();
  const build = view(made, 'build', 'c5').shown.querySelector('.build-record');
  assert.equal(build.querySelector('.works-from').textContent, 'Works from the specification pinned at the state root f00dfeed0123 and the commit c0ffee0123.');
  const plan = build.querySelector('.task-list > .build-plan');
  assert.equal(plan, build.querySelector('.task-list').firstElementChild, 'the plan heads the list');
  assert.match(plan.querySelector('summary').textContent, /^The planAda ReaderApproved/);
  assert.equal(plan.querySelector('details').open, false, 'folded to its name');
  assert.equal(plan.querySelector('h3').textContent, 'Build the shelf');
  assert.equal(build.querySelector('.build-tasks .strip-count').textContent, '1 of 2 done', 'a dropped task is not counted');
  assert.ok(!build.closest('.station-record').querySelector(`.station-column [data-key="${made.blocks.plan.key}"]`), 'the plan is drawn once');
});

/** The rows of Build's tasks, drawn in `cycle`, the cycle c5 unless another is given. */
function taskRows(made, cycle = 'c5') {
  return [...view(made, 'build', cycle).shown.querySelectorAll('.task-list > .task-item[data-kind="task"]')];
}

test('each task shows its state, the agent that worked on it, the spec nodes it serves, the commit that completed it and its tokens', () => {
  const made = delivered();
  const rows = taskRows(made);
  assert.deepEqual(rows.map((row) => [row.classList.contains('state--done'), row.querySelector('.row-title').textContent]), [
    [true, 'Store the shelf'],
    [false, 'Import a shelf'],
    [false, 'Sync shelves'],
  ]);
  assert.equal(rows[0].querySelector('.row-meta').textContent, '15 min', 'how long it was worked on');
  assert.equal(rows[0].querySelector('.task-agent .who').textContent, 'main agent');
  assert.equal(rows[0].querySelector('.task-agent').title, 'Agent: claude-code / s1 / main', 'its whole identity on hover');
  assert.deepEqual([...rows[0].querySelectorAll('.task-nodes > li > .node-link')].map((node) => node.textContent.trim()), ['F-9 Keep a shelf', 'ACCriterion, no label yet An import keeps empty shelves.']);
  assert.equal(rows[0].querySelector('.task-commit code').textContent, '1111111111');
  assert.match(rows[0].querySelector('.task-commit').title, /^Commit: 1111111111/);
  assert.match(rows[0].querySelector('.task-tokens').textContent, /^Tokens 7\.2k/);
  assert.ok(!view(made, 'build', 'c5').shown.querySelector('.station-column article[data-kind="task"]'), 'each task is drawn once, in the list');
});

test('an opened task gives what it does, the nodes it serves, its facts and its steps each as a part of its own', () => {
  const made = delivered();
  const body = taskRows(made)[0].querySelector('.task-body');
  assert.deepEqual([...body.children].map((part) => part.classList[0]), ['task-about', 'task-facts']);
  const serves = body.querySelector('.task-about > .task-serves');
  assert.equal(serves.previousElementSibling, body.querySelector('.task-detail'));
  assert.deepEqual([...serves.querySelectorAll('.strip-head > span')].map((part) => part.textContent), ['Serves', '2 nodes']);
  made.log.taskSteps = [{ task: made.blocks.store.key, tokens: { input: 1 }, total: 1, seconds: 60, requests: 1, work: [], steps: [{ kind: 'study', host: 'claude-code', session: 's1', started: T('12:05'), ended: T('12:06'), tools: [], programs: [], tokens: { input: 1 }, total: 1, seconds: 60, requests: 1 }] }];
  const last = taskRows(made)[0].querySelector('.task-body').lastElementChild;
  assert.ok(last.matches('.task-took'));
  assert.equal(last.querySelector('.strip-label').textContent, 'Steps');
  assert.ok(last.querySelector('.task-steps'));
  assert.match(css, /\.task-body \{ grid-template-columns: minmax\(0, 1fr\) 176px;/);
  assert.match(css, /\.task-took \{ grid-column: 1 \/ -1;/);
  assert.match(css, /@media \(max-width: 860px\) \{\n  \.task-body \{ grid-template-columns: minmax\(0, 1fr\);[^}]*\}\n  \.task-facts \{ order: -1;/);
});

test('each fact of a task stands on a line of its own after an icon, and gives its name while pointed at and to a reader', () => {
  const made = delivered();
  const facts = [...taskRows(made)[0].querySelectorAll('.task-facts > li')];
  assert.deepEqual(facts.map((fact) => [fact.querySelector('.icon').getAttribute('class').split('--')[1], fact.querySelector('.sr-only').textContent.trim()]), [
    ['agent', 'Agent'], ['start', 'Started'], ['shipped', 'Ended'], ['commit', 'Commit'], ['tokens', 'Tokens'],
  ]);
  for (const fact of facts) assert.ok(fact.title.startsWith(fact.querySelector('.sr-only').textContent.trim()), fact.title);
  const { executions } = made.blocks.store;
  assert.deepEqual(facts.slice(1, 3).map((fact) => fact.querySelector('time').getAttribute('datetime')), [executions[0].started, executions.at(-1).ended]);
  const active = [...taskRows(made)[1].querySelectorAll('.task-facts > li')].map((fact) => fact.classList[1]);
  assert.ok(!active.includes('task-ended') && !active.includes('task-commit'), 'nothing of an end not reached');
});

test('the tokens of a task are one number, and give each of the four counts while pointed at and to a reader', () => {
  const tokens = taskRows(delivered())[0].querySelector('.task-tokens');
  const words = '1.2k input, 5.0k cache read, 400 cache write, 600 output';
  assert.equal(tokens.title, `Tokens: ${words}`);
  assert.equal(tokens.textContent, `Tokens 7.2k: ${words}`);
});

test('a task is folded to its title unless it is active', () => {
  const made = delivered();
  const open = () => taskRows(made)[1].querySelector('details').open;
  for (const [state, stands] of [['open', false], ['active', true], ['done', false], ['dropped', false]]) {
    kept.reset();
    made.blocks.importing.version.body.state = state;
    assert.equal(open(), stands, state);
  }
});

test('the agent that worked on a task is its assignee, or where it has none the agent that made it active', () => {
  const made = delivered();
  const { importing } = made.blocks;
  const agent = () => taskRows(made)[1].querySelector('.task-agent');
  const name = () => agent().querySelector('.who').textContent;
  importing.version.body.state = 'done';
  importing.executions = [{ started: T('12:10'), ended: T('12:12'), by: MAIN }, { started: T('12:21'), ended: T('12:25'), by: EXPLORE }];
  assert.equal(name(), 'Explore a1', 'the last that made it active, though the main agent wrote its last version');
  assert.equal(agent().title, 'Agent: claude-code / s1 / a1 (Explore)');
  importing.version.body.assignee = MAIN;
  assert.equal(name(), 'main agent');
  delete importing.version.body.assignee;
  importing.executions = [];
  assert.equal(name(), 'main agent', 'a task done that was never active is the work of the agent that says so');
});

test('a task with no assignee that no agent has started says that no agent works on it yet', () => {
  const made = delivered();
  made.blocks.importing.executions = [];
  const agent = taskRows(made)[1].querySelector('.task-agent');
  assert.equal(agent.textContent, 'Agent no agent yet');
  assert.equal(agent.title, 'Agent');
});

test('a task that ended with no counted request says that no tokens were counted, and one that has not that none were counted yet', () => {
  const made = delivered();
  const tokens = () => taskRows(made)[1].querySelector('.task-tokens').textContent.replace('Tokens ', '');
  for (const [state, words] of [['open', 'no tokens counted yet'], ['active', 'no tokens counted yet'], ['done', 'no tokens counted'], ['dropped', 'no tokens counted']]) {
    made.blocks.importing.version.body.state = state;
    assert.equal(tokens(), words, state);
  }
});

test('a dropped task shows the reason it was dropped, and no task that was not dropped shows one', () => {
  const made = delivered();
  made.blocks.sync.version.body.reason = 'The library keeps shelves in step.';
  made.blocks.store.version.body.reason = 'Left from before it was taken up again.';
  const rows = taskRows(made);
  assert.equal(rows[2].querySelector('.task-dropped').textContent, 'Dropped: The library keeps shelves in step.');
  assert.equal(rows.filter((row) => row.querySelector('.task-dropped')).length, 1);
  delete made.blocks.sync.version.body.reason;
  assert.ok(!taskRows(made)[2].querySelector('.task-dropped'), 'one dropped before a reason was asked for shows none');
});

test('a task paused by a question shows the question it waits on', () => {
  const made = delivered();
  assert.ok(!view(made, 'build', 'c5').shown.querySelector('.task-waits'), 'no question waits');
  made.log.submissions = [open([made.blocks.asked], T('12:24'))];
  const rows = taskRows(made);
  assert.equal(rows[1].querySelector('.task-waits').textContent, 'Waits on the question CSV header');
  assert.equal(rows[1].querySelector('.row-meta').textContent, 'Waits on you');
  assert.ok(!rows[0].querySelector('.task-waits'), 'a done task waits on nothing');
});

/** The keys of the tasks Build's record lists in `cycle`. */
function listedIn(made, cycle) {
  return taskRows(made, cycle).map((row) => row.dataset.key);
}

/** The list of Build's tasks, drawn in `cycle`. */
function tasksIn(made, cycle) {
  return view(made, 'build', cycle).shown.querySelector('.build-tasks');
}

test('where Build has had more than one cycle, its record lists only the tasks that stand in the cycle shown, and counts only those', () => {
  const made = delivered();
  const { store, importing, sync } = made.blocks;
  importing.version.body.state = 'done';
  importing.executions.push({ started: T('13:15'), ended: T('13:25'), by: MAIN });
  const count = (cycle) => tasksIn(made, cycle).querySelector('.strip-count').textContent;
  assert.deepEqual(listedIn(made, 'c5'), [store.key, sync.key]);
  assert.equal(count('c5'), '1 of 1 done', 'the task taken up again in the next cycle is not counted, nor the dropped one');
  assert.deepEqual(listedIn(made, 'c7'), [importing.key]);
  assert.equal(count('c7'), '1 of 1 done');
});

/** Has the latest version of `task` record the cycle `cycle`, as Yard Log records it from `yardlog/4`. */
function recorded(task, cycle) {
  task.version = { ...task.version, cycle };
  task.versions = [...(task.versions ?? []).slice(0, -1), task.version];
}

/** Has Yard Log write `task` again as it stands at `hhmm`, its new version recording `cycle`. */
function rerecorded(task, cycle, hhmm) {
  task.version = { ...task.version, key: `${task.key}-${cycle}`, act: { ...task.version.act, at: T(hhmm) }, cycle };
  task.versions = [...(task.versions ?? []), task.version];
}

test('a task stands in the cycle of Build that its latest version records', () => {
  const made = delivered();
  const { store, importing } = made.blocks;
  recorded(store, 'c7');
  recorded(importing, 'c5');
  importing.executions.push({ started: T('13:15'), ended: T('13:20'), by: MAIN });
  assert.deepEqual(listedIn(made, 'c7'), [store.key], 'though it was worked on in c5');
  assert.ok(listedIn(made, 'c5').includes(importing.key), 'though its last execution began in c7');
});

test('a task stands in the cycle of Build that its latest version records, though another cycle of Build started at the same time', () => {
  const made = delivered();
  const cycle = (key) => made.assembly.cycles.find((each) => each.key === key);
  cycle('c7').started = { ...cycle('c7').started, at: cycle('c5').started.at };
  const { store } = made.blocks;
  recorded(store, 'c7');
  assert.ok(listedIn(made, 'c7').includes(store.key), 'by the key it records');
  assert.ok(!listedIn(made, 'c5').includes(store.key));
});

test("a task whose latest version records a cycle of another station stands in Build's next cycle after it, or in Build's last where none followed", () => {
  const made = delivered();
  const { store } = made.blocks;
  for (const [cycle, build] of [['c2', 'c3'], ['c4', 'c5'], ['c6', 'c7'], ['c8', 'c7'], ['c9', 'c7']]) {
    recorded(store, cycle);
    assert.ok(listedIn(made, build).includes(store.key), `${cycle} counts for ${build}`);
  }
});

test('a task whose latest version records a cycle the Assembly does not hold is placed by time, as one that records none', () => {
  const made = delivered();
  const { store } = made.blocks;
  recorded(store, 'left-out');
  store.executions = [{ started: T('11:05'), ended: T('11:15'), by: MAIN }];
  assert.deepEqual(listedIn(made, 'c3'), [store.key], 'its last execution began in c3');
  store.executions.push({ started: T('13:15'), ended: T('13:20'), by: MAIN });
  assert.ok(listedIn(made, 'c7').includes(store.key), 'its last execution began in c7');
  store.executions = [];
  store.times = { listed: T('11:05') };
  assert.deepEqual(listedIn(made, 'c3'), [store.key], 'with no execution, by when it was written');
});

test("a task still open or active when the Assembly is sent back to Build stands in Build's new cycle, so that a plan sent again shows its tasks in the cycle that waits on it", () => {
  const made = delivered();
  made.assembly.cycles = made.assembly.cycles.slice(0, 7);
  delete made.assembly.cycles.at(-1).end;
  const { importing, plan } = made.blocks;
  recorded(importing, 'c5');
  rerecorded(importing, 'c7', '13:10');
  revised(made, null, '13:12');
  waitOn(made, plan, T('13:12'));
  assert.deepEqual(listedIn(made, 'c7'), [importing.key], 'written again when c7 started, though never started there');
  assert.ok(!listedIn(made, 'c5').includes(importing.key));
  const card = view(made, 'build', 'c7').shown.querySelector('.plan-card');
  assert.ok([...card.querySelectorAll('.plan-card-fact')].some((fact) => fact.textContent === '1 task'), 'the plan that waits counts it');
});

test('where no version of a task records its cycle, it stands in the cycle of Build in which its last execution began, or, where it has none, in the cycle in which it was written', () => {
  const made = delivered();
  const { store, importing, sync } = made.blocks;
  store.times = { listed: T('11:05') };
  store.executions = [{ started: T('11:05'), ended: T('11:15'), by: MAIN }];
  sync.times = { listed: T('11:10') };
  assert.deepEqual(listedIn(made, 'c3'), [store.key, sync.key], 'each written in the first cycle, the one never started dropped in the next');
  assert.deepEqual(listedIn(made, 'c5'), [importing.key]);
  store.executions.push({ started: T('13:15'), ended: T('13:20'), by: MAIN });
  assert.deepEqual(listedIn(made, 'c3'), [sync.key]);
  assert.deepEqual(listedIn(made, 'c7'), [store.key], 'its last execution began there');
  delete sync.times;
  sync.versions = [{ ...sync.version, key: `${sync.key}-first`, act: { ...sync.version.act, at: T('11:10') } }, { ...sync.version, act: { ...sync.version.act, at: T('13:20') } }];
  sync.version = sync.versions[1];
  assert.deepEqual(listedIn(made, 'c3'), [sync.key], 'with no listing, by its first version, though its latest lies in a later cycle');
  sync.versions = [];
  assert.deepEqual(listedIn(made, 'c7'), [store.key, sync.key], 'with no list of versions, by the version it has');
});

test("where no version of a task records its cycle, one whose last execution began, or that was written, while Build was not under way stands in Build's next cycle, or in its last where none followed", () => {
  const made = delivered();
  const { store, importing, sync } = made.blocks;
  importing.executions.push({ started: T('12:50'), ended: T('12:55'), by: MAIN });
  sync.times = { listed: T('12:50') };
  assert.deepEqual(listedIn(made, 'c7'), [importing.key, sync.key], 'started and written at QA, between two cycles of Build');
  store.executions = [{ started: T('13:40'), ended: T('13:45'), by: MAIN }];
  assert.deepEqual(listedIn(made, 'c7'), [store.key, importing.key, sync.key], 'started at QA after the last cycle of Build');
  store.executions = [];
  store.times = { listed: T('10:50') };
  assert.deepEqual(listedIn(made, 'c3'), [store.key], 'written at Specify, before the first cycle of Build');
});

test('the record of a cycle of Build in which no task stands says so', () => {
  const made = delivered();
  assert.equal(tasksIn(made, 'c3').querySelector('.empty').textContent, 'No task stands in this cycle.');
  assert.equal(tasksIn(made, 'c3').querySelector('.strip-count').textContent, '0 of 0 done');
  assert.ok(!tasksIn(made, 'c5').querySelector('.empty'), 'one in which tasks stand');
  const waiting = delivered();
  waitOn(waiting, waiting.blocks.plan, T('13:12'));
  assert.equal(tasksIn(waiting, 'c3').querySelector('.empty').textContent, 'No task stands in this cycle.', 'while the plan waits on the person');
  made.assembly.cycles = made.assembly.cycles.filter((cycle) => cycle.station !== 'build' || cycle.key === 'c5');
  made.stages.build.blocks = made.stages.build.blocks.filter((block) => block.kind !== 'task');
  assert.equal(tasksIn(made, 'c5').querySelector('.empty').textContent, 'The plan holds no task yet.', 'the only cycle of Build');
  waitOn(made, made.blocks.plan, T('12:30'));
  assert.equal(tasksIn(made, 'c5')?.querySelector('.empty')?.textContent, 'The plan holds no task yet.', 'the only cycle of Build, its plan waiting on the person');
  const unplanned = delivered();
  unplanned.stages.build.blocks = unplanned.stages.build.blocks.filter((block) => block.kind !== 'plan');
  assert.equal(tasksIn(unplanned, 'c3')?.querySelector('.empty')?.textContent, 'No task stands in this cycle.', 'no plan written, its tasks in another cycle');
  unplanned.stages.build.blocks = unplanned.stages.build.blocks.filter((block) => block.kind !== 'task');
  assert.ok(!tasksIn(unplanned, 'c3'), 'neither a plan nor a task written, which the record says in its place');
});

test("while the plan waits on the person, its card gives the number of Build's tasks that are neither done nor dropped, whichever cycle is shown", () => {
  const made = delivered();
  const { store, importing, sync, plan } = made.blocks;
  importing.executions.push({ started: T('13:15'), ended: T('13:25'), by: MAIN });
  sync.version.body.state = 'open';
  store.version.body.state = 'open';
  waitOn(made, plan, T('13:12'));
  const counted = (cycle) => [...view(made, 'build', cycle).shown.querySelectorAll('.plan-card .plan-card-fact')].map((fact) => fact.textContent).filter((text) => /task/.test(text));
  for (const cycle of ['c3', 'c5', 'c7']) assert.deepEqual(counted(cycle), ['3 tasks'], `${cycle}: two open in c5, the reopened one among them, and one in c7`);
  for (const task of [store, importing, sync]) task.version.body.state = 'done';
  assert.deepEqual(counted('c7'), ['0 tasks'], 'none left, which the card says too');
});

/**
 * Has the plan of `made` revised: its second version written at `written` and given `verdict` at
 * `decided`, or left undecided where `verdict` is null.
 */
function revised(made, verdict, written, decided = written) {
  const { plan } = made.blocks;
  const second = { ...plan.version, key: `${plan.key}-2`, number: 2, act: { ...plan.version.act, at: T(written), revision: 100 }, body: { ...plan.version.body, title: 'Build the shelf again', markdown: 'Four tasks.', html: '<p>Four tasks.</p>' } };
  plan.versions = [...plan.versions, second];
  plan.version = second;
  plan.versionCount = 2;
  if (!verdict) {
    delete plan.outcome;
    return;
  }
  const given = { ...plan.outcome, key: `${plan.key}-verdict-2`, verdict, act: { ...plan.outcome.act, at: T(decided), revision: 101 } };
  plan.responses = [...plan.responses, given];
  plan.outcome = given;
}

/** The plan rows of Build's record in `cycle`: each row's title, the version's title, its verdict and when it was given. */
function planRowsIn(made, cycle) {
  return [...view(made, 'build', cycle).shown.querySelectorAll('.task-list > .plan-item')].map((row) => [
    row.querySelector('.row-title').textContent,
    row.querySelector('h3').textContent,
    row.querySelector('.row-meta .verdict')?.textContent ?? row.querySelector('.row-meta').textContent,
    row.querySelector('.row-meta time')?.getAttribute('datetime') ?? null,
  ]);
}

test('where Build has had more than one cycle, its record shows the plan the cycle shown started from, the version approved last before the cycle began, with who approved it and when', () => {
  const made = delivered();
  revised(made, 'approved', '13:12', '13:20');
  assert.deepEqual(planRowsIn(made, 'c7'), [
    ['The plan it started from', 'Build the shelf', 'Approved', T('12:00')],
    ['The plan it ended with', 'Build the shelf again', 'Approved', T('13:20')],
  ]);
  const started = view(made, 'build', 'c7').shown.querySelector('.task-list > .plan-item');
  assert.equal(started.querySelector('.row-meta .who').textContent, 'Ada Reader');
});

test('where Build has had more than one cycle, the record of a cycle that has ended shows the plan it ended with, the version approved last by its end, with who approved it and when', () => {
  const made = delivered();
  revised(made, 'approved', '13:12', '13:20');
  assert.deepEqual(planRowsIn(made, 'c5'), [['The plan', 'Build the shelf', 'Approved', T('12:00')]], 'the revision of a later cycle leaves it as it ended');
  assert.deepEqual(planRowsIn(made, 'c3'), [], 'a cycle that ended before any plan was approved');
});

test('where Build has had more than one cycle, the record of the cycle under way shows the plan as it stands now, beneath the plan the cycle started from', () => {
  const made = delivered();
  made.assembly.cycles = made.assembly.cycles.slice(0, 7);
  delete made.assembly.cycles.at(-1).end;
  revised(made, null, '13:12');
  assert.deepEqual(planRowsIn(made, 'c7'), [
    ['The plan it started from', 'Build the shelf', 'Approved', T('12:00')],
    ['The plan now', 'Build the shelf again', 'Not sent yet', null],
  ]);
  made.log.submissions = [open([made.blocks.plan], T('13:13'))];
  const record = view(made, 'build', 'c7').shown.querySelector('.build-record');
  const order = [...record.querySelectorAll('.plan-card, .plan-item')].map((part) => (part.classList.contains('plan-card') ? 'the card' : part.querySelector('.row-title').textContent));
  assert.deepEqual(order, ['The plan it started from', 'the card'], 'the plan that waits, beneath the one the cycle started from');
});

test('while the plan waits, the record of a cycle of Build that has ended shows the plan it ended with in its list of tasks, beneath the card of the plan that waits', () => {
  const made = delivered();
  made.assembly.cycles = made.assembly.cycles.slice(0, 7);
  delete made.assembly.cycles.at(-1).end;
  revised(made, null, '13:12');
  made.log.submissions = [open([made.blocks.plan], T('13:13'))];
  const record = view(made, 'build', 'c5').shown.querySelector('.build-record');
  const order = [...record.querySelectorAll('.plan-card, .plan-item')].map((part) => (part.classList.contains('plan-card') ? 'the card' : part.querySelector('.row-title').textContent));
  assert.deepEqual(order, ['the card', 'The plan'], "the cycle's own plan apart from the plan that waits now");
  assert.ok(record.querySelector('.build-tasks .plan-item'), 'among its tasks');
});

test('a cycle of Build that ended with the plan it started from shows that plan once', () => {
  const made = delivered();
  assert.deepEqual(planRowsIn(made, 'c7'), [['The plan', 'Build the shelf', 'Approved', T('12:00')]]);
  revised(made, 'approved', '13:40', '13:45');
  assert.deepEqual(
    planRowsIn(made, 'c7'),
    [
      ['The plan it ended with', 'Build the shelf', 'Approved', T('12:00')],
      ['The plan now', 'Build the shelf again', 'Approved', T('13:45')],
    ],
    'the plan it started and ended with once, though a later one was approved after it',
  );
});

test("where Build's last cycle has ended, its record also shows the plan as it stands now, where that is not the version the cycle ended with", () => {
  const made = delivered();
  revised(made, 'rejected', '13:12', '13:20');
  assert.deepEqual(planRowsIn(made, 'c7'), [
    ['The plan it ended with', 'Build the shelf', 'Approved', T('12:00')],
    ['The plan now', 'Build the shelf again', 'Rejected', T('13:20')],
  ]);
  const now = view(made, 'build', 'c7').shown.querySelector(`#block-${made.blocks.plan.id}`);
  assert.equal(now?.querySelector('.row-title').textContent, 'The plan now', 'a pick of the plan lands on it');
  assert.deepEqual(planRowsIn(made, 'c5'), [['The plan', 'Build the shelf', 'Approved', T('12:00')]], 'an earlier cycle shows only its own');
});

/** Has the person reject the plan of `made`, written in Build's first cycle, as they send the Assembly back from it. */
function rejectedInFirst(made) {
  const { plan } = made.blocks;
  plan.version.act = { ...plan.version.act, at: T('11:05'), revision: 13 };
  const { at, revision } = made.assembly.cycles[2].end.act;
  plan.outcome = { ...plan.outcome, verdict: 'rejected', act: { ...plan.outcome.act, at, revision } };
  plan.responses = [plan.outcome];
  return plan;
}

test('the record of a cycle of Build that has ended shows the plan as it stood at its end, with the verdict on it by then, where that is not the version approved last by its end', () => {
  const made = delivered();
  rejectedInFirst(made);
  const stood = ['The plan as it stood at its end', 'Build the shelf', 'Rejected', T('11:20')];
  assert.deepEqual(planRowsIn(made, 'c3'), [stood], 'the rejection that ended it');
  assert.deepEqual(planRowsIn(made, 'c5'), [stood], 'not written again since');
  assert.deepEqual(planRowsIn(made, 'c7'), [['The plan now', 'Build the shelf', 'Rejected', T('11:20')]], 'once, where it is the plan as it stands now');
  const later = delivered();
  revised(later, 'approved', '12:30', '13:20');
  assert.deepEqual(
    planRowsIn(later, 'c5'),
    [
      ['The plan it ended with', 'Build the shelf', 'Approved', T('12:00')],
      ['The plan as it stood at its end', 'Build the shelf again', 'Not decided by then', null],
    ],
    'a verdict given after its end is not shown as given by then',
  );
});

test("a pick of the plan leads to Build's last cycle, whose record holds it as it stands now", () => {
  for (const change of [() => {}, rejectedInFirst, (made) => revised(made, null, '11:30')]) {
    const made = delivered();
    change(made);
    const { plan } = made.blocks;
    const place = placeOfBlock(made.log, made.assembly, plan.key);
    assert.deepEqual(place, { station: 'build', cycle: 'c7' });
    assert.ok(view(made, place.station, place.cycle).shown.querySelector(`#block-${plan.id}`), 'the pick lands on it');
  }
});

/** Has the plan of `made` written again at `written` with another title alone, which keeps the person's approval. */
function retitled(made, written) {
  const { plan } = made.blocks;
  const { outcome, version } = plan;
  revised(made, null, written);
  plan.outcome = outcome;
  Object.assign(plan.version.body, { markdown: version.body.markdown, html: version.body.html });
}

test('a plan written again with its words unchanged keeps the verdict the person gave it', () => {
  const single = delivered();
  single.assembly.cycles = [...single.assembly.cycles.slice(0, 2), { ...single.assembly.cycles[4], key: 'c3' }];
  retitled(single, '12:10');
  assert.deepEqual(planRowsIn(single, 'c3'), [['The plan', 'Build the shelf again', 'Approved', T('12:00')]], 'where Build has had one cycle');
  const made = delivered();
  retitled(made, '12:10');
  assert.deepEqual(planRowsIn(made, 'c5'), [['The plan', 'Build the shelf again', 'Approved', T('12:00')]], 'the version the cycle ended with');
  assert.deepEqual(planRowsIn(made, 'c7'), [['The plan', 'Build the shelf again', 'Approved', T('12:00')]], 'and the one the next started from');
  const reworded = delivered();
  revised(reworded, null, '12:10');
  assert.deepEqual(planRowsIn(reworded, 'c7').at(-1), ['The plan now', 'Build the shelf again', 'Not sent yet', null], 'other words need another verdict');
});

test('a plan written again with its words unchanged and sent again waits for a verdict of its own', () => {
  const made = delivered();
  retitled(made, '12:10');
  const { plan } = made.blocks;
  delete plan.outcome;
  const sent = { ...plan.version.act, at: T('12:20'), revision: 102 };
  made.log.sent = [...made.log.sent, { key: 'again', state: 'withdrawn', blocks: [plan.key], sent, changes: [{ what: 'sent', act: sent }] }];
  assert.deepEqual(
    planRowsIn(made, 'c5'),
    [
      ['The plan it ended with', 'Build the shelf', 'Approved', T('12:00')],
      ['The plan as it stood at its end', 'Build the shelf again', 'Not decided by then', null],
    ],
  );
});

test('the plan holds its place on the page once while its card waits in the record of a cycle that ended with it', () => {
  const made = delivered();
  revised(made, null, '12:30');
  const { plan } = made.blocks;
  made.log.submissions = [open([plan], T('13:20'))];
  const { shown } = view(made, 'build', 'c5');
  assert.equal(planRowsIn(made, 'c5').at(-1)[0], 'The plan as it stood at its end');
  assert.deepEqual([...shown.querySelectorAll(`[id="block-${plan.id}"]`)].map((each) => each.className), ['plan-card build-plan is-waiting']);
});

/** The row of the only check of `station`, drawn in `cycle`. */
const checkAt = (made, station, cycle) => view(made, station, cycle).shown.querySelector(`.${station}-checks li.check`);

/** The words each icon of `part` gives while the person points at it. */
const told = (part) => [...part.querySelectorAll('.told-icon')].map((mark) => {
  assert.equal(mark.querySelector('.sr-only').textContent.trim(), mark.title, 'and to a reader');
  return mark.title;
});

test("where Build has had more than one cycle, its record lists only the runs of its checks that started in the cycle shown, and a run started while Build was not under way stands in Build's next cycle, or in its last where none followed", () => {
  const made = delivered();
  const [clippy] = made.stages.build.runs;
  const ran = (key, hhmm, revision) => ({ ...clippy, key, summary: `Run ${key}.`, started: { ...clippy.started, at: T(hhmm), revision } });
  made.stages.build.runs.push(ran('run-at-qa', '12:50', 44), ran('run-in-c7', '13:15', 45), ran('run-after', '13:45', 48));
  const runsIn = (cycle) => {
    const check = checkAt(made, 'build', cycle);
    return [check.querySelector('.check-body > .run-summary')?.textContent ?? check.querySelector(':scope > .check-icon').title, ...[...check.querySelectorAll('li.run')].map((run) => run.dataset.key)];
  };
  assert.deepEqual(runsIn('c5'), ['Clean.'], 'its own run alone');
  assert.deepEqual(runsIn('c7'), ['Run run-after.', 'run-in-c7', 'run-at-qa'], 'its own, one at QA between cycles, and one after the last, the latest standing for the check');
  assert.deepEqual(runsIn('c3'), ['Not yet run'], 'none ran in c3');
});

test('a check of Build and one of QA take one form: its command after an icon of how it stands, and its latest run', () => {
  const made = delivered();
  for (const [station, cycle, command, took, summary] of [['build', 'c5', 'cargo clippy', '1 min', 'Clean.'], ['qa', 'c8', 'cargo nextest run', '4 min', 'Every test passes.']]) {
    const check = checkAt(made, station, cycle);
    assert.deepEqual([...check.children].map((part) => part.classList.contains('check-icon') || part.className), [true, 'check-body']);
    assert.ok(check.querySelector(':scope > .check-icon > .icon--check'), station);
    assert.equal(check.querySelector('.check-name').textContent, command);
    assert.deepEqual(told(check).slice(0, 3), ['Passed', 'Started', 'Ran for']);
    assert.equal(check.querySelector('.check-line .run-took').textContent, took);
    assert.ok(check.querySelector('.check-line time').getAttribute('datetime'));
    assert.equal(check.querySelector('.check-body > .run-summary').textContent, summary);
    const head = check.closest('.checks-part').querySelector('.strip-head');
    assert.deepEqual([...head.children].map((part) => part.textContent), ['Checks', '1 of 1 passed']);
  }
});

test('each way a check stands has an icon of its own', () => {
  const made = delivered();
  const [run] = made.stages.build.runs;
  const stands = ['passed', 'failed', 'interrupted', 'running'].map((state) => {
    run.state = state;
    const mark = checkAt(made, 'build', 'c5').querySelector(':scope > .check-icon');
    return [mark.title, mark.querySelector('.icon').getAttribute('class').split('--')[1]];
  });
  assert.deepEqual(stands, [['Passed', 'check'], ['Failed', 'cross'], ['Interrupted', 'pause'], ['Running', 'working']]);
});

test('the exit code of a run is given only where it failed', () => {
  const made = delivered();
  const [run] = made.stages.build.runs;
  const exit = () => checkAt(made, 'build', 'c5').querySelector('.check-line .run-exit')?.textContent;
  assert.equal(exit(), undefined);
  Object.assign(run, { state: 'failed', exit: 101 });
  assert.equal(exit(), 'exit 101');
});

test('the summary of a run is drawn from the HTML loft gives of its Markdown', () => {
  const made = delivered();
  made.stages.build.runs[0].summaryHtml = '<p>Clean on <code>5555555</code>.</p>';
  assert.equal(checkAt(made, 'build', 'c5').querySelector('.run-summary code').textContent, '5555555');
});

test('a check declared at Build that has not run there shows as not yet run', () => {
  const made = delivered();
  made.stages.build.version.body.checks = ['cargo clippy', 'cargo doc'];
  const part = view(made, 'build', 'c5').shown.querySelector('.build-checks');
  const rows = [...part.querySelectorAll('li.check')].map((row) => [row.querySelector('.check-name').textContent, row.querySelector('.check-icon').title]);
  assert.deepEqual(rows, [['cargo clippy', 'Passed'], ['cargo doc', 'Not yet run']]);
  assert.equal(part.querySelector('.strip-count').textContent, '1 of 2 passed');
});

test("a check's earlier runs are folded, the latest first, beneath their number and how many ended in each way", () => {
  const made = delivered();
  const [first] = made.stages.build.runs;
  const before = (key, at, state, exit) => ({ ...first, key, state, exit, summary: `Run ${key}.`, started: { ...first.started, at: T(at) } });
  made.stages.build.runs = [before('r1', '12:01', 'failed', 1), before('r2', '12:02', 'passed', 0), before('r3', '12:03', 'passed', 0), first];
  const fold = checkAt(made, 'build', 'c5').querySelector('.check-body > details.earlier-runs');
  assert.equal(fold.open, false);
  assert.equal(fold.querySelector('.earlier-count').textContent, '3 earlier');
  assert.deepEqual([...fold.querySelectorAll('.run-count')].map((counted) => counted.textContent), ['Passed 2', 'Failed 1']);
  const runs = [...fold.querySelectorAll('li.run')];
  assert.deepEqual(runs.map((run) => run.dataset.key), ['r3', 'r2', 'r1']);
  assert.deepEqual(told(runs[2]), ['Failed', 'Started', 'Ran for']);
  assert.equal(runs[2].querySelector('.run-exit').textContent, 'exit 1');
  assert.equal(runs[2].querySelector('.run-summary').textContent, 'Run r1.');
  assert.ok(!fold.querySelector('.check-name'), 'the command is not repeated');
});

test("a station's record leaves out the goals of its stages", () => {
  const made = delivered();
  for (const stage of made.log.stages) stage.version.body.goal = 'The shelf holds.';
  for (const [station, cycle] of [['order', 'c1'], ['specify', 'c2'], ['build', 'c5'], ['qa', 'c8']]) {
    assert.doesNotMatch(view(made, station, cycle).shown.textContent, /The shelf holds\./, station);
  }
});

test('the checks show each check declared at QA with its last run and its earlier runs beneath it, before the proof', () => {
  const made = delivered();
  assert.ok(view(made, 'qa', 'c8').shown.querySelector('.qa-record').firstElementChild.matches('.qa-checks'));
  const check = checkAt(made, 'qa', 'c8');
  assert.equal(check.querySelector('.earlier-count').textContent, '1 earlier');
  made.stages.check.runs = [];
  made.assembly.qa.checks = [{ check: 'cargo nextest run', passed: false }];
  const unrun = checkAt(made, 'qa', 'c8');
  assert.equal(unrun.querySelector('.check-icon').title, 'Not yet run');
  assert.ok(!unrun.querySelector('.row-meta, .run-summary, .runs'), 'a check that never ran shows no run');
});

test("a check that last ran in an earlier cycle of QA shows as not yet run, with each of its runs among the earlier ones", () => {
  const made = delivered();
  // The read names no run of QA's last cycle, though the check passed before it.
  made.assembly.qa.checks = [{ check: 'cargo nextest run', passed: false }];
  const check = checkAt(made, 'qa', 'c8');
  assert.equal(check.querySelector(':scope > .check-icon').title, 'Not yet run');
  assert.ok(!check.querySelector('.check-line > .row-meta'), 'no run stands as its last one');
  assert.equal(check.querySelector('.earlier-count').textContent, '2 earlier');
  assert.deepEqual([...check.querySelectorAll('li.run > .check-icon')].map((mark) => mark.title), ['Passed', 'Failed']);
});

test("the findings show QA's last findings view, and the issues the number closed of those raised", () => {
  const made = delivered();
  const qa = view(made, 'qa', 'c8').shown.querySelector('.qa-record');
  assert.ok(qa.querySelector('.qa-findings .loft-view--findings .finding-group[data-rule="LQ-005"]'));
  assert.equal(qa.querySelector('.qa-issues h3').textContent, 'Issues: 2 of 2 closed');
  delete made.blocks.review.closure;
  assert.equal(view(made, 'qa', 'c8').shown.querySelector('.qa-issues h3').textContent, 'Issues: 1 of 2 closed');
});

test('each issue shows what it stands on, the station the person sent it to, and the run, view or commit that closed it', () => {
  const made = delivered();
  const [failing, review] = view(made, 'qa', 'c8').shown.querySelectorAll('.qa-issues li.issue');
  assert.equal(failing.querySelector('.issue-facts').textContent, 'Stands on the run of cargo nextest run; sent to Build; closed by the passing run of cargo nextest run.');
  assert.equal(review.querySelector('.issue-facts').textContent, 'Stands on a review: The import drops empty shelves.; kept at QA; closed by a task, commit 2222222222.');
  made.blocks.review.closure = { by: 'view', view: made.blocks.findings.key };
  const closed = view(made, 'qa', 'c8').shown.querySelectorAll('.qa-issues li.issue')[1];
  assert.match(closed.querySelector('.issue-facts').textContent, /closed by a later findings view without its finding\.$/);
  // Issues answered together go back once, to the earliest station picked: each still shows the
  // station the person sent it to.
  made.blocks.review.answer = { ...made.blocks.review.answer, labels: ['Specify'] };
  made.assembly.returns[1].issues.push(made.blocks.review.key);
  made.assembly.returns[1].to = 'specify';
  const together = [...view(made, 'qa', 'c8').shown.querySelectorAll('.qa-issues li.issue')];
  const sent = together.map((issue) => issue.querySelector('.issue-facts').textContent.split('; ')[1]);
  assert.deepEqual(sent, ['sent to Build', 'sent to Specify']);
});

test("an issue answered while the first station was titled Order shows that it was sent to Intent", () => {
  const made = delivered();
  made.blocks.review.answer = { ...made.blocks.review.answer, labels: ['Order'] };
  const [, review] = view(made, 'qa', 'c8').shown.querySelectorAll('.qa-issues li.issue');
  assert.match(review.querySelector('.issue-facts').textContent, /; sent to Intent; /);
});

test('the ship request shows what approving it does, with the control to approve or reject it', () => {
  const made = delivered();
  waitOn(made, made.blocks.ship, T('13:58'));
  const request = view(made, 'ship', 'c9').shown.querySelector('.ship-request');
  assert.match(request.querySelector('.ship-does').textContent, /^Approving it lets the agent push the branch and open a pull request into develop/);
  const bar = request.querySelector(`.decision-bar[data-key="${made.blocks.ship.key}"]`);
  assert.deepEqual([...bar.querySelectorAll('.decision-row button')].map((control) => control.textContent), ['Approve', 'Reject…']);
  assert.equal(bar.querySelector(`#here-send-rejection-${made.blocks.ship.id}`).textContent, 'Reject the request');
});

test('an Assembly whose worktree is on another branch shows what waits on the person with no control to approve or reject it', () => {
  const made = delivered();
  made.log.inherited = true;
  waitOn(made, made.blocks.intent, T('10:20'));
  assert.match(view(made).shown.querySelector('.document.intent .document-state').textContent, /^Waits on your approvalSent at /);
  assert.ok(!view(made).shown.querySelector('.decision-bar'));
  waitOn(made, made.blocks.spec, T('11:50'));
  assert.ok(!view(made).shown.querySelector('.decision-bar'));
  waitOn(made, made.blocks.ship, T('13:58'));
  const request = view(made, 'ship', 'c9').shown.querySelector('.ship-request');
  assert.match(request.textContent, /Waits on your approval\./);
  assert.ok(!request.querySelector('.decision-bar'));
});

test('above the line of an Assembly whose worktree is on another branch, the page says how to answer it, once', () => {
  const made = delivered();
  made.log.inherited = true;
  waitOn(made, made.blocks.spec, T('11:50'));
  for (const station of [undefined, 'specify']) {
    const shown = view(made, station).shown;
    const banners = [...shown.querySelectorAll('.banner--inherited')];
    assert.equal(banners.length, 1, 'one note, above the line');
    assert.ok(banners[0].compareDocumentPosition(shown.querySelector('.assembly-line')) & Node.DOCUMENT_POSITION_FOLLOWING);
    assert.equal(
      banners[0].textContent,
      'This Assembly is on feat/shelf, and its worktree is on another branch, so it is shown to read only. To answer, check out feat/shelf in the worktree, or open a worktree on it.',
    );
  }
  made.log.inherited = false;
  assert.ok(!view(made).shown.querySelector('.banner--inherited'));
});

test('the shipping shows the commit pushed, the pull request, the merge with its commit and how Yard Client learned of it, and the publish with its labels', () => {
  const made = delivered();
  const shipping = view(made, 'ship', 'c9').shown.querySelector('.shipping');
  const pull = shipping.querySelector('.pull');
  assert.match(pull.textContent, /^Pull request #12 merged, the commit pushed 3333333333, recorded /);
  assert.equal(pull.querySelector('a').getAttribute('href'), 'https://forge.example/shelf/pull/12');
  assert.match(shipping.querySelector('.merge').textContent, /^Merged as 4444444444, .*; the agent learned of it from the forge\.$/);
  assert.equal(shipping.querySelector('.publish p').textContent, 'Published, labeled A-1, binding 2 nodes of its specification.');
  assert.deepEqual([...shipping.querySelectorAll('.labeled-nodes .label')].map((label) => label.textContent), ['F-9', 'AC-40']);
});

test('a merge Yard Client saw on the base branch says that Yard Client learned of it there', () => {
  const made = delivered();
  made.assembly.merged = { ...made.assembly.merged, source: 'base' };
  const shipping = view(made, 'ship', 'c9').shown.querySelector('.shipping');
  assert.match(shipping.querySelector('.merge').textContent, /^Merged as 4444444444, .*; Yard Client learned of it from the base branch\.$/);
});

test('a cycle the merge ended reads as ended when the Assembly was merged, and its station as done by then', () => {
  const made = delivered();
  const ended = () => {
    const events = [...view(made, 'ship', 'c9').shown.querySelectorAll('.cycle-event')];
    const event = events.find((each) => heard(each).startsWith('Ended with the merge'));
    return event?.querySelector('time')?.getAttribute('datetime');
  };
  // A shipped Assembly is at no station, as a read gives it.
  const ship = () => stationsOf({ ...made.assembly, station: undefined }).find((station) => station.id === 'ship');
  assert.equal(ended(), T('14:25'));
  assert.equal(ship()?.took, 25 * 60 * 1000);
  delete made.assembly.merged.mergedAt;
  assert.equal(ended(), T('14:30'), 'with no time of merge, at the act that recorded it');
  assert.equal(ship()?.took, 30 * 60 * 1000);
  made.assembly.merged.mergedAt = T('13:50');
  assert.equal(ship()?.took, 0, 'a merge dated before its cycle started takes no time');
});

test("a dropped Assembly's Ship record shows whether its pull request was closed", () => {
  const made = delivered();
  const dropped = (pulls, pullClosed) => {
    made.assembly.pulls = pulls;
    made.assembly.dropped = { act: { at: T('14:00'), revision: 60, by: { name: 'Ada Reader' } }, reason: 'Not needed.', pullClosed };
    return view(made, 'ship', 'c9').shown.querySelector('.dropped-pull').textContent;
  };
  const pull = { ...made.assembly.pulls[0], state: 'closed' };
  assert.equal(dropped([pull], true), 'Dropped, and its pull request was closed.');
  assert.equal(dropped([{ ...pull, state: 'open' }], false), 'Dropped, and its pull request is still open.');
  assert.equal(dropped([], false), 'Dropped with no pull request.');
});

test('a cycle that ended by the next station or the drop names who ended it, and one that ended with the merge names nobody', () => {
  for (const [how, words, by] of [['stage', 'Went on to QA', 'Bea Binder'], ['dropped', 'Ended with the drop', 'Bea Binder'], ['merged', 'Ended with the merge', undefined]]) {
    const made = delivered();
    const cycle = made.assembly.cycles.find(({ key }) => key === 'c5');
    cycle.end = { how, act: { at: T('15:00'), by: { name: 'Bea Binder' } } };
    const event = [...view(made, 'build', 'c5').shown.querySelectorAll('.cycle-event')].find((each) => heard(each).startsWith(words));
    assert.ok(event, words);
    assert.equal(event.querySelector('.actor .who')?.textContent, by, words);
  }
});

/** A log whose Build declares the checks `declared` and ran each of `runs`: its key, its check, how it stands, the revision it started at and, where it is not 12:30, when. */
const ranAtBuild = (declared, runs) => ({
  stages: [{
    version: { body: { station: 'build', checks: declared } },
    runs: runs.map(([key, check, state, revision, at = '12:30']) => ({ key, check, state, started: { at: T(at), revision } })),
  }],
});

test('a check that ran at Build and is declared there no more has no row and is not counted', () => {
  const log = ranAtBuild(['clippy'], [['r1', 'old', 'failed', 5], ['r2', 'clippy', 'passed', 6]]);
  assert.deepEqual(checksAtBuild(log).map(({ check, state }) => [check, state]), [['clippy', 'passed']]);
});

test('the latest run of a check is the one recorded last, whatever the clock said', () => {
  for (const at of ['12:29', '12:30', '12:31']) {
    const [check] = checksAtBuild(ranAtBuild(['clippy'], [['r1', 'clippy', 'passed', 5, at], ['r2', 'clippy', 'failed', 6]]));
    assert.deepEqual([check.last.key, check.earlier.map(({ key }) => key)], ['r2', ['r1']], at);
  }
});
