// An Assembly on the page: its address, its place in the list of Yard Logs, its head, its line
// and the record of the station picked.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as prefs from '../../../yard-page/prefs.js';
import { format, parse } from '../../../yard-page/route.js';
import {
  RESUMES_ON_PROMPT,
  RESUMES_ON_SESSION,
  controlsOf,
  stationsOf,
} from '../../../yard-page/assembly/assembly.js';
import { assemblyHead } from '../../../yard-page/assembly/head/head.js';
import { assemblyLine } from '../../../yard-page/assembly/line.js';
import { assemblyView } from '../../../yard-page/assembly/record.js';
import { listedAssembly } from '../../../yard-page/shell/listing.js';
import { assemblyName, repositoryList } from '../../../yard-page/shell/repositories.js';
import { MAIN, PERSON, log, stage } from '../fixtures.js';

beforeEach(() => {
  forget();
  prefs.set('view', 'timeline');
});

const LINE = {
  name: 'greenfield',
  stations: [
    { id: 'order', title: 'Intent', ends: 'intent-agreed', roles: [] },
    { id: 'specify', title: 'Specify', ends: 'spec-approved', roles: [] },
    { id: 'build', title: 'Build', opens: 'plan-approved', roles: [] },
    { id: 'qa', title: 'QA', roles: [] },
    { id: 'ship', title: 'Ship', opens: 'ship-approved', roles: [] },
  ],
};

/** An Act of the person at `at` o'clock of the first of January, 2026. */
function by(at, who = PERSON) {
  return { at: `2026-01-01T${at}:00Z`, revision: 1, by: who };
}

/**
 * An Assembly sent back from Build to Specify, at work there in its second cycle, as the page
 * server gives it.
 * @param {object} [more]
 */
function sentBack(more = {}) {
  return {
    key: '00000000-0000-7000-8000-00000000abcdef',
    short: 'abcdef',
    name: 'Shelf',
    line: LINE,
    station: 'specify',
    cycle: 'c4',
    state: 'at work',
    waiting: 0,
    gates: [
      { id: 'intent-agreed', station: 'order', state: 'passed', passed: { act: by('10:30'), channel: 'page' } },
      { id: 'spec-approved', station: 'specify', state: 'not reached' },
      { id: 'plan-approved', station: 'build', state: 'not reached' },
      { id: 'ship-approved', station: 'ship', state: 'not reached' },
    ],
    cycles: [
      { key: 'c1', station: 'order', started: by('10:00', MAIN), end: { how: 'gate', gate: 'intent-agreed', act: by('10:30'), commits: [] } },
      { key: 'c2', station: 'specify', started: by('10:30'), end: { how: 'gate', gate: 'spec-approved', act: by('11:00'), commits: [] } },
      { key: 'c3', station: 'build', started: by('11:00'), end: { how: 'returned', act: by('11:20'), commits: [{}, {}] } },
      { key: 'c4', station: 'specify', started: by('11:20') },
    ],
    pauses: [],
    returns: [{ key: 'r1', from: 'build', to: 'specify', reason: 'The spec misses the import.', returned: { act: by('11:20'), channel: 'page' } }],
    pins: [],
    pulls: [],
    ...more,
  };
}

/** A stage of `station`. */
function stageAt(id, title, station) {
  const made = stage(id, title, 'active', []);
  made.version.body.station = station;
  return made;
}

/** The Yard Log of `assembly`, with a stage of Intent and one of Specify. */
function logOf(assembly) {
  const shown = log([stageAt('order', 'Intent', 'order'), stageAt('specify', 'Specify', 'specify')], {
    tokenSums: { agents: [{ who: 'main agent', model: 'opus' }, { who: 'Explore', model: 'haiku' }, { who: 'main agent', model: 'opus' }] },
  });
  shown.yardLog = { ...shown.yardLog, base: 'develop', branch: 'feat/shelf', assembly };
  return shown;
}

