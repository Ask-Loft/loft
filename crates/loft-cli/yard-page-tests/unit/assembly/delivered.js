// An Assembly that went through every station, as the page server gives it with its Yard Log: its
// intent agreed at its second version; its spec diff approved, sent back from Build and approved
// again; Build's plan, tasks and runs; QA's proof, checks, findings and issues, one sent back to
// Build; and Ship's request, pull request, merge and publish. The tests of the station records
// and of the costs draw it.

import { assemblyView } from '../../../yard-page/assembly/record.js';
import { EXPLORE, MAIN, PERSON, key, log, stage } from '../fixtures.js';

export const LINE = {
  name: 'greenfield',
  stations: [
    { id: 'order', title: 'Intent', ends: 'intent-agreed', roles: [] },
    { id: 'specify', title: 'Specify', ends: 'spec-approved', roles: [] },
    { id: 'build', title: 'Build', opens: 'plan-approved', roles: [] },
    { id: 'qa', title: 'QA', roles: [] },
    { id: 'ship', title: 'Ship', opens: 'ship-approved', roles: [] },
  ],
};

/** A time of the first of January, 2026. @param {string} hhmm */
export const T = (hhmm) => `2026-01-01T${hhmm}:00Z`;

/** An Act at `hhmm` in `revision`. */
function act(hhmm, revision, by = MAIN) {
  return { at: T(hhmm), revision, by };
}

/** The person's verdict, given on the page. */
function verdict(given, hhmm, revision, reason) {
  return { key: key(), verdict: given, channel: 'page', act: act(hhmm, revision, PERSON), ...(reason ? { reason } : {}) };
}

/** The four counts. */
export function counts(input, cacheRead, cacheWrite, output, more = {}) {
  return { input, cacheRead, cacheWrite, output, ...more };
}

/**
 * A block of `kind` with a version for each of `versions`, each `[time, revision, body]`, and the
 * person's `responses`, the last its outcome, or a question's answer.
 */
function versioned(kind, id, versions, responses = [], more = {}) {
  const made = versions.map(([hhmm, revision, body], index) => ({ key: key(), number: index + 1, act: act(hhmm, revision), body }));
  const last = responses.at(-1);
  const counted = last ? { [kind === 'question' ? 'answer' : 'outcome']: last } : {};
  return { key: key(), id, kind, version: made.at(-1), versions: made, versionCount: made.length, responses, reached: 99, ...counted, ...more };
}

/** When the stage of each station started and ended, across the station's cycles. */
const SPANS = { order: ['10:00', '10:30'], specify: ['10:30', '11:55'], build: ['11:00', '13:30'], qa: ['12:40', '14:00'], ship: ['14:00', '14:30'] };

/** A stage of `station` holding `blocks`, owned by the main agent over the time of its station's cycles. */
function stageAt(id, title, station, blocks, more = {}) {
  const made = stage(id, title, 'done', blocks);
  made.version.body.station = station;
  const [started, ended] = SPANS[station];
  return Object.assign(made, { owner: MAIN, times: { started: T(started), ended: T(ended) } }, more);
}

/** A run of a check. */
function run(check, hhmm, revision, state, exit, seconds, summary) {
  return { key: key(), check, started: act(hhmm, revision), state, ended: T(hhmm), exit, seconds, summary };
}

/** The spec nodes the fixture's tasks serve, with the Requirement between them, as the page server gives them. */
export const NODES = {
  feature: { key: '01a2f000-0000-7000-8000-000000000001', kind: 'feature', label: 'F-9', name: 'Keep a shelf', parent: null },
  requirement: { key: '01a2f000-0000-7000-8000-000000000003', kind: 'requirement', label: 'RQ-30', name: 'The shelf keeps what is imported.', parent: '01a2f000-0000-7000-8000-000000000001' },
  criterion: { key: '01a2f000-0000-7000-8000-000000000002', kind: 'criterion', label: null, name: 'An import keeps empty shelves.', parent: '01a2f000-0000-7000-8000-000000000003' },
};

const RECORDED = { commit: 'abcdef0123456789', branch: 'feat/shelf', dirty: false, loft: '2.2.1', at: T('10:50') };

