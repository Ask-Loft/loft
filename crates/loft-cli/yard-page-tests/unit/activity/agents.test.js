// How the page tells a subagent apart from the main agent that started it, wherever it names the
// agent that acted.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/drawing/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { submissionPanel } from '../../../yard-page/answers/answering.js';
import { timeline } from '../../../yard-page/activity/timeline.js';
import { blocksByKey, decisionsByQuestion } from '../../../yard-page/activity/yard-log.js';
import { waitingList } from '../../../yard-page/shell/trees.js';
import { delivered, view } from '../assembly/delivered.js';
import { EXPLORE, MAIN, PERSON, block, log, open, stage } from '../fixtures.js';

const css = readFileSync(new URL('../../../yard-page/yard.css', import.meta.url), 'utf8');

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

/** A stage owned by `owner`, with a note written by `writer`, as the timeline draws it. @param {object} owner @param {object} writer */
function stageOf(owner, writer) {
  const owned = stage('scan', 'Scan', 'active', [block('note', 'found', { title: 'Found', body: 'It is there.' }, { by: writer })], { owner });
  const shown = log([owned]);
  return timeline(shown, {
    blocks: blocksByKey(shown),
    decisions: decisionsByQuestion(shown),
    marked: new Set(),
    waiting: new Set(),
    order: 'oldest',
    modes: [],
    now: Date.parse('2026-01-01T12:00:00Z'),
  });
}

/** The first task of an Assembly's Build, worked on by `by` with a step of each of `agents`. */
function taskOf(by, agents = []) {
  const made = delivered();
  const { store } = made.blocks;
  store.executions = [{ started: '2026-01-01T12:05:00Z', ended: '2026-01-01T12:20:00Z', by }];
  delete store.version.body.assignee;
  const steps = agents.map((agent) => ({ kind: 'study', host: 'claude-code', session: 's1', started: '2026-01-01T12:05:00Z', seconds: 1, requests: 1, tokens: {}, total: 1, tools: [], programs: [], agent }));
  made.log.taskSteps = [{ task: store.key, tokens: {}, total: steps.length, seconds: 1, requests: 1, work: [], steps }];
  return view(made, 'build', 'c5').shown.querySelector(`#block-${store.id}`);
}

/** What waits on the person, sent by `agent`, in the sidebar and in the panel that answers it. @param {object} agent */
function sentBy(agent) {
  const asked = block('approval', 'plan', { title: 'The plan', scope: 'All of it.' });
  const wait = { repository: '/work/shelf', main: true, tree: '/work/shelf', branch: 'feat/shelf', agent, blocks: ['plan'], sent: { at: '2026-01-01T10:00:00Z' } };
  const panel = submissionPanel({ ...open([asked], '2026-01-01T10:00:00Z', agent).open[0], agent }, [asked], /** @type {any} */ ({}));
  return [waitingList({ waiting: [wait] }).querySelector('.sent'), panel.querySelector('.sent')];
}

test('a subagent’s name stands in the subagents’ color after a mark that says the main agent started it, as a stage’s owner, a block’s writer, a task’s or a step’s agent, and the sender of what waits', () => {
  const drawn = stageOf(EXPLORE, EXPLORE);
  const task = taskOf(EXPLORE, [{ id: 'a1', type: 'Explore' }, undefined]);
  const places = {
    owner: drawn.querySelector('.stage-pane .owner'),
    writer: drawn.querySelector('.block-meta'),
    'agent of a task': task.querySelector('.task-agent'),
    'agent of a step': task.querySelector('.step-agent'),
    'sender, in the sidebar': sentBy(EXPLORE)[0],
    'sender, in the panel': sentBy(EXPLORE)[1],
  };
  for (const [place, named] of Object.entries(places)) {
    const name = named?.querySelector('.subagent');
    assert.ok(name, place);
    assert.match(name.textContent, /Explore/, place);
    const mark = name.firstElementChild;
    assert.equal(mark?.getAttribute('class'), 'subagent-mark', `${place}: the mark comes first`);
    assert.equal(mark?.getAttribute('role'), 'img', place);
    assert.equal(mark?.getAttribute('aria-label'), 'A subagent, which the main agent started', `${place}: what a reader hears`);
    assert.equal(name.getAttribute('title'), 'A subagent, which the main agent started', `${place}: what the pointer shows`);
  }
  assert.match(css, /\.subagent \{[^}]*color: var\(--series-subagent\)/);
});

test('who acted is a badge of an icon and a name, a person’s on a filled ground, an agent’s in an outline and a subagent’s with its mark', () => {
  const badges = [[PERSON, 'person', 'Ada Reader'], [MAIN, 'agent', 'main agent'], [EXPLORE, 'subagent', 'Explore']].map(([writer, kind, name]) => {
    const badge = stageOf(MAIN, writer).querySelector('.block-meta > .actor');
    assert.equal(badge.className.split(' ')[1], `actor--${kind}`);
    assert.equal(badge.querySelector('.who').textContent, name);
    return badge.firstElementChild.getAttribute('class');
  });
  assert.deepEqual(badges, ['icon icon--person', 'icon icon--agent', 'subagent-mark']);
  assert.match(css, /\.actor--person \{[^}]*background: var\(--person\)/);
  assert.doesNotMatch(css.match(/\.actor(?:--agent|--subagent)? \{[^}]*\}/g).join(''), /background/);
});

test('the names of a main agent and of a person carry no mark of a subagent', () => {
  for (const [writer, name] of /** @type {const} */ ([[MAIN, 'main agent'], [PERSON, 'Ada Reader']])) {
    const drawn = stageOf(MAIN, writer);
    assert.equal(drawn.querySelector('.stage-pane .owner').textContent, 'main agent');
    assert.equal(drawn.querySelector('.block-meta .who').textContent, name);
    assert.equal(drawn.querySelector('.subagent, .subagent-mark'), null);
  }
  for (const sent of sentBy(MAIN)) assert.equal(sent.querySelector('.subagent'), null);
  const task = taskOf(MAIN, [undefined, { id: 'a1', type: 'Explore' }]);
  assert.equal(task.querySelector('.task-agent .subagent'), null);
  const [own, handed] = task.querySelectorAll('.step-agent');
  assert.equal(own.querySelector('.subagent'), null);
  assert.ok(handed.querySelector('.subagent'));
});
