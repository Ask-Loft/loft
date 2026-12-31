// The notice of a session's events that are not recorded, above every view of its Yard Log and
// above an Assembly's line, so that no count reads as complete that leaves events out.

import { forget } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as prefs from '../../../yard-page/prefs.js';
import { logView } from '../../../yard-page/activity/log.js';
import { when } from '../../../yard-page/format.js';
import { delivered, view } from '../assembly/delivered.js';
import { log, stage } from '../fixtures.js';

const SESSION = '5f1c2d3e-aaaa-bbbb-cccc-000000000000';

/** What the page server gives of 57 events of a running session, with `more` over it. */
const lacking = (more = {}) => ({
  host: 'claude-code',
  session: SESSION,
  events: 57,
  requests: 40,
  since: '2026-01-01T10:00:00Z',
  reason: 'the page server answered 503.',
  stopped: false,
  ...more,
});

beforeEach(() => {
  forget();
  prefs.set('view', null);
});

/** The Yard Log view chosen, drawn of a log that lacks the events `unposted` tells of. */
function drawn(unposted) {
  return logView(log([stage('s', 'S', 'active', [])], { unposted }), {
    tree: '/work/shelf',
    branch: 'feat/shelf',
    last: null,
    now: Date.parse('2026-01-01T12:00:00Z'),
    width: 960,
    refresh: () => {},
    notify: () => {},
    onView: () => {},
    onPick: () => {},
  });
}

test('events not recorded are told of with their session, their number, the model requests among them, since when and why', () => {
  const notice = drawn([lacking()]).querySelector('.banner--unposted');
  const since = when('2026-01-01T10:00:00Z');
  assert.equal(
    notice.textContent,
    `Not recorded since ${since}: 57 events of the Claude Code session 5f1c2d3e, 40 model requests among them. The last try to post them failed: the page server answered 503. The tokens and the activity shown here leave them out. The Loft plugin goes on trying.`,
  );
  assert.equal(notice.querySelector('code').getAttribute('title'), SESSION);
  assert.equal(notice.querySelector('time').getAttribute('datetime'), '2026-01-01T10:00:00Z');
});

test('the events of a session that has stopped are told of as lost', () => {
  const notice = drawn([lacking({ stopped: true, events: 1, requests: 1 })]).querySelector('.banner--unposted');
  assert.match(notice.textContent, /: 1 event of the .*, 1 model request among them\./);
  assert.match(notice.textContent, /leave them out\. The session has stopped, so they are lost\.$/);
  assert.doesNotMatch(notice.textContent, /goes on trying/);
});

test('every view of the Yard Log shows the notice of each session above it, and none where every event was recorded', () => {
  for (const each of ['timeline', 'gantt', 'tokens', 'consultation']) {
    prefs.set('view', each);
    const shown = drawn([lacking(), lacking({ host: 'codex', session: 'other' })]);
    assert.equal(shown.querySelectorAll('.banners .banner--unposted').length, 2, each);
    assert.ok(shown.firstElementChild.matches('.banners'), each);
    assert.ok(!drawn([]).querySelector('.banner--unposted'), each);
  }
});

test('an Assembly shows the notice once, above its line', () => {
  const made = delivered();
  made.log.unposted = [lacking()];
  for (const station of [undefined, 'specify']) {
    const { shown } = view(made, station);
    const notices = [...shown.querySelectorAll('.banner--unposted')];
    assert.equal(notices.length, 1);
    assert.ok(notices[0].compareDocumentPosition(shown.querySelector('.assembly-line')) & Node.DOCUMENT_POSITION_FOLLOWING);
  }
});