/** A `spec-change` view's body, of a diff that adds a criterion. */
function specChange(name) {
  const report = {
    status: { base: { revision: 'develop', commit: '0123456789abcdef', added: [{ kind: 'criterion', label: null, name }], changed: [], removed: [] } },
    graph: { nodes: [], decisions: [], edges: [] },
  };
  return { view: 'spec-change', report, recorded: RECORDED, base: 'develop', reasons: [] };
}

/** The station records' blocks, by name. */
function blocks() {
  const intent = versioned(
    'approval',
    'intent',
    [
      ['10:05', 2, { title: 'Shelf', gate: 'intent-agreed', html: '<p>Readers keep a shelf.</p>' }],
      ['10:20', 4, { title: 'Shelf', gate: 'intent-agreed', html: '<p>Readers keep a shelf of books.</p><p>They share it by a link.</p>' }],
    ],
    [verdict('rejected', '10:10', 3, 'Say who shares it.'), verdict('approved', '10:30', 5)],
  );
  const storage = versioned(
    'question',
    'storage',
    [['10:35', 6, { prompt: 'Where is the shelf kept?', header: 'Storage', options: [{ label: 'Locally', recommended: true, detail: '' }, { label: 'Remotely', recommended: false, detail: '' }], multiple: false, ownWords: false, roles: ['architect'] }]],
    [{ key: key(), labels: ['Locally'], channel: 'page', act: act('10:40', 7, PERSON) }],
  );
  const local = versioned('decision', 'keep-local', [
    ['10:41', 8, { title: 'Keep the shelf locally', consequence: 'No server is needed.', question: storage.key, takenBy: PERSON, bearsOn: [NODES.feature.key] }],
  ]);
  const format = versioned('decision', 'import-format', [
    ['10:42', 8, { title: 'Import as CSV', consequence: 'Spreadsheets export it.', takenBy: { ...EXPLORE, agentType: 'Plan', agent: 'a2', model: 'claude-opus-5-5' }, bearsOn: [NODES.criterion.key] }],
  ]);
  const why = versioned('note', 'why', [['10:45', 8, { title: 'The import format matters', html: '<p>Readers move shelves.</p>' }]]);
  const view = versioned('loft', 'spec-change', [
    ['10:50', 9, specChange('A shelf lists its books.')],
    ['11:45', 29, specChange('An import keeps empty shelves.')],
  ]);
  const spec = versioned(
    'approval',
    'spec',
    [
      ['10:55', 10, { title: 'The spec diff', gate: 'spec-approved', html: '<p>See the diff.</p>' }],
      ['11:50', 30, { title: 'The spec diff', gate: 'spec-approved', html: '<p>See the diff, with the import.</p>' }],
    ],
    [verdict('approved', '11:00', 11), verdict('approved', '11:55', 31)],
  );
  const plan = versioned('plan', 'plan', [['11:58', 32, { title: 'Build the shelf', gate: 'plan-approved', html: '<p>Three tasks.</p>' }]], [verdict('approved', '12:00', 33)]);
  const store = versioned('task', 'store', [['12:05', 34, { title: 'Store the shelf', state: 'done', serves: [NODES.feature.key, NODES.criterion.key], commit: '1111111111aaaaaa', assignee: MAIN }]], [], {
    executions: [{ started: T('12:05'), ended: T('12:20'), assignee: MAIN, by: MAIN }],
  });
  const importing = versioned('task', 'import', [['12:21', 35, { title: 'Import a shelf', state: 'open', serves: [NODES.criterion.key] }]], [], {
    executions: [{ started: T('12:21'), ended: T('12:25'), assignee: EXPLORE, by: EXPLORE }],
  });
  const asked = versioned('question', 'csv-header', [
    ['12:24', 36, { prompt: 'Does the CSV carry a header?', header: 'CSV header', options: [{ label: 'Yes', recommended: true, detail: '' }], multiple: false, ownWords: false }],
  ]);
  const sync = versioned('task', 'sync', [['12:26', 37, { title: 'Sync shelves', state: 'dropped', serves: [] }]]);
  return { intent, storage, local, format, why, view, spec, plan, store, importing, asked, sync };
}

