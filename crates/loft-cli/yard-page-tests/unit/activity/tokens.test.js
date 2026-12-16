// The tokens Yard Log took.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { beforeEach, test } from 'node:test';

import { tokensView } from '../../../yard-page/activity/tokens.js';
import { act, log, stage } from '../fixtures.js';

beforeEach(forget);

const counts = (input, cacheRead, cacheWrite, output) => ({ input, cacheRead, cacheWrite, output });

/**
 * The sums the page server gives of two sessions' totals files over the stage `shaping`, where two
 * Explore subagents worked for it.
 * @param {object} [more]
 */
function shown(more = {}) {
  const shaping = stage('shape', 'Shaping', 'active', []);
  const tokenSums = {
    all: counts(101, 1002, 13, 54),
    noStage: counts(20, 0, 0, 5),
    stages: [
      {
        stage: shaping.key,
        tokens: counts(81, 1002, 13, 49),
        agents: [
          { session: 's1', agent: 'a1', type: 'Explore', tokens: counts(20, 60, 0, 6) },
          { session: 's1', agent: 'a2', type: 'Explore', tokens: counts(10, 40, 0, 4) },
        ],
      },
    ],
    submissions: [{ submission: 'sub', tokens: counts(10, 0, 0, 1) }],
    agentsApart: [
      { host: 'claude-code', agent: 'main', model: 'opus', provider: 'anthropic', tokens: counts(71, 902, 13, 44) },
      { host: 'claude-code', agent: 'a1', session: 's1', type: 'Explore', model: 'haiku', provider: 'anthropic', tokens: counts(20, 60, 0, 6) },
      { host: 'claude-code', agent: 'a2', session: 's1', type: 'Explore', model: 'haiku', provider: 'anthropic', tokens: counts(10, 40, 0, 4) },
    ],
    sessions: [
      { host: 'claude-code', session: 's2', firstEnded: '2026-01-01T09:00:00Z', lastEnded: '2026-01-01T09:10:00Z', tokens: counts(1, 2, 3, 4) },
      { host: 'claude-code', session: 's1', firstEnded: '2026-01-01T10:00:00Z', lastEnded: '2026-01-01T10:30:00Z', tokens: counts(100, 1000, 10, 50) },
    ],
    partial: false,
    counted: true,
    ...more,
  };
  const sent = [{ key: 'sub', blocks: [], state: 'answered', changes: [{ what: 'sent', act: act('2026-01-01T10:10:00Z', 2) }] }];
  return log([shaping], { tokenSums, sent });
}

/** The rows of one breakdown, under its group row. @param {string} by @param {Element} [view] */
function body(by, view = tokensView(shown())) {
  return [...view.querySelectorAll(`tbody[data-by="${by}"] tr:not(.group)`)];
}

test('the four counts in all are summed over every totals file', () => {
  const totals = [...tokensView(shown()).querySelectorAll('.token-totals dd')].map((cell) => cell.getAttribute('title'));
  assert.deepEqual(totals, ['101', '1002', '13', '54']);
});

test('each stage has the counts of its requests, and those under no stage are shown apart', () => {
  const rows = body('stage').map((row) => [...row.cells].map((cell) => cell.textContent));
  assert.deepEqual(rows, [
    ['Shaping', '81', '1.0k', '13', '49'],
    ['Explore a1', '20', '60', '0', '6'],
    ['Explore a2', '10', '40', '0', '4'],
    ['Under no stage', '20', '0', '0', '5'],
  ]);
});

test('each session is listed with when its first and last counted requests ended and its counts, the earliest first', () => {
  const rows = body('session');
  assert.deepEqual(rows.map((row) => row.cells[0].querySelector('code').textContent), ['s2', 's1']);
  assert.match(rows[1].cells[0].querySelector('.span').textContent, /.+ – .+/);
  assert.equal(rows[1].cells[1].textContent, '100');
});

test('the main agent and each subagent, by its type and id, have their counts for each model they ran on', () => {
  const rows = body('agent').map((row) => [row.cells[0].textContent, row.cells[0].querySelector('.model').textContent, row.cells[1].textContent]);
  assert.deepEqual(rows, [
    ['Main agent Claude Code · anthropic · opus', ' Claude Code · anthropic · opus', '71'],
    ['Explore a1 Claude Code · anthropic · haiku', ' Claude Code · anthropic · haiku', '20'],
    ['Explore a2 Claude Code · anthropic · haiku', ' Claude Code · anthropic · haiku', '10'],
  ]);
});