/** The context an Assembly is drawn in. */
function context(more = {}) {
  return {
    tree: '/work/shelf-two',
    branch: 'feat/shelf',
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

/** A listing that holds the Assemblies `entries` of one tree, above a plain Yard Log. */
function listing(entries) {
  return {
    repositories: [
      {
        repository: '/work/shelf',
        trees: [
          {
            tree: '/work/shelf',
            main: true,
            branch: 'main',
            assemblies: entries,
            logs: [{ branch: 'main', inherited: false, title: 'main', closed: false, waiting: 0 }],
          },
        ],
        inherited: 0,
      },
    ],
    waiting: [],
    count: 0,
  };
}

/** An Assembly of the list. */
function entry(branch, assembly) {
  return { key: `key-${branch}`, branch, assembly: { name: branch, short: 'abc123', waiting: 0, ...assembly } };
}

test("an Assembly's address names it by its key, with the station, the cycle and the spec node picked", () => {
  const hash = format({ assembly: 'k1', station: 'build', cycle: 'c3', node: 'n7', stage: 'plan' });
  assert.deepEqual(parse(hash), { assembly: 'k1', station: 'build', cycle: 'c3', node: 'n7', stage: 'plan', block: undefined });
  assert.equal(format({ tree: '/work', branch: 'b', node: 'n7' }), '#tree=%2Fwork&branch=b', 'a plain Yard Log has no spec diff to pick a node in');
  assert.deepEqual(parse('#tree=%2Fwork&branch=b'), { tree: '/work', branch: 'b', stage: undefined, block: undefined });
});

test("the list leads an Assembly's key to the tree and the branch that hold it", () => {
  const found = listedAssembly(listing([entry('feat/two', { state: 'at work' })]), 'key-feat/two');
  assert.deepEqual([found?.tree, found?.branch], ['/work/shelf', 'feat/two']);
  assert.equal(listedAssembly(listing([]), 'key-feat/two'), null);
});

test('an Assembly that several trees of a repository hold is listed once, and opens in the tree on its branch, else in the main worktree', () => {
  const carried = { ...entry('feat/two', { state: 'at work' }), inherited: true };
  const held = (/** @type {any[]} */ ...trees) => ({
    repositories: [{ repository: '/work/shelf', inherited: 0, trees: trees.map(([tree, main, its]) => ({ tree, main, branch: 'b', logs: [], assemblies: [its] })) }],
  });
  const own = held(['/work/other', false, carried], ['/work/shelf', true, carried], ['/work/two', false, entry('feat/two', { state: 'at work' })]);
  assert.equal(repositoryList(own, null).querySelectorAll('.assembly-item').length, 1);
  assert.equal(listedAssembly(own, 'key-feat/two')?.tree, '/work/two');
  const merged = held(['/work/other', false, carried], ['/work/shelf', true, carried]);
  assert.equal(repositoryList(merged, null).querySelectorAll('.assembly-item').length, 1);
  assert.equal(listedAssembly(merged, 'key-feat/two')?.tree, '/work/shelf');
});

test('the Assemblies a repository holds are listed with its plain Yard Logs, each by its name, its state and its station', () => {
  const list = repositoryList(
    listing([
      entry('feat/at-work', { state: 'at work', stationTitle: 'Intent' }),
      entry('feat/waits', { state: 'waits on you', stationTitle: 'Specify', waiting: 2 }),
      entry('feat/paused', { state: 'paused', stationTitle: 'Build', pausedBy: 'interruption' }),
      entry('feat/held', { state: 'paused', stationTitle: 'QA', pausedBy: 'person' }),
      entry('feat/shipped', { state: 'shipped', stationTitle: 'Ship' }),
      entry('feat/dropped', { state: 'dropped', stationTitle: 'Build' }),
    ]),
    null,
  );
  const items = [...list.querySelectorAll('.repository > .logs > .assembly-item')];
  assert.deepEqual(
    items.map((item) => [item.querySelector('.standing').textContent, item.querySelector('.item-station')?.textContent ?? null]),
    [
      ['at work', 'Intent'],
      ['waits on you', 'Specify'],
      ['paused by an interruption', 'Build'],
      ['paused by you', 'QA'],
      ['shipped', null],
      ['dropped', null],
    ],
  );
  assert.equal(items[1].querySelector('.waiting-count').textContent, '2');
  const plain = [...list.querySelectorAll('.repository > .logs > .log-item')];
  assert.deepEqual(plain.map((item) => [item.querySelector('.item-name').textContent, item.querySelector('.item-station')]), [['main', null]]);
  assert.deepEqual(parse(items[0].querySelector('a').getAttribute('href')), {
    assembly: 'key-feat/at-work',
    station: undefined,
    cycle: undefined,
    node: undefined,
    stage: undefined,
    block: undefined,
  });
});

test('an Assembly whose branch its tree is not on reads as where it stands on that branch, with no number of answers', () => {
  const off = { ...entry('feat/shelf', { state: 'waits on you', stationTitle: 'Specify', waiting: 5 }), inherited: true };
  const on = entry('feat/here', { state: 'waits on you', stationTitle: 'Intent', waiting: 1 });
  const items = [...repositoryList(listing([off, on]), null).querySelectorAll('.assembly-item')];
  assert.equal(items[0].querySelector('.standing').textContent, 'waits on you on feat/shelf');
  assert.ok(!items[0].querySelector('.waiting-count'), 'no number of answers the page cannot take');
  assert.equal(items[1].querySelector('.standing').textContent, 'waits on you');
  assert.equal(items[1].querySelector('.waiting-count').textContent, '1');
});

test('a labeled Assembly is named by its label before its name, and one without by its name and short key', () => {
  assert.equal(assemblyName({ name: 'Shelf', short: 'abc123', label: 'A-3' }), 'A-3 Shelf');
  assert.equal(assemblyName({ name: 'Shelf', short: 'abc123' }), 'Shelf abc123');
});

test("the line draws each station with where it stands, its cycles and the returns to it, and each gate where it stands", () => {
  const stations = stationsOf(sentBack());
  assert.deepEqual(
    stations.map((station) => [station.id, station.state, station.cycles.length]),
    [
      ['order', 'done', 1],
      ['specify', 'at work', 2],
      ['build', 'not reached', 1],
      ['qa', 'not reached', 0],
      ['ship', 'not reached', 0],
    ],
  );
  const rail = assemblyLine(stations, 'specify', () => {});
  const marks = [...rail.querySelectorAll('.line-station, .line-gate')].map((item) => item.querySelector('.station-title, .gate-id').textContent);
  assert.deepEqual(marks, ['Intent', 'intent agreed', 'Specify', 'spec approved', 'plan approved', 'Build', 'QA', 'ship approved', 'Ship']);
  assert.deepEqual([...rail.querySelectorAll('.line-gate')].map((gate) => gate.dataset.gate), ['intent-agreed', 'spec-approved', 'plan-approved', 'ship-approved']);
  const current = rail.querySelector('.line-station.is-current');
  assert.equal(current.querySelector('.station-title').textContent, 'Specify');
  assert.equal(current.querySelector('button').getAttribute('aria-current'), 'step');
  assert.equal(current.querySelector('.station-cycles').textContent, '2 cycles');
  assert.match(current.querySelector('.return').textContent, /Sent back from Build: The spec misses the import\./);
  assert.equal(rail.querySelector('.line-station .station-state').textContent, 'done in 30 min');
  const [passed, ...ahead] = rail.querySelectorAll('.line-gate .gate-label .gate-state');
  assert.ok(passed.querySelector('time.gate-when').getAttribute('datetime'), 'the time it was passed');
  assert.equal(passed.querySelector('.gate-who').textContent, 'by Ada Reader');
  assert.deepEqual(ahead.map((gate) => gate.textContent), ['not reached', 'not reached', 'not reached']);
});

test("the Assembly's own station reads as waiting on the person or paused, and a gate that waits reads so", () => {
  const waiting = sentBack({
    state: 'waits on you',
    gates: sentBack().gates.map((gate) => (gate.id === 'spec-approved' ? { ...gate, state: 'waits on you' } : gate)),
  });
  const rail = assemblyLine(stationsOf(waiting), 'specify', () => {});
  assert.equal(rail.querySelector('.line-station.is-current .station-state').textContent, 'waits on you');
  const gate = rail.querySelectorAll('.line-gate')[1];
  assert.equal(gate.querySelector('.gate-id').textContent, 'spec approved');
  assert.equal(gate.querySelector('.gate-state').textContent, 'waits on you');
  const paused = assemblyLine(stationsOf(sentBack({ state: 'paused' })), 'specify', () => {});
  assert.equal(paused.querySelector('.line-station.is-current .station-state').textContent, 'paused');
});

test('a station at work is a spinner that turns only while an agent works, and one that waits on the person an icon of a person', () => {
  const session = { session: 's1', stopped: false, turns: [{ started: 'a' }], subagents: [{ started: 'a', ended: 'b' }] };
  const idle = { ...session, turns: [{ started: 'a', ended: 'b' }] };
  const subagent = { ...session, subagents: [{ started: 'a' }] };
  const drawn = (state, activity) => {
    const assembly = sentBack({ state });
    const view = assemblyView({ ...logOf(assembly), activity }, assembly, context());
    const [tile, title] = ['.line-station.is-current .station-state', '.station-record-title .station-state'].map((at) => {
      const each = view.querySelector(at);
      return [[...each.querySelectorAll('.icon')].map((icon) => icon.getAttribute('class').split('--')[1]), each.classList.contains('is-turning'), each.title, each.querySelector('.sr-only').textContent];
    });
    assert.deepEqual(tile, title, 'the tile and the title alike');
    return tile;
  };
  assert.deepEqual(drawn('at work', [session]), [['working'], true, 'At work', 'at work']);
  assert.deepEqual(drawn('at work', [idle]), [['working'], false, 'At work, with no agent running now', 'at work']);
  assert.equal(drawn('at work', [{ ...session, stopped: true }])[1], false, 'a session that stopped in its turn works no more');
  assert.equal(drawn('at work', [{ ...idle, subagents: [{ started: 'a' }] }])[1], true, 'a subagent works on after the turn');
  assert.deepEqual(drawn('waits on you', [session]), [['person'], false, 'Waits on you', 'waits on you'], 'a turn held open to wait is no work');
  assert.deepEqual(drawn('waits on you', [subagent]), [['person', 'working'], true, 'Waits on you, while a subagent works on', 'waits on you']);
});

test("picking a station calls back with its id, and the station shown is marked as pressed", () => {
  const picked = [];
  const rail = assemblyLine(stationsOf(sentBack()), 'order', (id) => picked.push(id));
  const buttons = [...rail.querySelectorAll('.station-pick')];
  assert.deepEqual(buttons.map((button) => button.getAttribute('aria-pressed')), ['true', 'false', 'false', 'false', 'false']);
  buttons[2].click();
  assert.deepEqual(picked, ['build']);
});

test("the view opens on the Assembly's station, offering each of its cycles and showing its latest with its stages", () => {
  const assembly = sentBack();
  const view = assemblyView(logOf(assembly), assembly, context());
  const record = view.querySelector('.station-record');
  assert.match(record.querySelector('.station-record-title').textContent, /^Specify/);
  const cycles = [...record.querySelectorAll('.cycle-pick')];
  assert.deepEqual(cycles.map((cycle) => [cycle.textContent, cycle.getAttribute('aria-pressed')]), [
    ['Cycle 1', 'false'],
    ['Cycle 2', 'true'],
  ]);
  assert.ok(!record.querySelector('.cycle-facts'), 'a cycle under way has no ending to tell');
  const stages = [...record.querySelectorAll('.station-column .column-stage')].map((each) => each.id);
  assert.deepEqual(stages, ['block-specify'], 'only the stages of the station shown');
});

test('a cycle picked is shown with how it ended, and a station not reached says so', () => {
  const assembly = sentBack();
  const earlier = assemblyView(logOf(assembly), assembly, context({ cycle: 'c2' })).querySelector('.station-record');
  assert.deepEqual(
    [...earlier.querySelectorAll('.cycle-pick')].map((cycle) => cycle.getAttribute('aria-pressed')),
    ['true', 'false'],
  );
  assert.match(earlier.querySelector('.cycle-facts').textContent, /Passed the gate\s+spec approved by Ada Reader/);
  const qa = assemblyView(logOf(assembly), assembly, context({ station: 'qa' })).querySelector('.station-record');
  assert.equal(qa.querySelector('.unreached').textContent, 'Not reached yet.');
});

test("a sub-assembly's cycle that its acceptance in its main ended says so, with who agreed the main's intent", () => {
  const assembly = sentBack();
  const accepted = { how: 'accepted', main: 'm1', block: 'b1', approval: 'a1', approved: by('09:30'), channel: 'page', act: by('10:30', MAIN), commits: [] };
  assembly.cycles[0] = { ...assembly.cycles[0], end: accepted };
  const record = assemblyView(logOf(assembly), assembly, context({ station: 'order', cycle: 'c1' })).querySelector('.station-record');
  assert.match(record.querySelector('.cycle-facts').textContent, /Ended as accepted in the main Assembly, whose intent Ada Reader agreed, /);
});

/**
 * What the head of `assembly` shows, but for its controls.
 * @param {any} assembly
 */
function headOf(assembly) {
  return /** @type {HTMLElement} */ (assemblyHead(logOf(assembly), assembly, context())[0]);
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

/** The words `part` shows before it is pointed at. */
function shownIn(head, part) {
  const copy = head.querySelector(part).cloneNode(true);
  copy.querySelector('[role="tooltip"]')?.remove();
  return copy.textContent;
}

test('the head is a path of the repository and the short key, or the label once there is one, then the name alone', () => {
  const assembly = sentBack();
  const head = headOf(assembly);
  assert.equal(shownIn(head, '.assembly-path'), 'shelf/abcdef/');
  assert.equal(head.querySelector('h1').textContent, 'Shelf');
  assert.ok(head.querySelector('.assembly-path').compareDocumentPosition(head.querySelector('h1')) & Node.DOCUMENT_POSITION_FOLLOWING);
  const labeled = headOf({ ...assembly, label: 'A-3' });
  assert.equal(shownIn(labeled, '.assembly-path'), 'shelf/A-3/');
  assert.equal(labeled.querySelector('h1').textContent, 'Shelf');
});

test('the path of the head gives the tree, the branch and the base branch when pointed at or focused', () => {
  const head = headOf(sentBack());
  assert.deepEqual(given(head, '.assembly-path'), ['Tree shelf-two', 'Branch feat/shelf', 'Cut from develop']);
});

test('the start in the head gives who started the Assembly when pointed at or focused', () => {
  const head = headOf(sentBack());
  assert.deepEqual(given(head, '.assembly-start'), ['Started by main agent']);
});

test('the start in the head is shown with its day, month, year and time of day, even on the day itself', () => {
  const started = new Date();
  const assembly = sentBack();
  assembly.cycles[0] = { ...assembly.cycles[0], started: { ...by('10:00', MAIN), at: started.toISOString() } };
  const time = headOf(assembly).querySelector('.assembly-start time');
  assert.equal(time.getAttribute('datetime'), started.toISOString());
  for (const part of [{ day: 'numeric' }, { month: 'short' }, { year: 'numeric' }]) {
    assert.ok(time.textContent.includes(started.toLocaleDateString([], /** @type {any} */ (part))), time.textContent);
  }
  assert.ok(time.textContent.endsWith(started.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })), time.textContent);
});

test('the repository, the key, the start and the ship in the head each follow an icon of their own', () => {
  const assembly = sentBack({ state: 'shipped', merged: { mergedAt: '2026-01-02T09:00:00Z' }, shippedAt: '2026-01-02T09:00:00Z' });
  const head = headOf(assembly);
  const icons = [...head.querySelectorAll('.icon')];
  assert.deepEqual(icons.map((icon) => icon.getAttribute('class')), ['icon icon--document', 'icon icon--assembly', 'icon icon--start', 'icon icon--shipped']);
  assert.deepEqual(icons.map((icon) => icon.nextSibling.textContent), ['shelf', 'abcdef', 'Started ', 'Shipped ']);
  assert.equal(head.querySelector('.assembly-ship time').getAttribute('datetime'), '2026-01-02T09:00:00Z');
  assert.ok(!headOf(sentBack()).querySelector('.assembly-ship'), 'one at work shows no ship');
});

test("a main Assembly shipped on its sub-assemblies' merges shows in its head when it shipped", () => {
  const shipped = by('14:00');
  const assembly = sentBack({
    state: 'shipped',
    shipped: { act: shipped, subAssemblies: [{ number: 1, name: 'Shelf', ended: 'merged', commit: 'abc1234' }] },
    shippedAt: shipped.at,
  });
  const ship = headOf(assembly).querySelector('.assembly-ship');
  assert.ok(ship.querySelector('.icon--shipped'), 'the ship follows its icon');
  assert.equal(ship.querySelector('time')?.getAttribute('datetime'), shipped.at);
  assert.equal(ship.querySelector('.sr-only')?.textContent, 'Shipped ', 'the word is left to a reader');
});

test("a dropped Assembly's head says who dropped it, when and why, and whether its pull request was closed", () => {
  const assembly = sentBack({
    state: 'dropped',
    dropped: { act: by('12:00'), reason: 'The shelves move to a database.' },
    pulls: [{ key: 'p1', state: 'open' }, { key: 'p2', state: 'closed' }],
  });
  const [text] = assemblyHead(logOf(assembly), assembly, context());
  const ending = text.querySelector('.assembly-ending').textContent;
  assert.match(ending, /^Dropped by Ada Reader /);
  assert.match(ending, /The shelves move to a database\./);
  assert.match(ending, /Its pull request was closed\.$/);
});

test("a paused Assembly's head says who or what paused it, since when and why", () => {
  const assembly = sentBack({
    state: 'paused',
    pauses: [{ key: 'z1', cause: 'person', paused: { act: by('11:40'), channel: 'page' }, reason: 'Lunch first.' }],
  });
  const [text] = assemblyHead(logOf(assembly), assembly, context());
  const ending = text.querySelector('.assembly-ending').textContent;
  assert.match(ending, /^Paused by Ada Reader since /);
  assert.match(ending, /Lunch first\./);
  const interrupted = sentBack({ state: 'paused', interrupted: '2026-01-01T11:39:00Z' });
  const [quiet] = assemblyHead(logOf(interrupted), interrupted, context());
  assert.match(quiet.querySelector('.assembly-ending').textContent, /^Paused by an interruption since /);
});

test('the head offers to pause an Assembly at work or waiting on the person, and to send it back to a station before its own', () => {
  for (const state of ['at work', 'waits on you']) {
    const offered = controlsOf(sentBack({ state }), false);
    assert.deepEqual([offered.pause, offered.resume, offered.note], [true, false, null], state);
    assert.deepEqual(offered.back.map((station) => station.id), ['order'], state);
  }
  const [text] = assemblyHead(logOf(sentBack()), sentBack(), context());
  assert.ok(text.querySelector('#assembly-pause'));
  assert.ok(text.querySelector('#assembly-back'));
  assert.ok(!text.querySelector('#assembly-resume'));
});

test("the head offers to resume only the person's pause, saying an agent carries on once a session prompts it", () => {
  const paused = sentBack({ state: 'paused', pauses: [{ key: 'z1', cause: 'person', paused: { act: by('11:40') } }] });
  const offered = controlsOf(paused, false);
  assert.deepEqual([offered.pause, offered.resume, offered.note], [false, true, RESUMES_ON_PROMPT]);
  assert.match(RESUMES_ON_PROMPT, /agent carries on when a session prompts it/);
  const interrupted = controlsOf(sentBack({ state: 'paused', interrupted: '2026-01-01T11:39:00Z' }), false);
  assert.deepEqual([interrupted.pause, interrupted.resume, interrupted.note], [false, false, RESUMES_ON_SESSION]);
  const [text] = assemblyHead(logOf(paused), paused, context());
  assert.ok(text.querySelector('#assembly-resume'));
  assert.equal(text.querySelector('.hold-note').textContent, RESUMES_ON_PROMPT);
});

test('an Assembly that shipped or was dropped, or read from a branch the tree is not on, offers no control', () => {
  for (const state of ['shipped', 'dropped']) {
    assert.deepEqual(controlsOf(sentBack({ state }), false), { pause: false, resume: false, back: [], note: null }, state);
  }
  assert.deepEqual(controlsOf(sentBack(), true), { pause: false, resume: false, back: [], note: null });
  const inherited = { ...logOf(sentBack()), inherited: true };
  const [text] = assemblyHead(inherited, sentBack(), context());
  assert.ok(!text.querySelector('.assembly-controls'));
});

test('the controls send the pause with its reason, the resume, and a return only with its station and reason', async () => {
  const fetched = globalThis.fetch;
  /** @type {any[]} */
  const posted = [];
  globalThis.fetch = async (path, init) => {
    posted.push({ path, body: JSON.parse(String(init?.body ?? 'null')) });
    return new Response(JSON.stringify({ outcome: 'done', errors: [] }), { status: 200 });
  };
  try {
    const notes = [];
    const where = context({ notify: (text) => notes.push(text) });
    const [text] = assemblyHead(logOf(sentBack()), sentBack(), where);
    document.body.append(text);
    text.querySelector('#assembly-pause').click();
    document.querySelector('#pause-reason').value = 'Lunch first.';
    document.querySelector('#pause-confirm').click();
    await new Promise((settled) => setTimeout(settled, 0));
    assert.deepEqual(posted.at(-1), {
      path: '/api/assembly/pause',
      body: { tree: '/work/shelf-two', branch: 'feat/shelf', reason: 'Lunch first.' },
    });
    text.querySelector('#assembly-back').click();
    document.querySelector('#back-confirm').click();
    await new Promise((settled) => setTimeout(settled, 0));
    assert.equal(posted.length, 1, 'a return was sent without its reason');
    document.querySelector('#back-reason').value = 'The spec misses the import.';
    document.querySelector('#back-confirm').click();
    await new Promise((settled) => setTimeout(settled, 0));
    assert.deepEqual(posted.at(-1).body, {
      tree: '/work/shelf-two', branch: 'feat/shelf', to: 'order', reason: 'The spec misses the import.',
    });
    const paused = sentBack({ state: 'paused', pauses: [{ key: 'z1', cause: 'person', paused: { act: by('11:40') } }] });
    const [held] = assemblyHead(logOf(paused), paused, where);
    held.querySelector('#assembly-resume').click();
    await new Promise((settled) => setTimeout(settled, 0));
    assert.equal(posted.at(-1).path, '/api/assembly/resume');
    assert.deepEqual(notes, ['Paused.', 'Sent back.', 'Resumed.']);
    // Each control records the person's request and nothing more: none reaches an agent.
    assert.ok(posted.every((sent) => sent.path.startsWith('/api/assembly/')), JSON.stringify(posted));
  } finally {
    globalThis.fetch = fetched;
  }
});

/** The dialog the pause and the return ask in. */
function holdDialog() {
  return /** @type {HTMLDialogElement | null} */ (document.querySelector('dialog[data-modal="assembly-hold"]'));
}

test('each of those dialogs offers to cancel, which closes it and records nothing', async () => {
  const fetched = globalThis.fetch;
  /** @type {string[]} */
  const posted = [];
  globalThis.fetch = async (path) => {
    posted.push(String(path));
    return new Response(JSON.stringify({ outcome: 'done', errors: [] }), { status: 200 });
  };
  try {
    const [text] = assemblyHead(logOf(sentBack()), sentBack(), context());
    document.body.append(text);
    for (const [control, field] of [['#assembly-pause', '#pause-reason'], ['#assembly-back', '#back-reason']]) {
      text.querySelector(control).click();
      assert.equal(holdDialog()?.open, true, control);
      document.querySelector(field).value = 'Not now.';
      const cancel = [...holdDialog().querySelectorAll('button')].find((button) => button.textContent === 'Cancel');
      assert.ok(cancel, `${control} offers no Cancel`);
      cancel.click();
      await new Promise((settled) => setTimeout(settled, 0));
      assert.equal(holdDialog().open, false, control);
    }
    assert.deepEqual(posted, []);
  } finally {
    globalThis.fetch = fetched;
  }
});

test("an Assembly paused by an interruption shows the command that resumes the session last active on it in that session's host, from the Assembly's tree, with a prompt to carry on, and offers to copy it", async () => {
  const interrupted = sentBack({ state: 'paused', interrupted: '2026-01-01T11:39:00Z' });
  const shown = logOf(interrupted);
  const codex = { host: 'codex', session: 'codex-session-1', lastEnded: '2026-01-01T11:10:00Z', stopped: true };
  const claude = { host: 'claude-code', session: '7351b0ef-fe9e', lastEnded: '2026-01-01T11:38:00Z', stopped: true };
  // The emulator has no clipboard: the test lends the page one that records what it is given.
  const had = Object.getOwnPropertyDescriptor(navigator, 'clipboard');
  /** @type {string[]} */
  const copied = [];
  Object.defineProperty(navigator, 'clipboard', {
    configurable: true,
    value: { writeText: async (/** @type {string} */ text) => void copied.push(text) },
  });
  const fetched = globalThis.fetch;
  /** @type {string[]} */
  const posted = [];
  globalThis.fetch = async (path) => {
    posted.push(String(path));
    return new Response('{}', { status: 200 });
  };
  try {
    /** @type {string[]} */
    const notes = [];
    shown.activity = [claude, codex];
    const [text] = assemblyHead(shown, interrupted, context({ tree: "/work/Ada's shelf", notify: (/** @type {string} */ note) => notes.push(note) }));
    const command = "cd '/work/Ada'\\''s shelf' && claude --resume 7351b0ef-fe9e 'Read Yard Log and carry on with the Assembly.'";
    assert.equal(text.querySelector('.resume-command').textContent, command);
    assert.ok(!text.querySelector('#assembly-resume'), 'no control records a resume');
    text.querySelector('#assembly-continue').click();
    await new Promise((settled) => setTimeout(settled, 0));
    assert.deepEqual(copied, [command]);
    assert.match(notes.at(-1) ?? '', /^Copied\. /);
    assert.deepEqual(posted, [], 'copying records nothing and starts no agent');
    shown.activity = [codex];
    const [other] = assemblyHead(shown, interrupted, context());
    assert.equal(
      other.querySelector('.resume-command').textContent,
      "cd /work/shelf-two && codex resume codex-session-1 'Read Yard Log and carry on with the Assembly.'",
    );
    for (const activity of [[], [{ ...claude, session: '1; rm -rf ~' }], [{ ...claude, host: 'elsewhere' }]]) {
      shown.activity = activity;
      const [none] = assemblyHead(shown, interrupted, context());
      assert.ok(!none.querySelector('#assembly-continue'), JSON.stringify(activity));
    }
  } finally {
    if (had) Object.defineProperty(navigator, 'clipboard', had);
    else delete (/** @type {any} */ (navigator)).clipboard;
    globalThis.fetch = fetched;
  }
});

test("sending back asks for the return's reason as the prompt for the stage the Assembly goes back to", () => {
  const [text] = assemblyHead(logOf(sentBack()), sentBack(), context());
  document.body.append(text);
  text.querySelector('#assembly-back').click();
  const label = holdDialog()?.querySelector('label[for="back-reason"]');
  assert.match(label?.textContent ?? '', /^Prompt for the stage/);
  assert.equal(holdDialog()?.querySelector('label[for="back-reason"] #back-reason')?.tagName, 'TEXTAREA');
  holdDialog()?.close();
});
