// The record of each station of an Assembly: the intent and the spec diff above it, the head of
// the cycle picked, the blocks of the station's stages in that cycle with their study, and Build's,
// QA's and Ship's own parts, drawn from an Assembly that went through every station.

import { forget, root } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { foldDocuments } from '../../../yard-page/assembly/documents.js';
import { assemblyView } from '../../../yard-page/assembly/record.js';
import { T, delivered, drawing } from './delivered.js';
import { open } from '../fixtures.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

/** The Assembly's view drawn at `station` and `cycle`, with what its controls asked for. */
function view(made, station, cycle) {
  const { context, asked } = drawing({ station, cycle });
  return { shown: assemblyView(made.log, made.assembly, context), asked };
}

/** Takes the person's verdict off `block` and has its submission wait on the person. */
function waitOn(made, block, at) {
  delete block.outcome;
  block.responses = [];
  made.log.submissions = [open([block], at)];
}

test('an intent not yet sent reads as not written yet', () => {
  const made = delivered();
  delete made.blocks.intent.outcome;
  made.blocks.intent.responses = [];
  const intent = view(made).shown.querySelector('.document.intent');
  assert.equal(intent.querySelector('.document-state').textContent, 'Not written yet.');
  assert.ok(!intent.querySelector('.decide'));
});

test("an intent sent and not decided waits on the person's approval, with when it was sent and the control to approve or reject it", () => {
  const made = delivered();
  waitOn(made, made.blocks.intent, T('10:20'));
  const { shown, asked } = view(made);
  const state = shown.querySelector('.document.intent .document-state');
  assert.match(state.textContent, /^Waits on your approval, sent /);
  assert.equal(state.querySelector('time').getAttribute('datetime'), T('10:20'));
  state.querySelector('button.decide').click();
  assert.deepEqual(asked.waiting, [made.blocks.intent.key]);
});

test('an agreed intent reads as agreed, with who agreed it and when, opened to its first part with the rest folded', () => {
  const made = delivered();
  const intent = view(made).shown.querySelector('.document.intent');
  assert.match(intent.querySelector('.document-state').textContent, /^Agreed by Ada Reader, /);
  assert.equal(intent.querySelector('.document-state time').getAttribute('datetime'), T('10:30'));
  const prose = intent.querySelector('.prose');
  assert.equal(prose.firstElementChild.textContent, 'Readers keep a shelf of books.');
  const rest = prose.querySelector('details.document-rest');
  assert.equal(rest.open, false);
  assert.match(rest.textContent, /They share it by a link\./);
});

