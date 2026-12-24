// The sidebar: what waits on the person across the Yard Logs, above their list, and the page's title.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as prefs from '../../../yard-page/prefs.js';
import { parse } from '../../../yard-page/route.js';
import * as inherited from '../../../yard-page/answers/inherited.js';
import { repositoryList } from '../../../yard-page/shell/repositories.js';
import { sidebar, title, waitingList, welcome } from '../../../yard-page/shell/trees.js';

beforeEach(() => {
  forget();
  prefs.set('inherited', null);
  prefs.set('repositories', null);
  inherited.forget();
});

/** A listing as the page server gives it. */
function listing(more = {}) {
  return {
    repositories: [
      {
        repository: '/work/shelf',
        trees: [
          {
            tree: '/work/shelf',
            main: true,
            branch: 'feat/shelf',
            logs: [{ branch: 'feat/shelf', inherited: false, title: 'Shelves for two readers', revision: 4, closed: false, waiting: 2 }],
          },
          { tree: '/work/shelf-docs', branch: 'docs', logs: [{ branch: 'docs', inherited: false, title: 'docs', closed: false, waiting: 0 }] },
        ],
        inherited: 51,
      },
    ],
    waiting: [],
    count: 2,
    ...more,
  };
}

test('each repository is named by the top of its main worktree', () => {
  const list = repositoryList(listing(), null);
  const head = list.querySelector('.repository > summary');
  assert.equal(head.querySelector('h2').textContent, 'shelf');
  assert.equal(head.getAttribute('title'), '/work/shelf');
});

test('each listed Yard Log shows its title, or its branch where its title says no more, and gives its branch and worktree to the pointer', () => {
  const items = [...repositoryList(listing(), null).querySelectorAll('.log-item')];
  assert.deepEqual(items.map((item) => item.querySelector('.item-name').textContent), ['Shelves for two readers', 'docs']);
  assert.deepEqual(items.map((item) => item.querySelector('a').getAttribute('title')), ['Shelves for two readers\nfeat/shelf\n/work/shelf', 'docs\n/work/shelf-docs']);
});

test('each listed branch gives the count of its blocks that wait on the person', () => {
  const items = [...repositoryList(listing(), null).querySelectorAll('.log-item')];
  assert.deepEqual(items.map((item) => item.querySelector('.waiting-count')?.textContent ?? null), ['2', null]);
});

test('choosing a listed branch opens its Yard Log at an address of its own that names its tree and branch', () => {
  const list = repositoryList(listing(), null);
  const href = list.querySelector('.log-item a').getAttribute('href');
  assert.deepEqual(parse(href), { tree: '/work/shelf', branch: 'feat/shelf', stage: undefined, block: undefined });
});

test('every open submission is shown above the list, oldest first, with its repository, worktree and branch', () => {
  const waits = waitingList({
    waiting: [
      { repository: '/work/shelf', tree: '/work/shelf', main: true, branch: 'feat/shelf', sent: { at: '2026-01-01T09:00:00Z' }, agent: { session: 's1' }, blocks: ['q1'], asked: [{ id: 'q1', kind: 'question', text: 'Which shelf?' }] },
      { repository: '/work/shelf', tree: '/work/shelf-docs', branch: 'docs', sent: { at: '2026-01-01T10:00:00Z' }, agent: { session: 's2', agent: 'a', agentType: 'Explore' }, blocks: ['p1'] },
    ],
  });
  const items = [...waits.querySelectorAll('.wait-item')];
  assert.deepEqual(items.map((item) => item.querySelector('.branch').textContent), ['feat/shelf', 'docs']);
  assert.equal(items[0].querySelector('.tree').textContent, 'shelf');
  assert.equal(items[1].querySelector('.repository').textContent, 'shelf');
  assert.match(items[0].querySelector('.asked').textContent, /Which shelf\?/);
  assert.match(items[1].querySelector('.sent').textContent, /Sent by Explore at/);
  assert.deepEqual(parse(items[1].querySelector('a').getAttribute('href')).branch, 'docs');
});

