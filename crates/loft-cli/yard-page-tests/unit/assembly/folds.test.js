// The folds of an Assembly's view that the person opens: each stays open while the page draws
// again, at the station shown and at the stations and cycles the person left.

import { forget, root } from '../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../yard-page/kept.js';
import * as prefs from '../../../yard-page/prefs.js';
import { assemblyView } from '../../../yard-page/assembly/record.js';
import { delivered, drawing } from './delivered.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

/** The Assembly's view drawn as the page draws it, at `station` and `cycle` where they are picked. */
function drawn(made, station, cycle) {
  kept.begin(made.log);
  const shown = assemblyView(made.log, made.assembly, drawing({ station, cycle }).context);
  root().replaceChildren(shown);
  return shown;
}

/** Opens `fold` as the person does. */
function opened(fold) {
  fold.open = true;
  fold.dispatchEvent(new Event('toggle'));
}

test('an agreed intent the person showed whole stays whole when a change draws the page again', () => {
  const made = delivered();
  const intent = (shown) => shown.querySelector('.document.intent');
  assert.ok(!intent(drawn(made)).classList.contains('is-whole'), 'shown to its opening');
  intent(drawn(made)).querySelector('.document-toggle').click();
  assert.ok(intent(drawn(made)).classList.contains('is-whole'));
});

test("the earlier versions of the intent and a cycle's commits the person opened stay open when a change draws the page again", () => {
  const made = delivered();
  const versions = (shown) => shown.querySelector('.document.intent details.earlier-versions');
  const commits = (shown) => shown.querySelector('details.cycle-commits');
  opened(versions(drawn(made, 'build', 'c5')));
  opened(commits(drawn(made, 'build', 'c5')));
  const again = drawn(made, 'build', 'c5');
  assert.deepEqual([versions(again).open, commits(again).open], [true, true]);
});

test('the earlier runs of a check the person opened stay open when a change draws the page again', () => {
  const made = delivered();
  const earlier = (shown) => shown.querySelector('.qa-checks details.earlier-runs');
  assert.equal(earlier(drawn(made, 'qa')).open, false);
  opened(earlier(drawn(made, 'qa')));
  assert.equal(earlier(drawn(made, 'qa')).open, true);
});

test('the folds of the stations and cycles of an Assembly that the person left are kept while another is shown, and drawn so again once the person comes back to it', () => {
  const made = delivered();
  const options = (shown) => shown.querySelector(`#block-${made.blocks.review.id} details.fold`);
  opened(options(drawn(made, 'qa')));
  drawn(made, 'build');
  drawn(made, 'qa', 'c6');
  assert.equal(options(drawn(made, 'qa')).open, true, 'back at the cycle it lies in');
});
