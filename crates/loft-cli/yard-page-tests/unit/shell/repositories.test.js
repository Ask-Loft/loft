// The list of Yard Logs: a fold for each repository, the running Yard Logs first in it, and each with
// its total time.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as prefs from '../../../yard-page/prefs.js';
import { repositoryList } from '../../../yard-page/shell/repositories.js';
import { tick } from '../../../yard-page/drawing/total.js';

const NOW = Date.parse('2026-01-05T12:00:00Z');

beforeEach(() => {
  forget();
  prefs.set('repositories', null);
});

/** A plain Yard Log of the list, on the branch `branch`, opened at `openedAt`. */
function plain(branch, openedAt, more = {}) {
  return { key: `key-${branch}`, branch, title: branch, inherited: false, closed: false, waiting: 0, openedAt, running: false, lastAt: openedAt, ...more };
}

/** An Assembly of the list, on the branch `branch`, started at `startedAt`. */
function assembly(branch, startedAt, more = {}, entry = {}) {
  return plain(branch, startedAt, { assembly: { name: branch, short: 'abc123', state: 'at work', stationTitle: 'Order', waiting: 0, startedAt, ...more }, ...entry });
}

/** A repository whose main worktree holds `assemblies` and one worktree for each of `logs`. */
function repository(path, assemblies, logs, inherited = 0) {
  const trees = logs.map((log, index) => ({ tree: index ? `${path}-${log.branch}` : path, main: !index, branch: log.branch, assemblies: index ? [] : assemblies, logs: [log] }));
  return { repository: path, inherited, trees: trees.length ? trees : [{ tree: path, main: true, branch: 'main', assemblies, logs: [] }] };
}

/** The list of `repositories`, with the Yard Log `current` shown, as it reads at `NOW`. */
function listOf(repositories, current = null) {
  return repositoryList({ repositories, waiting: [], count: 0 }, current, NOW);
}

/** The names of the Yard Logs of `list` in their order. */
function names(list) {
  return [...list.querySelectorAll('.item-name')].map((each) => each.textContent);
}

const at = (/** @type {number} */ day, hour = 0) => `2026-01-0${day}T${String(hour).padStart(2, '0')}:00:00Z`;

test('a repository’s Yard Logs are folded until the person opens it, and the browser keeps which are open', () => {
  const shown = [repository('/work/shelf', [], [plain('one', at(1))]), repository('/work/lamp', [], [plain('two', at(1))])];
  const folds = () => /** @type {HTMLDetailsElement[]} */ ([...listOf(shown).querySelectorAll('details.repository')]);
  const [shelf] = folds();
  assert.deepEqual(folds().map((fold) => fold.open), [false, false]);
  shelf.open = true;
  shelf.dispatchEvent(new Event('toggle'));
  assert.deepEqual(folds().map((fold) => fold.open), [true, false]);
  assert.deepEqual(prefs.getJson('repositories', {}), { '/work/shelf': true });
  shelf.open = false;
  shelf.dispatchEvent(new Event('toggle'));
  assert.deepEqual(folds().map((fold) => fold.open), [false, false]);
});

test('a repository’s head gives its name, the directory it lies in, the number of Yard Logs running and the count that waits', () => {
  const running = assembly('run', at(3), { waiting: 2 }, { running: true });
  const list = listOf([repository('/home/reader/work/shelf', [running], [plain('one', at(1), { running: true, waiting: 1 }), plain('two', at(1))]), repository('/lamp', [], [plain('three', at(1))])]);
  const heads = [...list.querySelectorAll('.repository > summary')].map((head) =>
    ['h2', '.repository-place', '.running-count', '.waiting-count'].map((part) => head.querySelector(part)?.textContent ?? null),
  );
  assert.deepEqual(heads, [
    ['shelf', '/home/reader/work', '2 running', '3'],
    ['lamp', '/', null, null],
  ]);
});

test('a repository whose trees hold no Yard Log has no block', () => {
  const bare = repository('/work/bare', [], []);
  const shelf = repository('/work/shelf', [], [plain('one', at(1))]);
  const carried = repository('/work/carried', [], [], 2);
  const heads = [...listOf([bare, shelf, carried]).querySelectorAll('.repository > summary h2')].map((each) => each.textContent);
  assert.deepEqual(heads, ['shelf', 'carried']);
  assert.match(listOf([bare]).textContent ?? '', /No Yard Log yet/);
});