test('each earlier version of the intent is offered after it, with its outcome, who decided it and when', () => {
  const made = delivered();
  const earlier = view(made).shown.querySelector('.document.intent details.earlier-versions');
  assert.equal(earlier.querySelector('summary').textContent, '1 earlier version of the intent');
  const [first] = earlier.querySelectorAll('li');
  assert.match(first.textContent, /^Version 1, sent .*: Rejected by Ada Reader, .*: Say who shares it\.$/);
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

/** The intent and the spec diff of a view drawn, each a fold. */
function documentsOf(shown) {
  return [shown.querySelector('details.document.intent'), shown.querySelector('details.document.spec-diff')];
}

/** Opens `fold` as the person does. */
function opened(fold) {
  fold.open = true;
  fold.dispatchEvent(new Event('toggle'));
}

test("the Assembly's view opened with no station picked shows the intent and the spec diff open", () => {
  const made = delivered();
  assert.deepEqual(documentsOf(drawn(made)).map((fold) => fold.open), [true, true]);
});

test('with a station picked, the intent and the spec diff each show only their title and their state until the person opens them', () => {
  const made = delivered();
  const [intent, diff] = documentsOf(drawn(made, 'build'));
  assert.deepEqual([intent.open, diff.open], [false, false]);
  for (const fold of [intent, diff]) {
    const summary = fold.querySelector(':scope > summary');
    assert.deepEqual([...summary.children].map((part) => part.className), ['document-title', 'document-state']);
  }
  assert.match(intent.querySelector(':scope > summary').textContent, /^IntentAgreed by Ada Reader, /i);
  assert.match(diff.querySelector(':scope > summary').textContent, /^Spec diffApproved by Ada Reader, .*Pinned at the state root/i);
});

test('a folded document that waits on the person keeps in view the control to approve or reject it', () => {
  const made = delivered();
  waitOn(made, made.blocks.spec, T('11:50'));
  kept.begin(made.log);
  const { shown, asked } = view(made, 'build');
  const [, diff] = documentsOf(shown);
  assert.equal(diff.open, false);
  diff.querySelector(':scope > summary .document-state button.decide').click();
  assert.deepEqual(asked.waiting, [made.blocks.spec.key]);
});

test('a document the person opens stays open while the page draws again, until the next station picked', () => {
  const made = delivered();
  opened(documentsOf(drawn(made, 'build'))[0]);
  assert.deepEqual(documentsOf(drawn(made, 'build')).map((fold) => fold.open), [true, false], 'a change of the Yard Log draws the page again');
  foldDocuments(made.log);
  assert.deepEqual(documentsOf(drawn(made, 'qa')).map((fold) => fold.open), [false, false]);
});

test('each pick folds both documents again, whichever of them the person opened, the pick of the station already shown included', () => {
  const made = delivered();
  for (const fold of documentsOf(drawn(made, 'build'))) opened(fold);
  foldDocuments(made.log);
  assert.deepEqual(documentsOf(drawn(made, 'build')).map((fold) => fold.open), [false, false]);
  assert.deepEqual(documentsOf(drawn(made)).map((fold) => fold.open), [true, true], 'with no station picked they stand open');
});

test('the spec diff shows the nodes it adds, changes and removes by kind and label, and the number of each kind', () => {
  const made = delivered();
  const diff = view(made).shown.querySelector('.document.spec-diff');
  assert.match(diff.querySelector('.loft-view--spec-change .change-tree li').textContent, /added criterion\s+An import keeps empty shelves\./, 'the pinned version of the view');
  const rows = [...diff.querySelectorAll('.spec-counts tbody tr')].map((row) => [...row.children].map((cell) => cell.textContent));
  assert.deepEqual(rows, [
    ['feature', '1', '0', '0'],
    ['criterion', '2', '1', '1'],
  ]);
});

test('the spec diff shows its blast radius apart: what of the base it changes or removes, each decision it supersedes with its successor, and each it retires', () => {
  const made = delivered();
  const radius = view(made).shown.querySelector('.document.spec-diff .blast-radius');
  assert.deepEqual([...radius.querySelectorAll('h4')].map((title) => title.textContent), ['Changes', 'Removes', 'Supersedes', 'Retires']);
  const [changes, removes, supersedes, retires] = radius.querySelectorAll('.radius-group');
  assert.match(changes.textContent, /criterion AC-7 Books list by title\./);
  assert.match(removes.textContent, /criterion AC-8 Books list by author\./);
  assert.match(supersedes.textContent, /ADR-2 Keep shelves on a server, superseded by .*Keep the shelf locally/);
  assert.match(retires.textContent, /decision ADR-3 Sync nightly/);
  made.assembly.specDiff.blastRadius = { changed: [], removed: [], superseded: [], retired: [] };
  assert.equal(view(made).shown.querySelector('.blast-radius').textContent, 'It changes nothing the base revision holds.');
});

test('a spec diff sent and not decided offers the control to approve or reject it', () => {
  const made = delivered();
  waitOn(made, made.blocks.spec, T('11:50'));
  const { shown, asked } = view(made);
  const state = shown.querySelector('.document.spec-diff .document-state');
  assert.match(state.textContent, /^Waits on your approval\./);
  state.querySelector('button.decide').click();
  assert.deepEqual(asked.waiting, [made.blocks.spec.key]);
});

test('an approved spec diff names the state root and the commit that pin it', () => {
  const made = delivered();
  const state = view(made).shown.querySelector('.document.spec-diff .document-state');
  assert.match(state.textContent, /^Approved by Ada Reader, .*\. Pinned at the state root f00dfeed0123 and the commit c0ffee0123$/);
  made.assembly.specDiff.pinned = false;
  assert.doesNotMatch(view(made).shown.querySelector('.document.spec-diff .document-state').textContent, /Pinned/);
});

test('each earlier version of the spec diff is offered with its outcome, and one approved after the first shows the nodes it holds that the first did not', () => {
  const made = delivered();
  const diff = view(made).shown.querySelector('.document.spec-diff');
  assert.match(diff.querySelector('details.earlier-versions li').textContent, /^Version 1, sent .*: Approved by Ada Reader, /);
  const grew = diff.querySelector('.spec-growth > li');
  assert.match(grew.textContent, /^Approved again at f00dfeed01, holding 1 node the first did not/);
  assert.match(grew.querySelector('ul').textContent, /criterion\s+An import keeps empty shelves\./);
});

test('a cycle that ended by a gate names the gate, who passed it and when, beside its times, revisions and people', () => {
  const made = delivered();
  const head = view(made, 'specify', 'c2').shown.querySelector('.cycle-head');
  assert.match(head.querySelector('.cycle-facts').textContent, /Ended as spec-approved passed by Ada Reader, /);
  assert.equal(head.querySelector('.cycle-facts .gate-id').textContent, 'spec-approved');
  assert.equal(head.querySelectorAll('.cycle-facts time')[1].getAttribute('datetime'), T('11:00'));
  const figures = [...head.querySelectorAll('.cycle-figures .stat')].map((stat) => [stat.querySelector('dt').textContent, stat.querySelector('dd').textContent]);
  assert.deepEqual(figures, [
    ['At work', '25 min'],
    ['Waiting on you', '5 min'],
    ['Paused', '0 s'],
    ['Revisions', '6'],
    ['People', 'Ada Reader'],
  ]);
});

test('a cycle that ended by a return names the station it went to, who sent it back and why', () => {
  const made = delivered();
  const facts = view(made, 'build', 'c3').shown.querySelector('.cycle-facts');
  assert.match(facts.textContent, /Sent back to Specify by Ada Reader, .*: The spec misses the import\.\.$/);
  assert.equal(facts.querySelector('strong').textContent, 'Specify');
});

/** The fold of the return that started the cycle `shown` shows, where a return started it. */
function returnFold(shown) {
  return shown.querySelector('.cycle-head details.cycle-return');
}

test("a cycle that a return started names the station it was sent back from and who sent it back, and shows the return's reason in a fold that is open until the person closes it", () => {
  const made = delivered();
  delete made.assembly.returns[1].issues;
  kept.begin(made.log);
  const shown = view(made, 'build', 'c7').shown;
  root().replaceChildren(shown);
  assert.match(shown.querySelector('.cycle-facts').textContent, /^Sent back from QA by Ada Reader, /);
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
  assert.match(opened.querySelector('.cycle-facts').textContent, /^Started by Ada Reader, /);
});

test('each pause of a cycle shows who or what paused it, when and why, and when it resumed, in which session, on which host and model', () => {
  const made = delivered();
  const pause = view(made, 'build', 'c5').shown.querySelector('.cycle-pauses li');
  assert.match(pause.textContent, /^Paused by Ada Reader, .*: Lunch\.; resumed .* in session s2resume, Claude Code, claude-opus-5-5$/);
  assert.deepEqual([...pause.querySelectorAll('time')].map((time) => time.getAttribute('datetime')), [T('12:10'), T('12:15')]);
  made.assembly.pauses[0].cause = 'interruption';
  delete made.assembly.pauses[0].resumed;
  assert.match(view(made, 'build', 'c5').shown.querySelector('.cycle-pauses li').textContent, /^Paused by an interruption, .*; not resumed yet$/);
});

test('each commit of a cycle shows its hash, subject, author, time and the lines it added and removed', () => {
  const made = delivered();
  const commits = view(made, 'build', 'c5').shown.querySelector('.cycle-commits');
  assert.equal(commits.querySelector('summary').textContent, '1 commit');
  const commit = commits.querySelector('li.commit');
  assert.equal(commit.querySelector('code').textContent, '5555555555');
  assert.equal(commit.querySelector('code').getAttribute('title'), '5555555555eeeeee');
  assert.equal(commit.querySelector('.subject').textContent, 'Store the shelf');
  assert.match(commit.textContent, / by Ada Reader, /);
  assert.equal(commit.querySelector('time').getAttribute('datetime'), T('12:20'));
  assert.equal(commit.querySelector('ins').textContent, '+52');
  assert.equal(commit.querySelector('del').textContent, '−3');
});

test("a cycle's tokens give the four counts in all and lead to the Assembly's costs opened at that cycle", () => {
  const made = delivered();
  const { shown, asked } = view(made, 'build', 'c5');
  const tokens = shown.querySelector('.cycle-tokens');
  assert.match(tokens.textContent, /^Tokens: 1\.0k input, 4\.0k cache read, 300 cache write, 500 output · See the costs$/);
  tokens.querySelector('.costs-link').click();
  assert.deepEqual(asked.costs, ['c5']);
  made.log.tokenSums.cycles = [];
  assert.match(view(made, 'build', 'c5').shown.querySelector('.cycle-tokens').textContent, /^Tokens: no tokens counted yet/);
});

test('the study counts the reads of code and of the specification, and lists each subagent run and each note', () => {
  const made = delivered();
  const study = view(made, 'specify', 'c2').shown.querySelector('.study');
  assert.equal(study.querySelector('.study-reads').textContent, '5 reads of code, 5 reads of the specification');
  assert.match(study.querySelector('.study-runs li').textContent, /^Explore subagent a1 in Claude Code, /);
  assert.deepEqual([...study.querySelectorAll('.study-notes li')].map((note) => note.textContent), ['The import format matters']);
});

test('the record shows only the blocks of its station written or decided in the cycle picked', () => {
  const made = delivered();
  const keys = (shown) => [...shown.querySelectorAll('.station-record .yard-log [data-key]')].map((card) => card.dataset.key);
  const second = keys(view(made, 'specify', 'c4').shown);
  assert.ok(second.includes(made.blocks.spec.key) && second.includes(made.blocks.view.key));
  assert.ok(!second.includes(made.blocks.storage.key), 'the question of the first cycle');
  const first = keys(view(made, 'specify', 'c2').shown);
  assert.ok(first.includes(made.blocks.storage.key));
});

test('each question shows where it was asked, the roles it lists, who answered it and when, and the decision it became', () => {
  const made = delivered();
  const card = view(made, 'specify', 'c2').shown.querySelector(`article[data-key="${made.blocks.storage.key}"]`);
  const marks = card.querySelector(':scope > .assembly-marks');
  assert.match(marks.textContent, /^Asked at Specify, Specify; for architect; answered by Ada Reader, .*; became the decision Keep the shelf locally$/);
  assert.equal(marks.querySelector('time').getAttribute('datetime'), T('10:40'));
});

test('an open question is answered where it is asked, its control opening every answer the submission waits on', () => {
  const made = delivered();
  const asked = made.blocks.asked;
  made.log.submissions = [open([asked], T('12:24'))];
  const drawn = view(made, 'build', 'c5');
  const card = drawn.shown.querySelector(`article[data-key="${asked.key}"]`);
  assert.match(card.querySelector(':scope > .assembly-marks').textContent, /not answered yet/);
  [...card.querySelectorAll('.waits button')].find((button) => button.textContent === 'Answer it').click();
  assert.deepEqual(drawn.asked.waiting, [asked.key]);
});

test('each decision shows who took it, the person or the agent with its model, and the spec nodes it bears on by their labels', () => {
  const made = delivered();
  const shown = view(made, 'specify', 'c2').shown;
  // A decision that settles a question is drawn in the question's card.
  const local = shown.querySelector(`.decision-line[data-key="${made.blocks.local.key}"] .assembly-marks`);
  assert.equal(local.querySelector('.taken-by').textContent, 'Taken by Ada Reader');
  assert.equal(local.querySelector('.bears-on .label').textContent, 'F-9');
  assert.match(local.querySelector('.bears-on').textContent, /^Bears on F-9 Keep a shelf$/);
  const format = shown.querySelector(`article[data-key="${made.blocks.format.key}"] .assembly-marks`);
  assert.equal(format.querySelector('.taken-by').textContent, 'Taken by the Plan subagent in Claude Code on claude-opus-5-5');
  assert.match(format.querySelector('.bears-on').textContent, /An import keeps empty shelves\./);
  assert.ok(!format.querySelector('.bears-on .label'), 'a node with no label yet');
});

test('each version of a block sent for approval shows who approved or rejected it, when, and a rejection’s reason', () => {
  const made = delivered();
  const card = view(made, 'order', 'c1').shown.querySelector(`article[data-key="${made.blocks.intent.key}"]`);
  const verdict = card.querySelector('.versions .version-verdict');
  assert.match(verdict.textContent, /^Rejected by Ada Reader, .*: Say who shares it\.$/);
  assert.equal(verdict.querySelector('time').getAttribute('datetime'), T('10:10'));
});

test("Build's record works from the pinned spec diff and shows its plan, and its tasks how many are done of the plan's", () => {
  const made = delivered();
  const build = view(made, 'build', 'c5').shown.querySelector('.build-record');
  assert.equal(build.querySelector('.works-from').textContent, 'Works from the spec diff pinned at the state root f00dfeed0123 and the commit c0ffee0123.');
  assert.match(build.querySelector('.build-plan h3').textContent, /^The plan: Build the shelf$/);
  assert.equal(build.querySelector('.build-tasks h3').textContent, 'Tasks: 1 of 2 done', 'a dropped task is not counted');
});

test('each task shows its state, the agent that worked on it, the spec nodes it serves, the commit that completed it and its tokens', () => {
  const made = delivered();
  const rows = view(made, 'build', 'c5').shown.querySelectorAll('.tasks-table tbody tr');
  const cells = [...rows[0].children].map((cell) => cell.textContent);
  assert.deepEqual(cells, [
    'done',
    'Store the shelf',
    'claude-code / s1 / main',
    'F-9 Keep a shelf An import keeps empty shelves.',
    '1111111111',
    '1.2k input, 5.0k cache read, 400 cache write, 600 output',
  ]);
  assert.equal(rows[1].querySelector('.task-agent').textContent, 'claude-code / s1 / a1 (Explore)');
  assert.equal(rows[1].querySelector('.task-tokens').textContent, 'no tokens counted yet');
});

test('a task paused by a question shows the question it waits on', () => {
  const made = delivered();
  assert.ok(!view(made, 'build', 'c5').shown.querySelector('.task-waits'), 'no question waits');
  made.log.submissions = [open([made.blocks.asked], T('12:24'))];
  const rows = view(made, 'build', 'c5').shown.querySelectorAll('.tasks-table tbody tr');
  assert.equal(rows[1].querySelector('.task-waits').textContent, 'Waits on the question CSV header');
  assert.ok(!rows[0].querySelector('.task-waits'), 'a done task waits on nothing');
});

test('each run of a check shows its command, whether it passed, failed or was interrupted, its exit code, how long it ran and its summary', () => {
  const made = delivered();
  const run = view(made, 'build', 'c5').shown.querySelector('.build-runs li.run');
  assert.equal(run.querySelector('.run-state').textContent, 'Passed');
  assert.equal(run.querySelector('.run-check').textContent, 'cargo clippy');
  assert.equal(run.querySelector('.run-exit').textContent, ' exit 0');
  assert.equal(run.querySelector('.run-length').textContent, ', 1 min');
  assert.equal(run.querySelector('.run-summary').textContent, 'Clean.');
  const failed = view(made, 'qa', 'c8').shown.querySelector('.qa-checks .earlier-runs li.run');
  assert.match(failed.textContent, /^Failed cargo nextest run exit 101, 5 min, started /);
  assert.equal(failed.querySelector('.run-summary').textContent, 'Two tests fail.');
});

test("QA's proof counts the criteria with a passing test of those the spec diff adds and changes, and lists each with its tests", () => {
  const made = delivered();
  const proof = view(made, 'qa', 'c8').shown.querySelector('.qa-proof');
  assert.equal(proof.querySelector('h3').textContent, 'Proof: 1 of 2 criteria have a passing test');
  const [passes, fails] = proof.querySelectorAll('.proof-criteria > li');
  assert.equal(passes.querySelector('.proof-mark').textContent, 'Passes');
  assert.equal(passes.querySelector('.proof-tests code').textContent, 'an_import_keeps_empty_shelves in crates/shelf/tests/import.rs');
  assert.equal(fails.querySelector('.proof-mark').textContent, 'Not yet');
  assert.equal(fails.querySelector('.proof-none').textContent, 'Unverified: Checked by hand.');
});

test('the checks show each check declared at QA with its last run and its earlier runs beneath it', () => {
  const made = delivered();
  const check = view(made, 'qa', 'c8').shown.querySelector('.qa-checks li.check');
  assert.equal(check.querySelector('code').textContent, 'cargo nextest run');
  assert.equal(check.querySelector('.check-state').textContent, 'passed');
  assert.match(check.querySelector(':scope > .runs li').textContent, /^Passed cargo nextest run exit 0/);
  assert.equal(check.querySelector('.earlier-runs summary').textContent, '1 earlier');
  made.stages.check.runs = [];
  assert.equal(view(made, 'qa', 'c8').shown.querySelector('.qa-checks .check-state').textContent, 'not yet run');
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
  // A return that carries several issues sends each of them to its station.
  made.assembly.returns[1].issues.push(made.blocks.review.key);
  const together = view(made, 'qa', 'c8').shown.querySelectorAll('.qa-issues li.issue')[1];
  assert.match(together.querySelector('.issue-facts').textContent, /; sent to Build; /);
});

test('the ship request shows what approving it does, with the control to approve or reject it', () => {
  const made = delivered();
  waitOn(made, made.blocks.ship, T('13:58'));
  const { shown, asked } = view(made, 'ship', 'c9');
  const request = shown.querySelector('.ship-request');
  assert.match(request.querySelector('.ship-does').textContent, /^Approving it lets the agent push the branch and open a pull request into develop/);
  request.querySelector('button.decide').click();
  assert.deepEqual(asked.waiting, [made.blocks.ship.key]);
});

test('an Assembly whose worktree is on another branch shows what waits on the person with no control to approve or reject it', () => {
  const made = delivered();
  made.log.inherited = true;
  waitOn(made, made.blocks.intent, T('10:20'));
  assert.match(view(made).shown.querySelector('.document.intent .document-state').textContent, /^Waits on your approval, sent /);
  assert.ok(!view(made).shown.querySelector('.document.intent .decide'));
  waitOn(made, made.blocks.spec, T('11:50'));
  assert.ok(!view(made).shown.querySelector('.document.spec-diff .decide'));
  waitOn(made, made.blocks.ship, T('13:58'));
  const request = view(made, 'ship', 'c9').shown.querySelector('.ship-request');
  assert.match(request.textContent, /Waits on your approval\./);
  assert.ok(!request.querySelector('.decide'));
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
  assert.equal(shipping.querySelector('.publish p').textContent, 'Published, labeled A-1, binding 2 nodes of its spec diff.');
  assert.deepEqual([...shipping.querySelectorAll('.labeled-nodes .label')].map((label) => label.textContent), ['F-9', 'AC-40']);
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