test('the whole prompt or title of a block cut short above the list is given while the pointer rests on it', () => {
  const prompt = 'Which shelf takes the oak books? The lower one holds more, but the upper one is drier. Choose before the move.';
  const waits = waitingList({
    waiting: [
      {
        repository: '/work/shelf',
        tree: '/work/shelf',
        main: true,
        branch: 'feature/XYZ-0000_some_very_long_branch_name_without_spaces',
        sent: { at: '2026-01-01T09:00:00Z' },
        agent: { session: 's1' },
        blocks: ['q1', 'p1'],
        asked: [
          { id: 'q1', kind: 'question', text: prompt },
          { id: 'p1', kind: 'plan', text: 'Move the shelves' },
        ],
      },
    ],
  });
  const asked = [...waits.querySelectorAll('.asked > li')];
  assert.deepEqual(
    asked.map((item) => item.getAttribute('title')),
    [prompt, 'Move the shelves'],
  );
  // The text lies in the line that is held to three lines, the kind before it.
  const line = asked[0].querySelector('.asked-line');
  assert.equal(line.querySelector('.kind').textContent, 'question');
  assert.match(line.textContent, /Choose before the move\.$/);
});

test('with no open submission anywhere, nothing is shown above the list', () => {
  assert.ok(!waitingList(listing()));
});

test('the page title gives the count of blocks that wait on the person', () => {
  assert.equal(title(listing()), '(2) Yard');
  assert.equal(title(listing({ count: 0 })), 'Yard');
});

test('the page title names the Yard Log shown, by its Assembly’s name or else by its title, after the count', () => {
  const plain = { yardLog: { title: 'Shelves for two readers' } };
  const assembly = { yardLog: { title: 'feat/shelf', assembly: { name: 'Shelves', short: 'abc123' } } };
  assert.equal(title(listing({ count: 1 }), assembly), '(1) Shelves · Yard');
  assert.equal(title(listing({ count: 0 }), plain), 'Shelves for two readers · Yard');
});

test('with no Yard Log shown, the page title holds the count and the word Yard alone', () => {
  assert.equal(title(listing({ count: 1 }), null), '(1) Yard');
  assert.equal(title(null, null), 'Yard');
});

test('a repository’s main worktree, whose folder is the repository’s own, is named once', () => {
  const list = repositoryList(listing(), null);
  assert.deepEqual([...list.querySelectorAll('.repository > summary h2')].map((each) => each.textContent), ['shelf']);
  assert.ok([...list.querySelectorAll('.log-item')].every((item) => !/shelf-docs|\/work/.test(item.textContent ?? '')), 'no worktree is named in the list');
  const waits = waitingList({
    ...listing(),
    waiting: [
      { repository: '/work/shelf', tree: '/work/shelf', main: true, branch: 'feat/shelf', submission: 's', sent: { at: '2026-01-01T10:00:00Z' }, agent: {}, blocks: ['q1'] },
      { repository: '/work/shelf', tree: '/work/shelf-docs', branch: 'docs', submission: 't', sent: { at: '2026-01-01T10:00:00Z' }, agent: {}, blocks: ['q2'] },
    ],
  });
  const named = [...waits.querySelectorAll('.wait-link')].map((link) => [...link.querySelectorAll('span')].map((span) => span.textContent));
  assert.deepEqual(named, [
    ['feat/shelf', 'shelf'],
    ['docs', 'shelf-docs', 'shelf'],
  ]);
});

test('until the list is read, the sidebar says that the Yard Logs are loading, not that there is none', () => {
  const list = repositoryList(null, null);
  assert.match(list.textContent, /Loading the Yard Logs/);
  assert.doesNotMatch(list.textContent, /No Yard Log yet/);
  assert.match(repositoryList(listing({ repositories: [] }), null).textContent, /No Yard Log yet/);
});

test('until the list is read, the page asks for neither a session nor a choice from the list', () => {
  const shown = welcome(null);
  assert.match(shown.textContent, /Loading the Yard Logs/);
  assert.doesNotMatch(shown.textContent, /Start a session|Choose/);
});

test('with Yard Logs listed and none chosen, the page asks to choose one from the list', () => {
  const shown = welcome(listing());
  assert.equal(shown.querySelector('h2').textContent, 'Choose a Yard Log');
  assert.match(shown.textContent, /Choose one from the list/);
});

test('with no Yard Log served, the page asks for a session rather than a choice from the list', () => {
  const shown = welcome(listing({ repositories: [] }));
  assert.equal(shown.querySelector('h2').textContent, 'Start a session');
  assert.match(shown.textContent, /agent through its Yard adapter/);
  assert.match(shown.textContent, /first write/);
  assert.doesNotMatch(shown.textContent, /Choose one from the list/);
});

test('with no Yard Log served, the page links adapter installation instructions', () => {
  const shown = welcome(listing({ repositories: [] }));
  assert.match(shown.querySelector('a').textContent, /Install a Yard adapter/);
  assert.equal(shown.querySelector('a').getAttribute('href'), 'https://github.com/Ask-Loft/loft#get-started');
});