/** QA's runs, issues and findings. */
function qaBlocks() {
  const failed = run('cargo nextest run', '12:45', 41, 'failed', 101, 300, 'Two tests fail.');
  const passed = run('cargo nextest run', '13:35', 47, 'passed', 0, 240, 'Every test passes.');
  const failing = versioned(
    'question',
    'failing-tests',
    [['12:51', 42, { prompt: 'Two tests fail. Where does the fix belong?', header: 'Failing tests', options: [{ label: 'QA', recommended: false, detail: '' }, { label: 'Build', recommended: true, detail: '' }], multiple: false, ownWords: false, issue: { run: failed.key } }]],
    [{ key: key(), labels: ['Build'], channel: 'page', act: act('13:10', 45, PERSON) }],
    { closure: { by: 'run', run: passed.key } },
  );
  const review = versioned(
    'question',
    'empty-shelves',
    [['13:40', 48, { prompt: 'The import drops empty shelves.', header: 'Empty shelves', options: [{ label: 'QA', recommended: true, detail: '' }], multiple: false, ownWords: false, issue: { review: 'The import drops empty shelves.' } }]],
    [{ key: key(), labels: ['QA'], channel: 'page', act: act('13:41', 49, PERSON) }],
    { closure: { by: 'task', task: 'fix-task', commit: '2222222222bbbbbb' } },
  );
  const findings = versioned('loft', 'findings', [
    ['13:45', 50, { view: 'findings', report: { check: { errors: [], findings: [{ rule: 'LQ-005', severity: 'info', message: 'The text may hold more than one statement.', path: 'spec/a.yaml', line: 7, change: 'introduced', subjects: [{ key: 'n1' }] }], resolved: [], baseline: { revision: 'develop' } }, nodes: {} }, recorded: RECORDED, reasons: [] }],
  ]);
  return { failed, passed, failing, review, findings };
}

/** The Assembly's cycles, with the figures a read adds to each. */
function cycles(returns) {
  const people = [{ name: PERSON.name, email: PERSON.email }];
  const figures = (atWork, waiting, paused, revisions) => ({ atWork, waiting, paused, revisions, people, decisions: { person: 0, agent: 0 } });
  const commit = { hash: '5555555555eeeeee', subject: 'Store the shelf', author: 'Ada Reader', at: T('12:20'), files: [{ path: 'src/shelf.rs', added: 40, removed: 3 }, { path: 'tests/shelf.rs', added: 12, removed: 0 }] };
  return [
    { key: 'c1', station: 'order', started: act('10:00', 1), end: { how: 'gate', gate: 'intent-agreed', act: act('10:30', 5, PERSON), commits: [] }, ...figures(1200, 600, 0, 4) },
    { key: 'c2', station: 'specify', started: act('10:30', 5, PERSON), end: { how: 'gate', gate: 'spec-approved', act: act('11:00', 11, PERSON), commits: [] }, ...figures(1500, 300, 0, 6) },
    { key: 'c3', station: 'build', started: act('11:00', 11, PERSON), end: { how: 'returned', return: returns[0].key, act: act('11:20', 20, PERSON), commits: [] }, ...figures(1200, 0, 0, 8) },
    { key: 'c4', station: 'specify', started: act('11:20', 20, PERSON), end: { how: 'gate', gate: 'spec-approved', act: act('11:55', 31, PERSON), commits: [] }, ...figures(1800, 300, 0, 11) },
    { key: 'c5', station: 'build', started: act('11:55', 31, PERSON), end: { how: 'stage', act: act('12:40', 40), commits: [commit] }, ...figures(2100, 120, 300, 9) },
    { key: 'c6', station: 'qa', started: act('12:40', 40), end: { how: 'returned', return: returns[1].key, act: act('13:10', 45, PERSON), commits: [] }, ...figures(1500, 300, 0, 5) },
    { key: 'c7', station: 'build', started: act('13:10', 45, PERSON), end: { how: 'stage', act: act('13:30', 46), commits: [] }, ...figures(1200, 0, 0, 1) },
    { key: 'c8', station: 'qa', started: act('13:30', 46), end: { how: 'stage', act: act('14:00', 56), commits: [] }, ...figures(1500, 300, 0, 5) },
    { key: 'c9', station: 'ship', started: act('14:00', 56), end: { how: 'merged', act: act('14:30', 58), commits: [] }, ...figures(600, 0, 0, 2) },
  ];
}

