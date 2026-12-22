// What the page server's stream asks the page to load again: its own files, and what changed.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { servesOtherFiles, wantedBy } from '../../../yard-page/shell/change.js';

const shown = { tree: '/work/shelf', branch: 'feat/a' };

test('a page server of another version, or with another digest of its page files, serves other files than the one the page first met', () => {
  const first = { loft: '2.4.4', page: 'a1' };
  assert.equal(servesOtherFiles(first, { loft: '2.4.5', page: 'a1' }), true);
  assert.equal(servesOtherFiles(first, { loft: '2.4.4', page: 'b2' }), true);
  assert.equal(servesOtherFiles(first, { loft: '2.4.4' }), true);
  assert.equal(servesOtherFiles(first, { loft: '2.4.4', page: 'a1' }), false);
});

test('the first page server a page meets, and one whose words could not be read, ask for no reload', () => {
  assert.equal(servesOtherFiles(null, { loft: '2.4.4', page: 'a1' }), false);
  assert.equal(servesOtherFiles({ loft: '2.4.4', page: 'a1' }, {}), false);
});

test('a change the page server no longer details loads the listing and the Yard Log shown', () => {
  assert.deepEqual(wantedBy({ all: true }, shown), { listing: true, log: true });
  assert.deepEqual(wantedBy({ trees: true, logs: [] }, shown), { listing: true, log: true });
});

test('only the sessions of the Yard Log shown changing loads it and not the listing', () => {
  const change = { logs: [{ tree: '/work/shelf', branch: 'feat/a', log: false }] };
  assert.deepEqual(wantedBy(change, shown), { listing: false, log: true });
});

test('another Yard Log changing loads the listing and not the Yard Log shown', () => {
  const change = { logs: [{ tree: '/work/shelf', branch: 'feat/b', log: true }] };
  assert.deepEqual(wantedBy(change, shown), { listing: true, log: false });
  const sessions = { logs: [{ tree: '/work/shelf', branch: 'feat/b', log: false }] };
  assert.deepEqual(wantedBy(sessions, shown), { listing: false, log: false });
});

test('with no Yard Log shown a change of one loads only the listing', () => {
  const change = { logs: [{ tree: '/work/shelf', branch: 'feat/a', log: true }] };
  assert.deepEqual(wantedBy(change, null), { listing: true, log: false });
});