/** The sidebar drawn from `shown`, folded or open, for the Yard Log `current` in the view `view`. */
function side(shown, { folded = false, current = null, onToggle = () => {} } = {}) {
  return sidebar(shown, current, folded, { onToggle }).filter(Boolean);
}

const SHELF = { tree: '/work/shelf', branch: 'feat/shelf' };

test('open, the sidebar is headed by the button that folds it and the wordmark, above the lists', () => {
  /** @type {boolean[]} */
  const asked = [];
  const [head, lists] = side(listing(), { onToggle: (folded) => asked.push(folded) });
  const button = head.querySelector('button');
  assert.equal(button?.getAttribute('aria-label'), 'Fold the sidebar');
  assert.equal(button?.getAttribute('aria-expanded'), 'true');
  assert.equal(button?.getAttribute('aria-controls'), lists.id);
  assert.ok(button?.compareDocumentPosition(head.querySelector('.wordmark-link')) & Node.DOCUMENT_POSITION_FOLLOWING, 'the wordmark follows the button');
  assert.ok(!lists.hidden);
  assert.ok(lists.querySelector('nav.trees'));
  button?.click();
  assert.deepEqual(asked, [true]);
});

test('the sidebar is headed by Loft’s wordmark, its L apart from the rest of the name, with Yard beside it', () => {
  const [head] = side(listing());
  const mark = head.querySelector('.wordmark-link');
  const word = mark?.querySelector('.wordmark');
  assert.equal(word?.textContent, 'Loft');
  assert.equal(word?.querySelector('.wordmark-initial')?.textContent, 'L');
  assert.equal(word?.childNodes.length, 2, 'the L and the rest of the name, with no space between them');
  assert.equal(mark?.querySelector('.app-name')?.textContent, 'Yard');
  assert.ok(word?.compareDocumentPosition(mark.querySelector('.app-name')) & Node.DOCUMENT_POSITION_FOLLOWING);
  assert.equal(head.textContent, 'LoftYard', 'the head names no other mark');
});

test('folded, the sidebar is a rail of the button that opens it', () => {
  /** @type {boolean[]} */
  const asked = [];
  const parts = side(listing({ count: 0 }), { folded: true, current: SHELF, onToggle: (folded) => asked.push(folded) });
  assert.equal(parts.length, 2, 'the rail holds its head and the hidden lists, and no view');
  const [head, lists] = parts;
  assert.ok(!head.querySelector('.wordmark-link'));
  const button = head.querySelector('button');
  assert.equal(button?.getAttribute('aria-label'), 'Open the sidebar');
  assert.equal(button?.getAttribute('aria-expanded'), 'false');
  assert.ok(button?.querySelector('svg'));
  assert.equal(head.querySelectorAll('button').length, 1);
  assert.ok(lists.hidden);
  button?.click();
  assert.deepEqual(asked, [false]);
});

test('the sidebar is open until the person folds it, and the browser keeps the choice', () => {
  assert.equal(prefs.folded(), false);
  prefs.set('list', 'folded');
  assert.equal(prefs.folded(), true);
  assert.equal(localStorage.getItem('yard.list'), 'folded');
  prefs.set('list', 'open');
  assert.equal(prefs.folded(), false);
});

test('with the sidebar folded, the rail gives the count of blocks that wait on the person, and none while open or while none wait', () => {
  const [folded] = side(listing(), { folded: true });
  assert.equal(folded.querySelector('.waiting-count')?.textContent, '2');
  assert.equal(folded.querySelector('button')?.getAttribute('aria-label'), 'Open the sidebar, 2 wait on you');
  assert.ok(!side(listing())[0].querySelector('.waiting-count'));
  assert.ok(!side(listing({ count: 0 }), { folded: true })[0].querySelector('.waiting-count'));
});

test('the branch of the Yard Log shown is the current entry of the sidebar, and the sidebar lists no view', () => {
  const [, lists] = side(listing(), { current: SHELF });
  const item = lists.querySelector('.log-item.is-current');
  assert.equal(item?.querySelector('a')?.getAttribute('aria-current'), 'page');
  assert.equal(lists.querySelectorAll('.log-item [aria-current]').length, 1);
  assert.ok(!lists.querySelector('[data-view]'), 'no listed branch shows a view');
});

/** The inherited Yard Logs the page server holds in these tests: 51 of them, `old-00` closed last. */
const HELD = Array.from({ length: 51 }, (_, n) => ({
  branch: `old-${String(n).padStart(2, '0')}`,
  title: n === 7 ? 'The reading lamp' : `Old work ${n}`,
  inherited: true,
  closed: true,
  tree: '/work/shelf',
}));

