// The sidebar down the window's left: every open submission on the machine, oldest first, with its
// repository, worktree and branch, above the list of the Yard Logs the page server serves
// (`repositories.js`). It is headed by Loft's wordmark with Yard beside it, and folds to a rail that
// holds the button that opens it and the count of what waits. Beside it, what the page shows while
// no Yard Log is chosen, and the page's title.

import { h, svg } from '../dom.js';
import { base, when } from '../format.js';
import { actor } from '../agents.js';
import { asSubagent } from '../delegates.js';
import { format } from '../route.js';
import { repaint } from '../drawing/repaint.js';
import { tick } from '../drawing/total.js';
import { loading, repositoriesOf, repositoryList } from './repositories.js';

/**
 * Every open submission of every Yard Log served, oldest first.
 * @param {any} listing
 */
export function waitingList(listing) {
  const waits = listing?.waiting ?? [];
  if (!waits.length) return null;
  return h(
    'section',
    { class: 'everywhere', 'aria-labelledby': 'everywhere-title', parts: true },
    h('h2', { id: 'everywhere-title' }, waits.length === 1 ? 'Waits on you' : `${waits.length} wait on you`),
    h(
      'ol',
      { class: 'wait-list', parts: true },
      waits.map((wait) =>
        h(
          'li',
          { class: 'wait-item' },
          h(
            'a',
            { href: format({ tree: wait.tree, branch: wait.branch }), class: 'wait-link' },
            h('span', { class: 'branch' }, wait.branch),
            h('span', { class: 'tree' }, base(wait.tree)),
            wait.main ? null : h('span', { class: 'repository' }, base(wait.repository)),
          ),
          h(
            'ul',
            { class: 'asked' },
            (wait.asked ?? wait.blocks.map((id) => ({ id }))).map((asked) => {
              // Held to three lines; the whole text shows while the pointer rests on it.
              const text = asked.text || asked.id;
              return h(
                'li',
                { title: text },
                h('span', { class: 'asked-line' }, asked.kind ? h('span', { class: 'kind' }, asked.kind) : null, ' ', text),
              );
            }),
          ),
          h('p', { class: 'sent' }, 'Sent by ', actor(asSubagent(wait.agent, wait.delegate)), ' at ', h('time', { datetime: wait.sent?.at }, when(wait.sent?.at))),
        ),
      ),
    ),
  );
}

/** Loft Web's panel icon, drawn on a square of 16. */
const PANEL = 'M2.5 3h11v10h-11zM6 3v10';

function panelIcon() {
  return svg('svg', { class: 'side-icon', viewBox: '0 0 16 16', width: 18, height: 18, 'aria-hidden': 'true' }, svg('path', { d: PANEL }));
}

/**
 * The sidebar: open, its head holds the button that folds it and Loft's wordmark with Yard beside
 * it, above what waits and the list; folded, it is a rail of the button that opens it, with the
 * count of what waits on the person.
 * @param {any} listing
 * @param {{ tree: string, branch: string } | null} current
 * @param {boolean} folded
 * @param {{ onToggle: (folded: boolean) => void }} actions
 */
export function sidebar(listing, current, folded, { onToggle }) {
  const waiting = listing?.count ?? 0;
  const label = folded ? `Open the sidebar${waiting ? `, ${waiting} wait on you` : ''}` : 'Fold the sidebar';
  const button = h(
    'button',
    {
      type: 'button',
      id: 'side-button',
      class: 'side-button',
      'aria-controls': 'side-lists',
      'aria-expanded': folded ? 'false' : 'true',
      'aria-label': label,
      title: label,
      onclick: () => onToggle(!folded),
    },
    panelIcon(),
    folded && waiting ? h('span', { class: 'waiting-count', 'aria-hidden': 'true' }, String(waiting)) : null,
  );
  const mark = h(
    'a',
    { class: 'wordmark-link', href: '#', 'aria-label': 'Loft Yard: the Yard Logs' },
    h('span', { class: 'wordmark' }, h('span', { class: 'wordmark-initial' }, 'L'), 'oft'),
    h('span', { class: 'app-name' }, 'Yard'),
  );
  return [
    h('div', { class: 'side-head' }, button, folded ? null : mark),
    h('div', { id: 'side-lists', class: 'side-lists', hidden: folded, parts: true }, waitingList(listing), repositoryList(listing, current)),
  ];
}

/**
 * Draws the sidebar into `side` as `sidebar` gives it, where each part that did not change stays;
 * the running times of the rows that stay are brought up to now with it.
 * @param {HTMLElement} side
 * @param {Parameters<typeof sidebar>} shown
 */
export function drawSidebar(side, ...shown) {
  repaint(side, sidebar(...shown));
  tick(side, Date.now());
}

/**
 * What the page shows while no Yard Log is chosen: that the list is loading until it is read; with
 * none served, how to start a session that opens one; otherwise, to choose one from the list.
 * @param {any} listing
 */
export function welcome(listing) {
  if (!listing) return loading();
  if (!repositoriesOf(listing).length) {
    return h(
      'section',
      { class: 'welcome' },
      h('h2', {}, 'Start a session'),
      h(
        'p',
        {},
        'Yard Log is kept by an agent through its Yard adapter. Start a session in a git repository, on the branch of the work, and ask it to plan or build a change: its first write opens the branch’s Yard Log, which is listed here as soon as it is written.',
      ),
      h('p', {}, h('a', { href: 'https://github.com/Ask-Loft/loft#get-started', target: '_blank', rel: 'noopener noreferrer' }, 'Install a Yard adapter for your agent host.')),
    );
  }
  return h(
    'section',
    { class: 'welcome' },
    h('h2', {}, 'Choose a Yard Log'),
    h('p', {}, 'Each branch an agent works on keeps its Yard Log. Choose one from the list to follow it.'),
  );
}

/**
 * The page's title: the count of what waits on the person, then the Yard Log shown, by its
 * Assembly's name or else by its title, where one is shown.
 * @param {any} listing
 * @param {any} [log]
 */
export function title(listing, log) {
  const waiting = listing?.count ?? 0;
  const name = log?.yardLog?.assembly?.name ?? log?.yardLog?.title;
  return `${waiting ? `(${waiting}) ` : ''}${name ? `${name} · ` : ''}Yard`;
}