/** The sums of tokens the page server gives the Assembly. */
function tokenSums(made, sent) {
  const c = counts;
  return {
    counted: true,
    partial: false,
    all: c(9000, 40000, 3000, 4500),
    stages: [{ stage: made.order.key, tokens: c(1000, 4000, 300, 500), agents: [] }],
    noStage: c(0, 0, 0, 0),
    cycles: ['c1', 'c2', 'c3', 'c4', 'c5', 'c6', 'c7', 'c8', 'c9'].map((cycle, index) => ({ cycle, tokens: c(1000 + index, 4000, 300, 500) })),
    stations: [
      { station: 'order', tokens: c(1000, 4000, 300, 500) },
      { station: 'specify', tokens: c(2003, 8000, 600, 1000) },
      { station: 'build', tokens: c(3012, 12000, 900, 1500) },
      { station: 'qa', tokens: c(2012, 8000, 600, 1000) },
      { station: 'ship', tokens: c(1008, 4000, 300, 500) },
    ],
    gates: [
      { gate: 'intent-agreed', tokens: c(700, 3000, 200, 300) },
      { gate: 'spec-approved', tokens: c(1400, 6000, 400, 600) },
    ],
    rounds: [
      { gate: 'intent-agreed', round: 1, tokens: c(300, 1000, 100, 100) },
      { gate: 'intent-agreed', round: 2, tokens: c(400, 2000, 100, 200) },
      { gate: 'spec-approved', round: 1, tokens: c(600, 3000, 200, 300) },
      { gate: 'spec-approved', round: 2, tokens: c(800, 3000, 200, 300) },
    ],
    noGate: c(6900, 31000, 2400, 3600),
    tasks: [{ task: made.store.key, tokens: c(1200, 5000, 400, 600) }],
    noTask: c(7800, 35000, 2600, 3900),
    nodes: [
      { node: NODES.feature.key, tokens: c(1200, 5000, 400, 600) },
      { node: NODES.criterion.key, tokens: c(1200, 5000, 400, 600) },
    ],
    agents: [
      { who: 'main agent', host: 'claude-code', model: 'claude-opus-5-5', provider: 'anthropic', tokens: c(8000, 36000, 2700, 4000) },
      { who: 'Explore', host: 'claude-code', type: 'Explore', model: 'claude-haiku-5-5', provider: 'anthropic', tokens: c(1000, 4000, 300, 500) },
    ],
    agentsApart: [
      { host: 'claude-code', agent: 'main', model: 'claude-opus-5-5', provider: 'anthropic', tokens: c(8000, 36000, 2700, 4000) },
      { host: 'claude-code', agent: 'a1', session: 's1', type: 'Explore', model: 'claude-haiku-5-5', provider: 'anthropic', tokens: c(1000, 4000, 300, 500) },
    ],
    sessions: [{ host: 'claude-code', session: 's1', firstEnded: T('10:01'), lastEnded: T('14:30'), tokens: c(9000, 40000, 3000, 4500) }],
    submissions: [{ submission: sent.key, tokens: c(50, 200, 0, 20) }],
    others: { cacheWrite5m: 2000, cacheWrite1h: 1000, webSearches: 2, tools: [{ tool: 'Bash', calls: 12 }, { tool: 'Read', calls: 30 }] },
  };
}

/**
 * The Yard Log of an Assembly that went through every station, with the Assembly and its blocks.
 */
