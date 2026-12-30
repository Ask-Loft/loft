// The fold at the head of a cycle that a return of issues started: the reason of each rejection
// the return records, then every issue the return names, by its header, its prompt and the
// person's own words, in place of the return's reason.

import { forget, root } from '../../dom.js';

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import * as kept from '../../../../yard-page/drawing/kept.js';
import * as prefs from '../../../../yard-page/prefs.js';
import { delivered, returnFold, view } from '../delivered.js';

beforeEach(() => {
  forget();
  kept.reset();
  prefs.set('view', 'timeline');
});

test("a cycle that a return of issues started shows in that fold, in place of the reason, every issue the return names: its header, its prompt and the person's own words where they gave any", () => {
  const made = delivered();
  made.blocks.failing.answer = { ...made.blocks.failing.answer, words: 'Look at the importer first.' };
  made.assembly.returns[1].issues.push(made.blocks.review.key);
  kept.begin(made.log);
  const shown = view(made, 'build', 'c7').shown;
  root().replaceChildren(shown);
  const fold = returnFold(shown);
  assert.equal(fold?.open, true);
  assert.equal(fold.querySelector(':scope > summary').textContent, 'Prompt for the stage: 2 issues');
  assert.equal(fold.querySelector('.return-reason'), null, 'the issues stand in place of the reason');
  const issues = [...fold.querySelectorAll('li.return-issue')].map((issue) => [...issue.children].map((part) => part.textContent));
  assert.deepEqual(issues, [
    ['Failing tests', 'Two tests fail. Where does the fix belong?', 'Look at the importer first.'],
    ['Empty shelves', 'The import drops empty shelves.'],
  ]);
});

test("a cycle that a return of issues and a rejection started shows the rejection's reason in that fold, above the issues", () => {
  const made = delivered();
  made.assembly.returns[1].rejections = [made.blocks.intent.responses[0].key];
  kept.begin(made.log);
  const shown = view(made, 'build', 'c7').shown;
  root().replaceChildren(shown);
  const fold = returnFold(shown);
  assert.equal(fold.querySelector(':scope > summary').textContent, 'Prompt for the stage: 1 issue');
  const reasons = [...fold.querySelectorAll('.return-reason')].map((reason) => reason.textContent);
  assert.deepEqual(reasons, ['Say who shares it.']);
  assert.ok(fold.querySelector('.return-reason + ol.return-issues'), 'the rejection stands above the issues');
});