/** Each row of the breakdown `by`: the agent it names, its kind of row and whether it bears a subagent's mark. */
function nested(by, view) {
  return body(by, view).map((row) => [row.cells[0].textContent.split(' ')[0], row.className, row.cells[0].querySelector('.subagent > .subagent-mark') !== null]);
}

test('a host’s subagents stand indented beneath its main agent, each with its mark and its shares in the subagents’ color, spent before Yard Log was opened too', () => {
  const each = (host, agent, type) => ({ host, agent, type, model: 'opus', provider: 'unknown', tokens: counts(10, 0, 0, 0) });
  const agents = [each('claude-code', 'a1', 'Explore'), each('codex', 'main'), each('claude-code', 'main'), each('codex', 'c1', 'Review')];
  const view = tokensView(shown({ agentsApart: agents, before: agents }));
  for (const by of ['agent', 'before']) {
    assert.deepEqual(nested(by, view), [
      ['Main', '', false],
      ['Explore', 'within is-subagent', true],
      ['Main', '', false],
      ['Review', 'within is-subagent', true],
    ], by);
  }
  assert.match(css, /\.tokens-table \.within th \{ padding-left: 28px;/);
  assert.match(css, /\.tokens-table \.is-subagent \.share-fill \{ background: var\(--series-subagent\); \}/);
  // Where the main agent has no counted request, its subagent has no row to stand beneath.
  assert.deepEqual(nested('agent', tokensView(shown({ agentsApart: [agents[0]] }))), [['Explore', 'is-subagent', true]]);
});

test('an agent whose provider is unknown is shown with its host and model alone', () => {
  const agentsApart = [{ host: 'codex', agent: 'main', model: 'fixture', provider: 'unknown', tokens: counts(1, 0, 0, 0) }];
  const [row] = body('agent', tokensView(shown({ agentsApart })));
  assert.equal(row.cells[0].textContent, 'Main agent Codex · fixture');
});

test('each submission has the counts of the requests that ended while it was open', () => {
  const rows = body('submission').map((row) => [row.cells[0].textContent.startsWith('Sent'), row.cells[1].textContent]);
  assert.deepEqual(rows, [[true, '10']]);
});

test('the page explains that host-internal requests may be outside reported usage', () => {
  assert.match(tokensView(shown()).querySelector('.tokens-note').textContent, /Requests a host makes inside its own tools may be outside these counts/);
});

test('where no request has been counted, the page says that no tokens have been counted yet', () => {
  const view = tokensView(log([]));
  assert.equal(view.querySelector('.empty').textContent, 'No tokens have been counted yet.');
  assert.ok(!view.querySelector('table'));
});

test('the breakdowns share one table, whose columns are the four counts', () => {
  const view = tokensView(shown());
  assert.equal(view.querySelectorAll('table').length, 1);
  assert.deepEqual([...view.querySelectorAll('thead th')].map((cell) => cell.textContent), ['Input', 'Cache read', 'Cache write', 'Output']);
  assert.deepEqual(
    [...view.querySelectorAll('tbody')].map((group) => [group.dataset.by, group.querySelector('.group').textContent]),
    [
      ['stage', 'By stage'],
      ['session', 'By session'],
      ['agent', 'By agent and model'],
      ['submission', 'While a submission was open'],
    ],
  );
});

test('each measured breakdown count shows its share of the recorded log subtotal', () => {
  const [shaping, , , noStage] = body('stage');
  const share = (cell) => parseFloat(cell.querySelector('.share-fill').style.width);
  assert.equal(share(shaping.cells[1]).toFixed(1), '80.2');
  assert.equal(share(noStage.cells[1]).toFixed(1), '19.8');
  assert.equal(share(shaping.cells[2]), 100);
  assert.equal(share(noStage.cells[2]), 0);
  assert.equal(shaping.cells[1].getAttribute('title'), '81 · 80% of recorded input');
  assert.equal(shaping.cells[1].querySelector('.share').getAttribute('aria-hidden'), 'true');
});

test('beside a stage that subagents counted toward, each subagent’s counts are shown within the stage’s, by its type and id', () => {
  const rows = body('stage');
  const within = rows.filter((row) => row.classList.contains('within'));
  assert.deepEqual(within.map((row) => [...row.cells].map((cell) => cell.textContent)), [
    ['Explore a1', '20', '60', '0', '6'],
    ['Explore a2', '10', '40', '0', '4'],
  ]);
  assert.deepEqual(within.map((row) => rows.indexOf(row)), [1, 2], 'the subagents’ rows follow their stage’s');
});

/** What two agents spent before Yard Log was opened. */
const BEFORE = [
  { host: 'claude-code', agent: 'main', model: 'opus', provider: 'unknown', tokens: counts(400, 9000, 50, 30) },
  { host: 'claude-code', agent: 'a7', session: 's1', type: 'Plan', model: 'opus', provider: 'unknown', tokens: counts(60, 0, 0, 8) },
];

test('what the sessions spent before Yard Log was opened is shown apart beneath the table, for each agent and model, under a heading that says so', () => {
  const view = tokensView(shown({ before: BEFORE }));
  const apart = view.querySelector('.tokens-before');
  assert.ok(view.querySelector('.tokens-table').compareDocumentPosition(apart) & Node.DOCUMENT_POSITION_FOLLOWING, 'beneath the table');
  assert.equal(apart.querySelector('tbody[data-by="before"] .group').textContent, 'Before Yard Log was opened, in none of the counts above');
  assert.deepEqual(body('before', view).map((row) => [...row.cells].map((cell) => cell.textContent)), [
    ['Main agent Claude Code · opus', '400', '9.0k', '50', '30'],
    ['Plan a7 Claude Code · opus', '60', '0', '0', '8'],
  ]);
});

test('what was spent before Yard Log was opened adds to none of the other counts and to no share bar', () => {
  const view = tokensView(shown({ before: BEFORE }));
  const apart = view.querySelector('.tokens-before');
  assert.equal(apart.querySelector('.share'), null);
  assert.deepEqual([...view.querySelectorAll('.token-totals dd')].map((cell) => cell.getAttribute('title')), ['101', '1002', '13', '54']);
  const [main] = view.querySelectorAll('.tokens-table');
  assert.ok(!apart.contains(main));
  assert.equal(main.querySelector('tbody[data-by="before"]'), null);
  assert.equal(body('agent', view)[0].cells[1].textContent, '71');
  assert.equal(tokensView(shown()).querySelector('.tokens-before'), null, 'nothing apart where nothing was spent before');
});

test('where requests were not counted, their number is shown beside the four totals', () => {
  const figure = (notCounted) => tokensView(shown({ notCounted, partial: notCounted > 0 })).querySelector('.token-totals .not-counted');
  assert.equal(figure(0), null);
  assert.deepEqual([figure(1).querySelector('dt').textContent, figure(1).querySelector('dd').textContent], ['Not counted', '1 request']);
  assert.equal(figure(3).querySelector('dd').textContent, '3 requests');
  assert.match(tokensView(shown({ notCounted: 3, partial: true })).querySelector('.token-coverage').textContent, /partial/);
});

/** The sums the page server gives of a Codex totals file whose zero cache writes it holds unavailable. */
function legacyCodex(shaping) {
  const tokens = { input: 10, cacheRead: 100, output: 2 };
  return {
    all: { ...tokens, partial: ['cacheWrite'] },
    noStage: { input: 0, cacheRead: 0, output: 0 },
    stages: [{ stage: shaping.key, tokens, agents: [{ session: 'legacy', agent: 'r1', type: 'review', tokens }] }],
    submissions: [{ submission: 'sub', tokens }],
    agentsApart: [{ host: 'codex', agent: 'r1', session: 'legacy', type: 'review', model: 'fixture', tokens }],
    sessions: [{ host: 'codex', session: 'legacy', tokens }],
    partial: true,
    counted: true,
  };
}

test('cache writes the page server holds unavailable are shown unavailable in every breakdown', () => {
  const shaping = stage('shape', 'Shaping', 'active', []);
  const sent = [{ key: 'sub', blocks: [], state: 'answered', changes: [{ what: 'sent', act: act('2026-01-01T10:10:00Z', 2) }] }];
  const view = tokensView(log([shaping], { tokenSums: legacyCodex(shaping), sent }));
  assert.equal(view.querySelectorAll('.token-totals dd')[2].textContent, 'Unavailable');
  const rows = [...view.querySelectorAll('tbody tr:not(.group)')];
  assert.equal(rows.length, 5);
  for (const row of rows) {
    assert.equal(row.cells[3].textContent, 'Unavailable');
    assert.equal(row.cells[3].querySelector('.share'), null);
  }
});

test('an empty stage uses classified session coverage rather than historical raw zero fields', () => {
  const shaping = stage('shape', 'Unstarted', 'planned', [], { owner: { host: 'codex', session: 'legacy' } });
  for (const classified of [false, true]) {
    const tokenSums = { ...legacyCodex(shaping), stages: [] };
    if (classified) tokenSums.sessions = [{ host: 'codex', session: 'legacy', tokens: counts(10, 100, 0, 2) }];
    const view = tokensView(log([shaping], { tokenSums }));
    const row = view.querySelector('tbody[data-by="stage"] tr:not(.group)');
    assert.equal(row.cells[1].textContent, '0');
    assert.equal(row.cells[3].textContent, classified ? '0' : 'Unavailable');
  }
});

test('the table, the reporting coverage and the note show beneath the summary, and nothing folds', () => {
  const view = tokensView({ ...shown(), activity: [{ host: 'claude-code', session: 's1' }] });
  assert.ok(!view.querySelector('details, summary'), 'the tokens view offers no fold');
  const order = ['.token-totals', '.tokens-table', '.reporting-coverage', '.tokens-note'].map((part) => view.querySelector(part));
  assert.ok(order.every(Boolean));
  order.slice(1).forEach((part, n) => assert.ok(order[n].compareDocumentPosition(part) & Node.DOCUMENT_POSITION_FOLLOWING));
});

test('with no counted request, the summary says so and no table is shown, with no fold to open', () => {
  const view = tokensView(log([], { activity: [{ host: 'claude-code', session: 's1' }] }));
  assert.equal(view.querySelector('.empty')?.textContent, 'No tokens have been counted yet.');
  assert.ok(!view.querySelector('table, details'));
  assert.ok(view.querySelector('.reporting-coverage') && view.querySelector('.tokens-note'));
});

const css = readFileSync(new URL('../../../yard-page/yard.css', import.meta.url), 'utf8');
/** The declarations of the first rule whose selector is exactly `selector`. @param {string} selector */
const rule = (selector) => css.match(new RegExp(`(?:^|\\n)${selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*\\{([^}]*)\\}`))?.[1] ?? '';

test('the four totals are figures in proportional digits, and the table’s counts are right-aligned in digits of one width', () => {
  const view = tokensView(shown());
  assert.deepEqual([...view.querySelectorAll('.token-totals .stat dt')].map((name) => name.textContent), ['Input', 'Cache read', 'Cache write', 'Output']);
  assert.ok(!/tabular-nums/.test(rule('.token-totals dd')), 'the figures keep proportional digits');
  assert.match(rule('.token-totals dd'), /font-size:\s*28px/);
  assert.match(rule('.tokens-table .number'), /text-align:\s*right/);
  assert.match(rule('.tokens-table .number'), /font-variant-numeric:\s*tabular-nums/);
});

test('each share bar is thin, of one blue with a rounded end on a lighter step of that blue, and names its count and share when pointed at', () => {
  assert.match(rule('.share'), /height:\s*4px/);
  assert.match(rule('.share'), /background:\s*var\(--bar-track\)/);
  assert.match(rule('.share-fill'), /background:\s*var\(--bar\)/);
  assert.match(rule('.share-fill'), /border-radius:\s*0 2px 2px 0/);
  const light = css.match(/--bar:\s*(#[0-9a-f]{6});\s*--bar-track:\s*(#[0-9a-f]{6})/);
  assert.deepEqual(light?.slice(1), ['#256abf', '#cde2fb'], 'one ramp: the bar and a lighter step for its track');
  const [shaping] = body('stage');
  assert.equal(shaping.cells[1].getAttribute('title'), '81 · 80% of recorded input');
});

test('the tokens view repeats no heading of the tab that names it, and is named for a reader', () => {
  const view = tokensView(shown());
  const section = view.matches('section.tokens') ? view : view.querySelector('section.tokens');
  assert.ok(section);
  assert.equal(section.querySelector('h1, h2, h3, h4'), null);
  assert.equal(section.getAttribute('aria-label'), 'Tokens');
});