export function delivered() {
  const made = blocks();
  const qa = qaBlocks();
  const order = stageAt('order', 'Intent', 'order', [made.intent]);
  const specify = stageAt('specify', 'Specify', 'specify', [made.storage, made.local, made.format, made.why, made.view, made.spec]);
  const build = stageAt('build', 'Build', 'build', [made.plan, made.store, made.importing, made.asked, made.sync], {
    runs: [run('cargo clippy', '12:30', 38, 'passed', 0, 60, 'Clean.')],
  });
  build.version.body.checks = ['cargo clippy'];
  const check = stageAt('qa', 'QA', 'qa', [qa.failing, qa.review, qa.findings], { runs: [qa.failed, qa.passed] });
  check.version.body.checks = ['cargo nextest run'];
  const ship = versioned('approval', 'ship', [['13:58', 55, { title: 'Ship the shelf', gate: 'ship-approved', html: '<p>Ready.</p>' }]], [verdict('approved', '14:00', 56)]);
  const shipping = stageAt('ship', 'Ship', 'ship', [ship]);
  const returns = [
    { key: key(), from: 'build', to: 'specify', reason: 'The spec misses the import.', returned: { act: act('11:20', 20, PERSON), channel: 'page' } },
    { key: key(), from: 'qa', to: 'build', reason: 'Fix the failing tests.', issues: [qa.failing.key], returned: { act: act('13:10', 45, PERSON), channel: 'page' } },
  ];
  const assembly = {
    key: '01a2f000-0000-7000-8000-00000000abcdef',
    short: 'abcdef',
    name: 'Shelf',
    label: 'A-1',
    labeledNodes: [{ node: NODES.feature.key, label: 'F-9' }, { node: NODES.criterion.key, label: 'AC-40' }],
    published: true,
    line: LINE,
    station: 'ship',
    cycle: 'c9',
    state: 'shipped',
    waiting: 0,
    gates: LINE.stations.flatMap((station) => [station.ends ?? station.opens].filter(Boolean).map((id) => ({ id, station: station.id, state: 'passed' }))),
    specDiff: {
      view: made.view.key,
      id: 'spec-change',
      version: made.view.versions[1].key,
      pinned: true,
      stateRoot: 'f00dfeed0123456789',
      commit: 'c0ffee0123456789',
      unchanged: false,
      counts: [
        { kind: 'feature', added: 1, changed: 0, removed: 0 },
        { kind: 'criterion', added: 2, changed: 1, removed: 1 },
      ],
      blastRadius: {
        changed: [{ key: 'n-old', kind: 'criterion', label: 'AC-7', name: 'Books list by title.' }],
        removed: [{ key: 'n-gone', kind: 'criterion', label: 'AC-8', name: 'Books list by author.' }],
        superseded: [{ key: 'd-old', label: 'ADR-2', name: 'Keep shelves on a server', by: { key: 'd-new', label: null, name: 'Keep the shelf locally' } }],
        retired: [{ key: 'd-ret', kind: 'decision', label: 'ADR-3', name: 'Sync nightly' }],
      },
    },
    nodes: [NODES.feature, NODES.requirement, NODES.criterion],
    figures: {
      specDiffs: [
        { view: made.view.key, stateRoot: 'aaaa0123456789', counts: [] },
        { view: made.view.key, stateRoot: 'f00dfeed0123456789', counts: [], grew: [NODES.criterion] },
      ],
    },
    cycles: cycles(returns),
    pauses: [
      {
        key: key(),
        cause: 'person',
        paused: { act: act('12:10', 37, PERSON), channel: 'page', recordedBy: MAIN },
        reason: 'Lunch.',
        resumed: { act: act('12:15', 38, PERSON), channel: 'terminal', recordedBy: { host: 'claude-code', session: 's2resumed' }, model: 'claude-opus-5-5' },
      },
    ],
    returns,
    pins: [],
    pulls: [{ key: key(), act: act('14:10', 57), request: ship.key, url: 'https://forge.example/shelf/pull/12', number: 12, state: 'merged', commit: '3333333333cccccc' }],
    merged: { act: act('14:30', 58), commit: '4444444444dddddd', mergedAt: T('14:25'), source: 'forge' },
    shippedAt: T('14:25'),
    qa: {
      checks: [{ check: 'cargo nextest run', passed: true, run: qa.passed.key }],
      openIssues: [],
      proof: {
        cycle: 'c8',
        view: qa.findings.key,
        passes: false,
        criteria: [
          { key: NODES.criterion.key, label: null, name: NODES.criterion.name, feature: NODES.feature.key, tests: [{ file: 'crates/shelf/tests/import.rs', name: 'an_import_keeps_empty_shelves' }], rules: [], passes: true },
          { key: 'n-lists', label: null, name: 'A shelf lists its books.', feature: NODES.feature.key, tests: [], rules: [], passes: false, unverified: 'Checked by hand.' },
        ],
      },
    },
  };
  const submission = (block, hhmm, revision, answered) => ({
    key: key(),
    agent: MAIN,
    state: 'answered',
    blocks: [block.key],
    changes: [{ what: 'sent', act: act(hhmm, revision) }, { what: 'answered', act: act(...answered, PERSON) }],
  });
  const sent = submission(made.intent, '10:20', 4, ['10:30', 5]);
  const shown = log([order, specify, build, check, shipping], {
    sent: [
      submission(made.intent, '10:05', 2, ['10:10', 3]),
      sent,
      submission(made.spec, '10:55', 10, ['11:00', 11]),
      submission(made.spec, '11:50', 30, ['11:55', 31]),
      submission(made.plan, '11:58', 32, ['12:00', 33]),
      submission(ship, '13:58', 55, ['14:00', 56]),
    ],
    tokenSums: tokenSums({ ...made, order }, sent),
    consultationSums: {
      stages: [{ stage: specify.key, counts: { specReads: 3, codeReads: 5, otherReads: 0, loftReads: 2, specEdits: 1, codeEdits: 0 }, estimate: {}, codeEditsBeforeSpec: 0 }],
    },
    activity: [{ host: 'claude-code', session: 's1', subagents: [{ agent: 'a1', type: 'Explore', started: T('10:36'), ended: T('10:39'), stage: specify.key }] }],
  });
  shown.yardLog = { ...shown.yardLog, format: 'yardlog/3', base: 'develop', branch: 'feat/shelf', assembly };
  return { log: shown, assembly, blocks: { ...made, ...qa, ship }, stages: { order, specify, build, check, shipping } };
}