/** A page server stub that answers `/api/inherited` from `HELD`; gives the queries it was asked. */
function serving() {
  /** @type {URLSearchParams[]} */
  const asked = [];
  globalThis.fetch = /** @type {any} */ (
    async (/** @type {string} */ url) => {
      const query = new URL(url, 'http://127.0.0.1:7411').searchParams;
      asked.push(query);
      const filter = (query.get('filter') ?? '').toLowerCase();
      const from = Number(query.get('from') ?? 0);
      const matching = HELD.filter((log) => !filter || `${log.branch} ${log.title}`.toLowerCase().includes(filter));
      const body = { total: matching.length, from, logs: matching.slice(from, from + 50) };
      return { status: 200, text: async () => JSON.stringify(body) };
    }
  );
  return asked;
}

/** Lets the stubbed fetches and the draws after them run. */
const settled = (ms = 0) => new Promise((resolve) => setTimeout(resolve, ms));

/** The fold of the inherited Yard Logs in `list`, whose repository the person opens for it. */
function foldOf(list) {
  const repository = /** @type {HTMLDetailsElement} */ (list.querySelector('details.repository'));
  repository.open = true;
  repository.dispatchEvent(new Event('toggle'));
  return /** @type {HTMLDetailsElement} */ (list.querySelector('details.inherited'));
}

test('each tree lists only its current branch’s Yard Log, and the repository folds the inherited ones beneath their count', async () => {
  const asked = serving();
  const list = repositoryList(listing(), null);
  const fold = foldOf(list);
  assert.equal(fold.querySelector('summary')?.textContent, 'Inherited (51)');
  assert.equal(fold.open, false);
  assert.ok([...list.querySelectorAll('.log-item')].every((item) => !item.classList.contains('is-inherited')));
  await settled();
  assert.equal(asked.length, 0, 'a folded fold fetches nothing');
});

test('opened, the fold lists the inherited Yard Logs 50 at a time, and the browser keeps it open', async () => {
  const asked = serving();
  const fold = foldOf(repositoryList(listing(), parse('#tree=%2Fwork%2Fshelf&branch=old-03')));
  fold.open = true;
  fold.dispatchEvent(new Event('toggle'));
  await settled();
  const items = () => [...fold.querySelectorAll('.inherited-logs .log-item')];
  assert.equal(items().length, 50);
  assert.equal(asked[0].get('repository'), '/work/shelf');
  assert.ok(items().every((item) => item.classList.contains('is-inherited')));
  assert.ok(items()[3].classList.contains('is-current'));
  const more = /** @type {HTMLButtonElement} */ (fold.querySelector('.more-button'));
  assert.equal(more.hidden, false);
  more.click();
  await settled();
  assert.equal(items().length, 51);
  assert.equal(more.hidden, true);
  assert.equal(prefs.getJson('inherited', {})['/work/shelf'], true);
  const again = foldOf(repositoryList(listing(), null));
  assert.equal(again.open, true);
  await settled();
  assert.equal(again.querySelectorAll('.inherited-logs .log-item').length, 51, 'a sidebar drawn again keeps those shown');
  prefs.set('repositories', null);
  const before = asked.length;
  repositoryList(listing(), null);
  await settled();
  assert.equal(asked.length, before, 'a fold out of view in a folded repository fetches nothing');
});

test('the filter lists only the inherited Yard Logs whose branch or title holds its text, whatever its case', async () => {
  const asked = serving();
  prefs.setJson('inherited', { '/work/shelf': true });
  const fold = foldOf(repositoryList(listing(), null));
  await settled();
  const filter = /** @type {HTMLInputElement} */ (fold.querySelector('.inherited-filter'));
  filter.value = 'READING';
  filter.dispatchEvent(new Event('input'));
  await settled(260);
  assert.equal(asked.at(-1)?.get('filter'), 'READING');
  assert.deepEqual([...fold.querySelectorAll('.inherited-logs .branch')].map((each) => each.textContent), ['old-07']);
});

test('a closed Yard Log is listed as closed, and an inherited one as inherited', async () => {
  serving();
  prefs.setJson('inherited', { '/work/shelf': true });
  const fold = foldOf(repositoryList(listing(), null));
  await settled();
  const first = fold.querySelector('.inherited-logs .log-item');
  assert.deepEqual([...(first?.querySelectorAll('.tag') ?? [])].map((tag) => tag.textContent), ['closed', 'inherited']);
});
