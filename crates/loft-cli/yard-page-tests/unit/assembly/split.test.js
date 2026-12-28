// A split feature on the page: a sub-assembly's head links to its main, every Assembly's head
// gives its size and how far its branch is behind its base, a main's view lists each
// sub-assembly of its split with where it stands, a gap a sub-assembly raised reads in the
// main's record with what found it, what it stands on and what closed it, a main's tokens are
// those of its whole intent, each sub-assembly's on its task and in a row of its costs, and a
// sub-assembly's intent and Specification card show what it took from its main.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { parse } from '../../../yard-page/route.js';
import { assemblyHead } from '../../../yard-page/assembly/head/head.js';
import { assemblyView } from '../../../yard-page/assembly/record.js';
import { MAIN, PERSON, act, block, key, log, open, stage } from '../fixtures.js';
import { NODES, T, counts, delivered, drawing, heard, view } from './delivered.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

const LINE = {
  name: 'greenfield',
  stations: [
    { id: 'order', title: 'Order', ends: 'intent-agreed', roles: [] },
    { id: 'specify', title: 'Specify', ends: 'spec-approved', roles: [] },
    { id: 'build', title: 'Build', opens: 'plan-approved', roles: [] },
    { id: 'qa', title: 'QA', roles: [] },
    { id: 'ship', title: 'Ship', opens: 'ship-approved', roles: [] },
  ],
};

/** The key of the main Assembly of the split. */
const MAIN_KEY = '00000000-0000-7000-8000-00000000aaaaaa';

/** An Assembly at work at Build, as the page server gives it, with `more`. */
function atBuild(more = {}) {
  return {
    key: '00000000-0000-7000-8000-00000000bbbbbb',
    short: 'bbbbbb',
    name: 'Keep a shelf',
    line: LINE,
    station: 'build',
    cycle: 'c1',
    state: 'at work',
    waiting: 0,
    gates: [],
    cycles: [{ key: 'c1', station: 'build', started: { at: '2026-01-01T10:00:00Z', revision: 1, by: MAIN } }],
    pauses: [],
    returns: [],
    pins: [],
    pulls: [],
    ...more,
  };
}

/** The agreed intent of an Assembly, which holds `size` where one is given. */
function intent(size) {
  return block('approval', 'intent', { title: 'Intent', gate: 'intent-agreed', markdown: 'Books lie on the floor.', html: '<p>Books lie on the floor.</p>', ...(size ? { size } : {}) });
}

/**
 * The Yard Log of `assembly`, whose `order` stage holds `blocks`, with `parent` as its root's.
 * @param {any} assembly
 * @param {{ blocks?: any[], parent?: any }} [options]
 */
function logOf(assembly, { blocks = [], parent } = {}) {
  const order = stage('order', 'Order', 'done', blocks);
  order.version.body.station = 'order';
  const build = stage('build', 'Build', 'active', []);
  build.version.body.station = 'build';
  const shown = log([order, build]);
  shown.yardLog = { ...shown.yardLog, base: 'develop', branch: 'feat/keep-a-shelf', assembly, ...(parent ? { parent } : {}) };
  return shown;
}

/** The context an Assembly is drawn in, with `more`. */
function context(more = {}) {
  return {
    tree: '/work/shelf-two',
    branch: 'feat/keep-a-shelf',
    last: null,
    now: Date.parse('2026-01-01T12:00:00Z'),
    width: 960,
    refresh: () => {},
    notify: () => {},
    onView: () => {},
    onPick: () => {},
    onStation: () => {},
    onCycle: () => {},
    place: { repository: '/work/shelf', main: false },
    ...more,
  };
}

/** What the head of the Assembly of `shown` shows, but for its controls. */
function headOf(shown, more = {}) {
  return /** @type {HTMLElement} */ (assemblyHead(shown, shown.yardLog.assembly, context(more))[0]);
}

/**
 * The words a part of the head gives while the person points at it or it has the focus, which a
 * reader is given as its description.
 * @param {HTMLElement} head
 * @param {string} part
 */
function given(head, part) {
  const at = head.querySelector(part);
  assert.equal(at.getAttribute('tabindex'), '0', `${part} takes the focus`);
  const tip = at.querySelector('[role="tooltip"]');
  assert.equal(at.getAttribute('aria-describedby'), tip.id);
  return [...tip.children].map((line) => line.textContent);
}

/** The words `part` of `head` shows before it is pointed at, those for a reader alone among them. */
function shownIn(head, part) {
  const copy = head.querySelector(part).cloneNode(true);
  copy.querySelector('[role="tooltip"]')?.remove();
  return copy.textContent;
}