/**
 * The same Assembly before Ship is reached, at work at QA's second cycle, with a delivery step
 * that QA wrote in Ship's stage, the block `pushing`.
 */
export function atQa() {
  const made = delivered();
  const { assembly, stages } = made;
  const pushing = versioned('task', 'pushing', [['13:55', 54, { title: 'Open the pull request', state: 'open', serves: [] }]]);
  stages.shipping.blocks.push(pushing);
  stages.shipping.version.body.status = 'planned';
  assembly.cycles = assembly.cycles.slice(0, -1);
  delete assembly.cycles.at(-1).end;
  Object.assign(assembly, { station: 'qa', cycle: 'c8', state: 'at work', pulls: [], published: false });
  delete assembly.merged;
  delete assembly.shippedAt;
  delete assembly.label;
  return { ...made, blocks: { ...made.blocks, pushing } };
}

/** The context an Assembly's view is drawn in, recording what its controls ask for. */
export function drawing(more = {}) {
  const asked = { waiting: [], costs: [], cycles: [], stations: [], nodes: [], tasks: [], blocks: [] };
  const context = {
    tree: '/work/shelf',
    branch: 'feat/shelf',
    last: null,
    now: Date.parse(T('15:00')),
    width: 960,
    refresh: () => {},
    notify: () => {},
    onView: () => {},
    onPick: () => {},
    onStation: (station) => asked.stations.push(station),
    onCycle: (cycle) => asked.cycles.push(cycle),
    onWaiting: (block) => asked.waiting.push(block),
    onCosts: (cycle) => asked.costs.push(cycle),
    onNode: (node) => asked.nodes.push(node),
    onTask: (task) => asked.tasks.push(task),
    onBlock: (block) => asked.blocks.push(block),
    place: { repository: '/work/shelf', main: false },
    ...more,
  };
  return { context, asked };
}

/**
 * The view of the Assembly `made` drawn at `station` and `cycle`, in a context that holds `more`,
 * with what its controls asked for.
 */
export function view(made, station, cycle, more = {}) {
  const { context, asked } = drawing({ station, cycle, ...more });
  return { shown: assemblyView(made.log, made.assembly, context), asked };
}

/** The fold of the return that started the cycle `shown` shows, where a return started it. */
export function returnFold(shown) {
  return shown.querySelector('.cycle-head details.cycle-return');
}

/** The words of `part` as a reader hears them, each run of spaces as one. @param {Element} part */
export const heard = (part) => part.textContent.replace(/\s+/g, ' ').trim();