test('the block of the repository that holds the Yard Log shown is marked, folded or open', () => {
  const shown = [repository('/work/shelf', [], [plain('one', at(1))]), repository('/work/lamp', [], [plain('two', at(1))])];
  const marked = () => [...listOf(shown, { tree: '/work/lamp', branch: 'two' }).querySelectorAll('.repository')].map((fold) => [fold.classList.contains('is-current'), fold.querySelector('summary')?.getAttribute('aria-current') ?? null]);
  assert.deepEqual(marked(), [[false, null], [true, 'true']]);
  prefs.setJson('repositories', { '/work/lamp': true });
  assert.deepEqual(marked(), [[false, null], [true, 'true']]);
});

test('the Yard Logs with a running session come first, and the latest started first in each part', () => {
  const list = listOf([
    repository(
      '/work/shelf',
      [assembly('old-run', at(1), {}, { running: true }), assembly('new-rest', at(5)), assembly('old-rest', at(2))],
      [plain('new-run', at(4), { running: true }), plain('mid-rest', at(3))],
    ),
  ]);
  assert.deepEqual(names(list), ['new-run', 'old-run abc123', 'new-rest abc123', 'mid-rest', 'old-rest abc123']);
});

test('a Yard Log with a running session is marked as running', () => {
  const list = listOf([repository('/work/shelf', [assembly('run', at(2), {}, { running: true })], [plain('also', at(1), { running: true }), plain('rest', at(1))])]);
  const marks = [...list.querySelectorAll('.logs > li')].map((item) => [item.classList.contains('is-running'), item.querySelector('.running-dot')?.getAttribute('aria-label') ?? null]);
  assert.deepEqual(marks, [[true, 'Running'], [true, 'Running'], [false, null]]);
  assert.equal(list.querySelectorAll('.logs > li')[1].querySelector('.standing')?.textContent, 'running');
});

test('at the right of each Yard Log stands its total time, beneath the station of an Assembly under way', () => {
  const list = listOf([repository('/work/shelf', [assembly('run', at(5, 9), { stationTitle: 'Build' }, { running: true })], [plain('rest', at(4), { lastAt: '2026-01-04T00:45:00Z' })])]);
  const sides = [...list.querySelectorAll('.item-side')].map((side) => [...side.children].map((each) => each.textContent));
  assert.deepEqual(sides, [['Build', '3 h'], ['45 min']]);
});

test('the time of a running Yard Log grows to now where it stands, and that of one at rest stays', () => {
  const list = listOf([repository('/work/shelf', [], [plain('run', at(5, 11), { running: true, lastAt: undefined }), plain('rest', at(5, 9), { lastAt: at(5, 11) })])]);
  const times = [...list.querySelectorAll('.total')];
  assert.deepEqual(times.map((each) => each.textContent), ['1 h', '2 h']);
  tick(list, NOW + 25 * 60_000);
  assert.deepEqual(times.map((each) => each.textContent), ['1 h 25 min', '2 h']);
  assert.deepEqual([...list.querySelectorAll('.total')], times, 'the times stand where they did');
});

test('the time of a running Yard Log that holds no text is told all the same as time passes', () => {
  const list = listOf([repository('/work/shelf', [], [plain('run', at(5, 11), { running: true })])]);
  list.querySelector('.total [data-start]').replaceChildren();
  tick(list, NOW);
  assert.equal(list.querySelector('.total').textContent, '1 h');
});

test('a total time of a day or more is given in days and hours', () => {
  const list = listOf([
    repository('/work/shelf', [], [
      plain('days', at(1), { lastAt: at(4, 4) }),
      plain('day', at(1), { lastAt: at(2) }),
      plain('hours', at(1), { lastAt: '2026-01-01T23:59:00Z' }),
    ]),
  ]);
  assert.deepEqual([...list.querySelectorAll('.total')].map((each) => each.textContent).sort(), ['1 d', '23 h 59 min', '3 d 4 h']);
});

test('a Yard Log that does not read is listed without a time', () => {
  const list = listOf([repository('/work/shelf', [], [{ branch: 'broken', inherited: false, error: { message: 'no' } }])]);
  assert.equal(list.querySelector('.item-name')?.textContent, 'broken');
  assert.equal(list.querySelector('.tag--danger')?.textContent, 'does not read');
  assert.ok(!list.querySelector('.total'));
});