test("a sub-assembly's head links to its main, named as the list names it, and picking the link shows the main", () => {
  const shown = logOf(atBuild(), { parent: { key: MAIN_KEY, openedBy: 'v1', task: 't1' } });
  const head = headOf(shown, { main: { key: MAIN_KEY, short: 'aaaaaa', name: 'Reading List', label: 'A-2' } });
  const link = head.querySelector('.assembly-kicker a.assembly-main');
  assert.equal(link.textContent, 'Sub-assembly of A-2 Reading List');
  assert.equal(parse(link.getAttribute('href'))?.assembly, MAIN_KEY);
  const unlisted = headOf(shown, { main: null });
  assert.equal(unlisted.querySelector('.assembly-main').textContent, 'Sub-assembly of its main Assembly');
  assert.ok(!headOf(logOf(atBuild())).querySelector('.assembly-main'), 'an Assembly that is no sub-assembly links to no main');
  const wave = logOf(atBuild(), { parent: { key: MAIN_KEY, openedBy: 'v1' } });
  assert.ok(!headOf(wave).querySelector('.assembly-main'), "a wave's parent is no main Assembly");
});

test("a sub-assembly its main's return paused says so in its head, with the return's reason", () => {
  const pause = { key: 'z1', cause: 'main', paused: { act: { at: '2026-01-01T11:40:00Z', revision: 4, by: MAIN }, channel: 'page' }, reason: 'The spec misses the import.', main: MAIN_KEY, return: 'r1' };
  const shown = logOf(atBuild({ state: 'paused', pauses: [pause] }), { parent: { key: MAIN_KEY, openedBy: 'v1', task: 't1' } });
  const ending = headOf(shown).querySelector('.assembly-ending').textContent;
  assert.match(ending, /^Paused by its main Assembly's return since /);
  assert.match(ending, /The spec misses the import\./);
});

test('the head shows the size the intent holds, giving where it came from and the reach the agent estimated when pointed at or focused', () => {
  const sized = intent({ size: 'M', source: 'history', reach: { features: 2, requirements: 5, parts: 3, tasks: 1 } });
  const shown = logOf(atBuild({ intent: { block: sized.key, version: sized.version.key } }), { blocks: [sized] });
  const head = headOf(shown);
  assert.equal(shownIn(head, '.assembly-size'), 'Size M');
  assert.equal(head.querySelector('.assembly-size .figure').textContent, 'M');
  assert.deepEqual(given(head, '.assembly-size'), [
    'Size M',
    'Sized by what earlier Assemblies of the repository took',
    'Reach estimated: 2 Features, 5 Requirements, 3 parts of the code, 1 task',
  ]);
  const byReach = intent({ size: 'S', source: 'reach', reach: { features: 1, requirements: 1, parts: 1, tasks: 2 } });
  assert.equal(given(headOf(logOf(atBuild(), { blocks: [byReach] })), '.assembly-size')[1], 'Sized by its reach alone');
  const bySplit = intent({ size: 'L', source: 'split' });
  assert.deepEqual(given(headOf(logOf(atBuild(), { blocks: [bySplit] })), '.assembly-size'), ['Size L', "Sized by its main Assembly's split"]);
});

test('the reach the agent estimated gives its criteria where it holds them, and leaves them out where an earlier loft recorded none', () => {
  const reach = { features: 2, requirements: 5, criteria: 18, parts: 3, tasks: 1 };
  const sized = intent({ size: 'M', source: 'reach', reach });
  assert.equal(given(headOf(logOf(atBuild(), { blocks: [sized] })), '.assembly-size')[2], 'Reach estimated: 2 Features, 5 Requirements, 18 criteria, 3 parts of the code, 1 task');
  const one = intent({ size: 'S', source: 'reach', reach: { ...reach, criteria: 1 } });
  assert.equal(given(headOf(logOf(atBuild(), { blocks: [one] })), '.assembly-size')[2], 'Reach estimated: 2 Features, 5 Requirements, 1 criterion, 3 parts of the code, 1 task');
  const earlier = { ...reach };
  delete earlier.criteria;
  const older = intent({ size: 'M', source: 'reach', reach: earlier });
  assert.equal(given(headOf(logOf(atBuild(), { blocks: [older] })), '.assembly-size')[2], 'Reach estimated: 2 Features, 5 Requirements, 3 parts of the code, 1 task');
});

test('an Assembly whose intent holds no size shows none in its head', () => {
  assert.ok(!headOf(logOf(atBuild(), { blocks: [intent(null)] })).querySelector('.assembly-size'));
  assert.ok(!headOf(logOf(atBuild())).querySelector('.assembly-size'), 'nor one with no intent yet');
});

/** Where a branch stands against its base, `count` commits behind it, as the page server gives it. */
function behindBy(count, more = {}) {
  const commits = Array.from({ length: count }, (_, index) => ({ hash: `c${index}`, subject: `Commit ${index}` }));
  return { base: 'refs/remotes/origin/develop', tip: 't', mergeBase: 'm', level: !count, commits, files: [], nodes: [], touches: false, ...more };
}

test('the head shows how many commits the branch is behind its base only where there are more than zero', () => {
  const head = headOf(logOf(atBuild({ behind: behindBy(3) })));
  assert.equal(shownIn(head, '.assembly-behind'), 'Behind its base by 3 commits');
  assert.equal(head.querySelector('.assembly-behind .figure').textContent, '3');
  assert.deepEqual(given(head, '.assembly-behind'), ['Behind origin/develop by 3 commits']);
  assert.ok(!head.querySelector('.assembly-behind.is-touching'), 'a move that touches nothing is not marked');
  assert.ok(!headOf(logOf(atBuild({ behind: behindBy(0) }))).querySelector('.assembly-behind'), 'level with its base, it shows none');
  assert.ok(!headOf(logOf(atBuild())).querySelector('.assembly-behind'), 'nor where the page server gives no position');
});

test('a number of commits behind that the move touches the Assembly with is marked as touching, and gives the files and spec nodes it touches when pointed at or focused', () => {
  const behind = behindBy(1, {
    touches: true,
    files: [{ path: 'src/shelf.rs', touches: true }, { path: 'src/lend.rs', touches: false }],
    nodes: [
      { key: 'n1', kind: 'criterion', name: 'A book added appears on the shelf.', change: 'changed', touches: true },
      { key: 'n2', kind: 'feature', name: 'Lend a book', change: 'added', touches: false },
    ],
  });
  const head = headOf(logOf(atBuild({ behind })));
  const figure = head.querySelector('.assembly-behind');
  assert.ok(figure.classList.contains('is-touching'));
  assert.ok(figure.querySelector('.touch-mark .icon'), 'a mark the eye sees');
  assert.equal(shownIn(head, '.assembly-behind'), 'Behind its base by 1 commit, touching this Assembly');
  assert.deepEqual(given(head, '.assembly-behind'), [
    'Behind origin/develop by 1 commit',
    'The move touches this Assembly:',
    'File src/shelf.rs',
    'Criterion A book added appears on the shelf.',
  ]);
});

/** The sub-assemblies of a main split in four, as the page server gives them. */
function split() {
  return [
    { number: 1, name: 'Keep a shelf', key: 'k-shelf', short: 'kshelf', branch: 'feat/keep-a-shelf', found: true, state: 'shipped', pull: { number: 8, state: 'merged', url: 'https://forge.example/shelf/pull/8' }, merged: { commit: '3e3e3e3e3e3e3e3e3e3e' } },
    { number: 2, name: 'Share it', key: 'k-share', short: 'kshare', branch: 'feat/share-it', found: true, state: 'paused', station: 'build', stationTitle: 'Build', pausedBy: 'main', pull: { number: 9, state: 'open', url: 'https://forge.example/shelf/pull/9' }, behind: 2 },
    { number: 3, name: 'Lend it', key: 'k-lend', short: 'klend', branch: 'feat/lend-it', found: true, state: 'waits on you', station: 'specify', stationTitle: 'Specify' },
    { number: 4, name: 'Give it away' },
  ];
}

/** The sub-assemblies' rows of the view of a main whose split holds `subs`. */
function rowsOf(subs) {
  const assembly = atBuild({ name: 'Reading List', subAssemblies: subs });
  const view = assemblyView(logOf(assembly), assembly, context());
  return { view, rows: [...view.querySelectorAll('.sub-assemblies > ol > li.sub-assembly')] };
}

test("a main's view lists each sub-assembly of its split by its name between the spec diff and the record, one not yet started as not started", () => {
  const { view, rows } = rowsOf(split());
  const section = view.querySelector('.sub-assemblies');
  assert.equal(section.querySelector('h2').textContent, 'Sub-assemblies');
  assert.equal(section.getAttribute('aria-labelledby'), section.querySelector('h2').id);
  assert.ok(view.querySelector('.document.intent').compareDocumentPosition(section) & Node.DOCUMENT_POSITION_FOLLOWING);
  assert.ok(section.compareDocumentPosition(view.querySelector('.station-record')) & Node.DOCUMENT_POSITION_FOLLOWING);
  assert.deepEqual(rows.map((row) => row.querySelector('.sub-name').textContent), ['Keep a shelf', 'Share it', 'Lend it', 'Give it away']);
  const unstarted = rows[3];
  assert.ok(unstarted.classList.contains('state--not-started'));
  assert.equal(unstarted.querySelector('.standing').textContent, 'not started');
  assert.ok(!unstarted.querySelector('a'), 'one not started leads nowhere');
  const plain = atBuild();
  assert.ok(!assemblyView(logOf(plain), plain, context()).querySelector('.sub-assemblies'), 'an Assembly with no split lists none');
});

test("a sub-assembly not yet started in a main's view reads as ready to start, waiting naming what it waits on, or blocked naming the dropped one and saying what the person does", () => {
  const { rows } = rowsOf([
    { number: 1, name: 'Keep a shelf', key: 'k-shelf', branch: 'feat/keep-a-shelf', found: true, state: 'dropped', dropped: { reason: 'Later.' } },
    { number: 2, name: 'Share it', key: 'k-share', branch: 'feat/share-it', found: true, state: 'at work', station: 'build', stationTitle: 'Build' },
    { number: 3, name: 'Lend it', start: { state: 'ready' } },
    { number: 4, name: 'Give it away', start: { state: 'waiting', on: [2], says: 'It starts once the sub-assembly 2 ("Share it") merges.' } },
    { number: 5, name: 'Sell it', start: { state: 'blocked', on: [1], says: 'It waits on the sub-assembly 1 ("Keep a shelf"), which was dropped.' } },
  ]);
  const [ready, waiting, blocked] = rows.slice(2);
  assert.ok(ready.classList.contains('state--ready'));
  assert.equal(ready.querySelector('.standing').textContent, 'ready to start');
  assert.ok(waiting.classList.contains('state--waiting'));
  assert.equal(waiting.querySelector('.standing').textContent, 'waits for 2. Share it to merge');
  assert.ok(blocked.classList.contains('state--blocked'));
  assert.equal(
    blocked.querySelector('.standing').textContent,
    'blocked: it waits on 1. Keep a shelf, dropped; drop it or have it started',
  );
  for (const row of [ready, waiting, blocked]) assert.ok(!row.querySelector('a'), 'one not started leads nowhere');
});

test("each started sub-assembly in a main's view reads where it stands as the list reads an Assembly, and picking it shows it", () => {
  const { rows } = rowsOf(split());
  assert.deepEqual(
    rows.slice(1, 3).map((row) => row.querySelector('.standing').textContent),
    ["paused by its main Assembly's return at Build", 'waits on you at Specify'],
  );
  assert.ok(rows[2].classList.contains('state--waits-on-you'));
  assert.deepEqual(
    rows.slice(0, 3).map((row) => parse(row.querySelector('a.sub-name').getAttribute('href'))?.assembly),
    ['k-shelf', 'k-share', 'k-lend'],
  );
});

test("a sub-assembly's pull request in a main's view gives its number and its state and links to its address", () => {
  const { rows } = rowsOf(split());
  const pull = rows[1].querySelector('.sub-pull');
  assert.equal(pull.textContent, 'Pull request #9 open');
  const link = pull.querySelector('a');
  assert.equal(link.getAttribute('href'), 'https://forge.example/shelf/pull/9');
  assert.equal(link.getAttribute('target'), '_blank');
  assert.ok(!rows[2].querySelector('.sub-pull'), 'one with no pull request gives none');
});

test("a sub-assembly's pull request whose address is no web address in a main's view links to no script", () => {
  const subs = split();
  subs[1].pull.url = 'javascript:alert(document.domain)';
  const { rows } = rowsOf(subs);
  const link = rows[1].querySelector('.sub-pull a');
  const href = link?.getAttribute('href') ?? '';
  assert.ok(!link || /^https?:\/\//i.test(href), `the pull request links to ${href}`);
});

test("a shipped sub-assembly in a main's view reads as shipped with its merge commit", () => {
  const { rows } = rowsOf(split());
  assert.ok(rows[0].classList.contains('state--shipped'));
  assert.equal(rows[0].querySelector('.standing').textContent, 'shipped, merged as 3e3e3e3e3e');
  assert.equal(rows[0].querySelector('.standing code').textContent, '3e3e3e3e3e');
});

test("a sub-assembly in a main's view gives the number of commits its branch is behind its base where there are any", () => {
  const { rows } = rowsOf(split());
  assert.equal(rows[1].querySelector('.sub-behind').textContent, '2 commits behind its base');
  assert.ok(!rows[2].querySelector('.sub-behind'), 'one level with its base gives none');
  const [one] = rowsOf([{ ...split()[2], behind: 1 }]).rows;
  assert.equal(one.querySelector('.sub-behind').textContent, '1 commit behind its base');
});

test("a sub-assembly in a main's view that no worktree here holds says so, and one the main dropped reads as dropped with its reason", () => {
  const { rows } = rowsOf([
    { number: 1, name: 'Keep a shelf', key: 'k-shelf', branch: 'feat/keep-a-shelf', found: false, why: 'no worktree on `feat/keep-a-shelf` holds it' },
    { number: 2, name: 'Share it', key: 'k-share', branch: 'feat/share-it', found: true, state: 'dropped', dropped: { reason: 'Sharing waits.' } },
  ]);
  assert.equal(rows[0].querySelector('.standing').textContent, 'not found here: no worktree on `feat/keep-a-shelf` holds it');
  assert.equal(rows[1].querySelector('.standing').textContent, 'dropped: Sharing waits.');
});

/**
 * The gap the agent of Keep a shelf raised in the main's Build of `made`, standing on the
 * criterion, with `more`.
 */
function gapIn(made, more = {}) {
  const body = {
    prompt: 'No criterion says in what order the shelf lists its books.',
    header: 'Spec gap',
    options: [
      { label: 'Send back to Specify', recommended: false, detail: '' },
      { label: 'Set aside', recommended: false, detail: '' },
    ],
    multiple: false,
    ownWords: true,
    gap: {
      subAssembly: { number: 1, name: 'Keep a shelf', branch: 'feat/keep-a-shelf' },
      nodes: [{ key: NODES.criterion.key, kind: 'criterion', name: NODES.criterion.name }],
    },
  };
  const gap = block('question', 'order-gap', body, { at: T('12:22'), revision: 36, more });
  gap.stage = made.stages.build.key;
  made.stages.build.blocks.push(gap);
  return gap;
}

test("a gap a sub-assembly raised reads in its main's record with the sub-assembly that found it, and each node it stands on leads to its row of the spec diff", () => {
  const made = delivered();
  const gap = gapIn(made);
  const { shown, asked } = view(made, 'build', 'c5');
  const facts = shown.querySelector(`#block-${gap.id} .gap-facts`);
  assert.equal(heard(facts.querySelector('.gap-raised')), 'Raised by sub-assembly 1, “Keep a shelf”, in its part on feat/keep-a-shelf');
  const nodes = facts.querySelectorAll('ul.gap-nodes[aria-label="Stands on"] > li');
  assert.equal(nodes.length, 1);
  assert.match(heard(nodes[0]), new RegExp(`${NODES.criterion.name}$`));
  nodes[0].querySelector('.node-link').click();
  assert.deepEqual(asked.nodes, [NODES.criterion.key]);
  assert.equal(heard(facts.querySelector('.gap-closure')), 'Open until you answer it.');
});

test("a gap that waits on the person is answered in the main's record as any question that waits is, beside what it stands on", () => {
  const made = delivered();
  const gap = gapIn(made);
  made.log.submissions = [open([gap], T('12:23'))];
  const card = view(made, 'build', 'c5').shown.querySelector(`#block-${gap.id}`);
  assert.ok(card.classList.contains('is-answered-here'));
  const choices = [...card.querySelectorAll(`input[name="here-answer-${gap.id}"]`)];
  assert.deepEqual(choices.map((choice) => /** @type {HTMLInputElement} */ (choice).value), ['Send back to Specify', 'Set aside']);
  assert.ok(card.querySelector('.gap-facts ul.gap-nodes .node-link'), 'what it stands on, beside the form');
});

test('a closed gap says whether the person sent the main back or set the gap aside, who did and when', () => {
  const made = delivered();
  const act = { at: T('12:30'), revision: 38, by: PERSON };
  const words = 'Order them by title.';
  const answer = { key: 'r-gap', labels: ['Set aside'], words, channel: 'page', act };
  const gap = gapIn(made, { answer, responses: [answer], closure: { by: 'set-aside', act, words } });
  const closure = () => view(made, 'build', 'c5').shown.querySelector(`#block-${gap.id} .gap-closure`);
  const aside = closure();
  assert.match(heard(aside), /^Set aside by Ada Reader /);
  assert.equal(aside.querySelector('time').getAttribute('datetime'), T('12:30'));
  assert.match(heard(aside), /: “Order them by title\.”$/);
  gap.closure = { by: 'return', return: made.assembly.returns[0].key, act };
  const back = closure();
  assert.match(heard(back), /^Sent the main back to Specify by Ada Reader /);
  assert.equal(back.querySelector('time').getAttribute('datetime'), T('12:30'));
});

/** The key of the sub-assembly the main's task `importing` is for. */
const IMPORT_KEY = '00000000-0000-7000-8000-00000000cccccc';

/**
 * The delivered Assembly as a main whose task `importing` is for its sub-assembly 1, “Import”, as
 * the page server gives its whole intent: that sub-assembly's two sessions counted 5,000 input
 * tokens and more; and, where `unread`, the counts of its started sub-assembly 2 could not be read.
 * @param {{ unread?: boolean }} [more]
 */
function intentOf({ unread = false } = {}) {
  const made = delivered();
  const { importing } = made.blocks;
  Object.assign(importing.version.body, { subAssembly: 1, subAssemblyKey: IMPORT_KEY });
  made.assembly.subAssemblies = [
    { number: 1, name: 'Import', key: IMPORT_KEY, short: 'cccccc', branch: 'feat/import', found: true, state: 'shipped' },
    { number: 2, name: 'Share it', key: 'k-share', short: 'kshare', branch: 'feat/share', found: false, why: 'no worktree on `feat/share` holds it' },
  ];
  const sessions = [
    { host: 'claude-code', session: 'a7a7a7a7-1111', tokens: counts(3000, 1000, 100, 200) },
    { host: 'claude-code', session: 'b8b8b8b8-2222', tokens: counts(2000, 0, 0, 0) },
  ];
  made.log.tokenSums.intent = {
    tokens: counts(14000, 41000, 3100, 4700),
    counted: true,
    subAssemblies: [{ number: 1, name: 'Import', task: importing.key, from: 'tree', tokens: counts(5000, 1000, 100, 200), stages: [], sessions, agents: [] }],
    ...(unread ? { partial: true, unread: [{ number: 2, name: 'Share it' }] } : {}),
  };
  return made;
}

/** The costs of `made`, as its tokens view shows them. */
function costsOf(made) {
  prefs.set('view', 'tokens');
  return assemblyView(made.log, made.assembly, drawing().context).querySelector('#costs');
}

/** Each row of the costs' breakdown `by`, as the words of each of its cells. */
function costRows(costs, by) {
  return [...costs.querySelectorAll(`tbody[data-by="${by}"] tr:not(.group)`)].map((row) => [...row.cells].map((cell) => cell.textContent));
}

/** The main's task `importing`, for its sub-assembly 1, the second of its Build record. */
function importingRow(made) {
  return [...view(made, 'build', 'c5').shown.querySelectorAll('.task-list > .task-item[data-kind="task"]')][1];
}

test("a main's costs give its whole intent's total, then its own sums and each sub-assembly's in a row of its own by its number and its name, with its four counts", () => {
  const costs = costsOf(intentOf());
  assert.deepEqual([...costs.querySelectorAll('.token-totals dd')].map((count) => count.getAttribute('title')), ['14000', '41000', '3100', '4700']);
  assert.deepEqual(costRows(costs, 'sub-assembly'), [
    ["The main's own", '9.0k', '40k', '3.0k', '4.5k'],
    ['1. Import', '5.0k', '1.0k', '100', '200'],
  ]);
});

test("picking a sub-assembly's row of a main's costs shows the sub-assembly's own costs", () => {
  const costs = costsOf(intentOf());
  const link = /** @type {HTMLAnchorElement} */ (costs.querySelector('tbody[data-by="sub-assembly"] a.sub-costs'));
  assert.equal(parse(link.getAttribute('href'))?.assembly, IMPORT_KEY);
  prefs.set('view', 'timeline');
  link.click();
  assert.equal(prefs.view(), 'tokens', 'the sub-assembly opens at its costs');
});

test("a main's breakdowns by station, cycle, gate, stage, agent, model and session count its own requests alone", () => {
  const own = costsOf(delivered());
  const whole = costsOf(intentOf());
  for (const by of ['station', 'gate', 'stage', 'agent', 'model', 'session']) {
    assert.deepEqual(costRows(whole, by), costRows(own, by), by);
  }
});

test("the tokens in a main Assembly's head are the total of its whole intent", () => {
  const { context } = drawing();
  const tokens = (made) => assemblyHead(made.log, made.assembly, context)[0].querySelector('.assembly-tokens .figure').textContent;
  assert.equal(tokens(delivered()), '57k', 'an Assembly with no split: its own');
  assert.equal(tokens(intentOf()), '63k');
});

test("a main's total that leaves out a sub-assembly whose counts could not be read is marked partial, naming that sub-assembly", () => {
  const costs = costsOf(intentOf({ unread: true }));
  assert.equal(costs.querySelector('.token-coverage').textContent, 'These sums are partial: the counts of sub-assembly 2, “Share it”, could not be read here.');
  assert.equal(costsOf(intentOf()).querySelector('.token-coverage'), null);
});

test("a main's task for a sub-assembly names the sub-assembly and its sessions as who worked on it, and never the main agent", () => {
  const made = intentOf();
  made.blocks.importing.version.body.assignee = MAIN;
  const agent = importingRow(made).querySelector('.task-agent');
  assert.equal(heard(agent.querySelector('.who')), 'Sub-assembly 1. Import');
  assert.equal(heard(agent.querySelector('.sub-sessions')), 'sessions a7a7a7a7, b8b8b8b8');
  assert.doesNotMatch(heard(agent), /main agent/);
});

test("a main's task for a sub-assembly takes the sub-assembly's total, the sum of its row in the main's costs, and never says no tokens were counted", () => {
  const made = intentOf({ unread: true });
  const tokens = () => importingRow(made).querySelector('.task-tokens');
  for (const state of ['active', 'done', 'dropped']) {
    made.blocks.importing.version.body.state = state;
    assert.equal(heard(tokens()).replace(/^Tokens /, '').split(':')[0], '6.3k', state);
    assert.doesNotMatch(heard(tokens()), /no tokens counted/, state);
  }
  // Its sub-assembly's counts not read here say so, and not that none were counted.
  Object.assign(made.blocks.importing.version.body, { subAssembly: 2 });
  assert.equal(heard(tokens()), 'Tokens not read here');
});

/** The main's view that holds its approved spec diff, the version its pin holds, and its approval and intent. */
const MAIN_VIEW = '01a2f000-0000-7000-8000-0000000000e1';
const MAIN_VERSION = '01a2f000-0000-7000-8000-0000000000e2';
const MAIN_SPEC = '01a2f000-0000-7000-8000-0000000000e3';
const MAIN_INTENT = '01a2f000-0000-7000-8000-0000000000e4';

/** The person's approval of the main's intent, and of its spec diff. */
const AGREED = act(T('09:00'), 4, PERSON);
const APPROVED = act(T('09:30'), 9, PERSON);

/** What the sub-assembly Keep a shelf took from its main, as the page server gives it: its part, the criterion it changes. */
function tookPart() {
  const changed = { ...NODES.criterion, change: 'changed' };
  return {
    main: { key: MAIN_KEY, name: 'Reading List', branch: 'feature' },
    approval: { block: MAIN_SPEC, act: APPROVED, channel: 'page', title: 'The reading list', answers: [{ to: 1, metBy: [NODES.criterion.key] }] },
    view: MAIN_VIEW,
    version: MAIN_VERSION,
    stateRoot: 'f00dfeed0123456789',
    criteria: [{ key: NODES.criterion.key, tasks: [] }],
    report: {
      status: { base: { revision: 'develop', commit: '0123456789abcdef', added: [], changed: [changed], removed: [] } },
      graph: { diff: [{ ...changed, words: { before: 'An import drops empty shelves.', after: NODES.criterion.name } }], nodes: [NODES.feature, NODES.requirement, changed], edges: [], decisions: [] },
    },
  };
}

/** A cycle that its acceptance in the main ended, by the person's approval `approved` of the main's block `block`. */
function acceptedEnd(block, approved) {
  return { how: 'accepted', main: MAIN_KEY, block, approval: key(), approved, channel: 'page', act: act(T('10:00'), 1), commits: [] };
}

/**
 * The sub-assembly Keep a shelf at `station`, Specify before it records a view, or Build once its
 * part is accepted, whose Build holds `tasks`, with its intent, as its start copied it from the
 * main, and what it took from its main.
 * @param {{ station?: string, tasks?: any[] }} [options]
 */
function subOf({ station = 'specify', tasks = [] } = {}) {
  const intent = block('approval', 'intent', {
    title: 'Keep a shelf',
    gate: 'intent-agreed',
    markdown: 'Books lie on the floor.',
    html: '<p>Books lie on the floor.</p>',
    aims: [{ number: 1, aim: 'A reader keeps a shelf.', because: 'Readers lose books.' }],
  });
  const at = (id, title, status, blocks) => {
    const made = stage(id, title, status, blocks);
    made.version.body.station = id;
    return made;
  };
  const building = station === 'build';
  const stages = [at('order', 'Intent', 'done', [intent]), at('specify', 'Specify', building ? 'done' : 'active', []), at('build', 'Build', building ? 'active' : 'planned', tasks)];
  const took = tookPart();
  const cycles = [
    { key: 'c1', station: 'order', started: act(T('10:00'), 1), end: acceptedEnd(MAIN_INTENT, AGREED) },
    { key: 'c2', station: 'specify', started: act(T('10:00'), 1), ...(building ? { end: acceptedEnd(MAIN_SPEC, APPROVED) } : {}) },
    ...(building ? [{ key: 'c3', station: 'build', started: act(T('10:30'), 3) }] : []),
  ];
  const passed = (block, at) => ({ state: 'passed', passed: { block, act: at, channel: 'page', main: MAIN_KEY } });
  const assembly = atBuild({
    station,
    cycle: cycles.at(-1).key,
    cycles,
    gates: [
      { id: 'intent-agreed', station: 'order', ...passed(MAIN_INTENT, AGREED) },
      { id: 'spec-approved', station: 'specify', ...(building ? passed(MAIN_SPEC, APPROVED) : { state: 'not reached' }) },
    ],
    specDiff: {
      view: MAIN_VIEW,
      id: 'spec-change',
      version: MAIN_VERSION,
      pinned: false,
      stateRoot: took.stateRoot,
      unchanged: false,
      counts: [{ kind: 'criterion', added: 0, changed: 1, removed: 0 }],
      blastRadius: { changed: [{ key: NODES.criterion.key, kind: 'criterion', label: null, name: NODES.criterion.name }], removed: [], superseded: [], retired: [] },
      answered: { beyond: [], intent: { block: intent.key, version: intent.version.key } },
    },
    took,
    nodes: [NODES.feature, NODES.requirement, NODES.criterion],
  });
  const shown = log(stages);
  shown.yardLog = { ...shown.yardLog, base: 'develop', branch: 'feat/keep-a-shelf', assembly, parent: { key: MAIN_KEY, openedBy: 'v1', task: 't1' } };
  return { log: shown, assembly, stages };
}

/** Where `link` leads: the Assembly and the station. @param {Element | null} link */
function leadsTo(link) {
  const route = parse(link?.getAttribute('href') ?? '');
  return [route?.assembly, route?.station];
}

test("a sub-assembly's intent reads as accepted in the main, with who agreed the main's intent and when, its aims under What it takes, and a link that names the main and shows its intent", () => {
  const card = view(subOf(), 'specify', 'c2').shown.querySelector('.document.intent');
  const state = card.querySelector('.document-state');
  assert.match(state.textContent, /^Accepted in the main /);
  assert.equal(state.querySelector('time').getAttribute('datetime'), T('09:00'));
  assert.equal(card.querySelector('.document-head .actor--person').textContent, PERSON.name);
  const taken = card.querySelector('.intent-points');
  assert.equal(taken.querySelector('h4').textContent, 'What it takes');
  assert.match(taken.textContent, /A reader keeps a shelf\./);
  const link = card.querySelector('a.document-main');
  assert.match(heard(link), /Reading List/);
  assert.deepEqual(leadsTo(link), [MAIN_KEY, 'order']);
  assert.ok(!card.querySelector('.decision-bar'), 'nothing waits on the person');
});

test("a sub-assembly's Specification card holds its part from its start, accepted in the main with who approved the main's spec diff and when, and a link that shows the main's spec diff", () => {
  const card = view(subOf(), 'specify', 'c2').shown.querySelector('.document.spec-diff');
  assert.ok(card, 'shown before the sub-assembly records a view of its own');
  const state = card.querySelector('.document-state');
  assert.match(state.textContent, /^Accepted in the main /);
  assert.equal(state.querySelector('time').getAttribute('datetime'), T('09:30'));
  assert.equal(card.querySelector('.document-head .actor--person').textContent, PERSON.name);
  assert.deepEqual(leadsTo(card.querySelector('a.document-main')), [MAIN_KEY, 'specify']);
  assert.match(heard(card.querySelector('.criteria-list')), /An import keeps empty shelves\./, 'its part, the criterion it changes');
  assert.ok(!card.querySelector('.decision-bar'), 'nothing waits on the person');
});

test("a sub-assembly's Specification card has the panels of an Assembly's spec diff: the intent answered by its own aims, then the Impact and the Scope", () => {
  const card = view(subOf(), 'specify', 'c2').shown.querySelector('.document.spec-diff');
  const panels = [...card.querySelectorAll('.document-whole > .card-panel')];
  assert.deepEqual(
    panels.map((panel) => panel.querySelector('header > h3, :scope > summary').textContent).slice(0, 3),
    ['The intent, answered', 'Impact', 'Scope'],
  );
  const rows = [...card.querySelectorAll('.card-panel.answered .answer-row')];
  assert.equal(rows.length, 1, 'its one aim');
  assert.match(heard(rows[0]), /A reader keeps a shelf\..*An import keeps empty shelves\./);
});

test("where the main's revised spec diff changed a sub-assembly's part, its card shows the part as it stands now and the earlier part among its earlier versions", () => {
  const made = subOf();
  made.assembly.pins = [{ act: act(T('09:40'), 2), view: '01a2f000-0000-7000-8000-0000000000f1', stateRoot: 'beefbeef0123456789' }];
  const card = view(made, 'specify', 'c2').shown.querySelector('.document.spec-diff');
  assert.match(heard(card.querySelector('.criteria-list')), /An import keeps empty shelves\./, 'the part as it stands now');
  const earlier = card.querySelector('details.earlier-versions');
  assert.equal(earlier.querySelector('summary').textContent, '1 earlier version of the specification');
  assert.match(heard(earlier.querySelector('li')), /accepted .*beefbeef01/);
});

test("the records of a sub-assembly's Intent and Specify say that the main accepted them, each with a link to that station of the main", () => {
  const made = subOf({ station: 'build' });
  const facts = (station, cycle) => view(made, station, cycle).shown.querySelector('.station-record .cycle-facts');
  const intent = facts('order', 'c1');
  assert.match(heard(intent), /Ended as accepted in the main Assembly, whose intent Ada Reader agreed, /);
  assert.deepEqual(leadsTo(intent.querySelector('a')), [MAIN_KEY, 'order']);
  const specify = facts('specify', 'c2');
  assert.match(heard(specify), /Ended as accepted in the main Assembly, whose spec diff Ada Reader approved, /);
  assert.deepEqual(leadsTo(specify.querySelector('a')), [MAIN_KEY, 'specify']);
});

test("the record of a sub-assembly's Specify shows the spec-change view it recorded of its part", () => {
  const made = subOf({ station: 'build' });
  const own = block('loft', 'view', { view: 'spec-change', report: tookPart().report, recorded: { commit: 'abcdef0123456789', branch: 'feat/keep-a-shelf', dirty: false, loft: '2.2.1', at: T('10:20') }, base: 'develop', reasons: [] });
  made.stages[1].blocks.push(own);
  own.stage = made.stages[1].key;
  Object.assign(made.assembly.specDiff, { view: own.key, version: own.version.key, pinned: true });
  const record = view(made, 'specify', 'c2').shown.querySelector('.station-record');
  assert.ok(record.querySelector(`#block-${own.id}`), 'the view stands in the record');
});

test("the Scope of a sub-assembly's card lists each criterion of its part with the tasks that build it and how far they are; picking one shows its task, and one its QA proof shows passing reads as proven", () => {
  const work = block('task', 'work', { title: 'Keep empty shelves', state: 'active', serves: [NODES.criterion.key] });
  const made = subOf({ station: 'build', tasks: [work] });
  const { shown, asked } = view(made, 'build', 'c3');
  const row = shown.querySelector(`.document.spec-diff .criteria-list [data-key="${NODES.criterion.key}"]`);
  assert.match(heard(row.querySelector('.built-by')), /Keep empty shelves/);
  assert.ok(row.classList.contains('is-work'), 'its task is at work');
  row.querySelector('.criterion-link').click();
  assert.deepEqual(asked.tasks, [work.key]);
  made.assembly.qa = { checks: [], openIssues: [], proof: { cycle: 'c4', view: 'v', passes: true, criteria: [{ key: NODES.criterion.key, label: null, name: NODES.criterion.name, feature: NODES.feature.key, tests: [{ file: 'tests/shelf.rs', name: 'keeps_empty_shelves' }], rules: [], passes: true }] } };
  Object.assign(work.version.body, { state: 'done' });
  const proven = view(made, 'build', 'c3').shown.querySelector(`.document.spec-diff .criteria-list [data-key="${NODES.criterion.key}"]`);
  assert.ok(proven.classList.contains('is-proven'), proven.className);
});
