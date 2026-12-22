// The person's own words for a question: chosen by typing them or by a press on those kept, and
// not chosen once they hold no text.
import { forget, root } from '../dom.js';
import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';
import { acceptRecommendations, choose, readyToSend, say, toSend } from '../../../yard-page/answers/answers.js';
import { submissionPanel } from '../../../yard-page/answers/answering.js';
import { question } from '../fixtures.js';

beforeEach(forget);
const where = { tree: '/work/shelf', branch: 'feat/shelf', refresh() {}, notify() {} };
const words = q => `#words-${q.id}`;
const saved = () => JSON.parse(localStorage.getItem('yard.draft.own') ?? '{}');
const isChosen = (panel, q) => panel.querySelector(words(q)).classList.contains('is-chosen');
function draw(q, draft) {
  if (draft) localStorage.setItem('yard.draft.own', JSON.stringify(draft));
  const panel = submissionPanel({ key: 'own', state: 'open', blocks: [q.key], sent: q.version.act }, [q], where);
  root().replaceChildren(panel);
  return panel;
}
function edit(panel, q, value) {
  const input = panel.querySelector(words(q));
  input.value = value;
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

test('typing chooses the own words in place of the option chosen, without replacing the field', () => {
  const q = question('shelf', ['Red', 'Blue']);
  const panel = draw(q);
  panel.querySelector('input[value="Red"]').click();
  const input = panel.querySelector(words(q));
  input.focus();
  input.value = 'Teal';
  input.setSelectionRange(2, 2);
  input.dispatchEvent(new Event('input', { bubbles: true }));
  assert.ok(isChosen(panel, q));
  assert.equal(panel.querySelector('input[value="Red"]').checked, false);
  assert.deepEqual([saved()[q.key].labels, saved()[q.key].ownWordsSelected], [[], true]);
  assert.equal(document.activeElement, input);
  assert.equal(panel.querySelector(words(q)), input);
  assert.equal(input.selectionStart, 2);
});

test('an option chosen keeps the text typed and sends none of it, and a press on the text chooses it again', () => {
  const q = question('shelf', ['Red', 'Blue']);
  const draft = choose(say({}, q, 'Teal'), q, 'Blue');
  assert.deepEqual([draft[q.key].ownWordsSelected, draft[q.key].words], [false, 'Teal']);
  assert.deepEqual(toSend(draft, [q]), [{ block: q.key, labels: ['Blue'] }]);
  const panel = draw(q, draft);
  panel.querySelector(words(q)).click();
  assert.ok(isChosen(panel, q));
  assert.equal(panel.querySelector('input[value="Blue"]').checked, false);
  assert.deepEqual(toSend(saved(), [q]), [{ block: q.key, labels: [], words: 'Teal' }]);
  panel.querySelector('input[value="Red"]').click();
  assert.ok(!isChosen(panel, q));
  assert.equal(panel.querySelector(words(q)).value, 'Teal');
  assert.deepEqual(toSend(saved(), [q]), [{ block: q.key, labels: ['Red'] }]);
});

test('a press on the empty field, or the focus alone, leaves the option chosen', () => {
  const q = question('shelf', ['Red', 'Blue']);
  const panel = draw(q);
  panel.querySelector('input[value="Red"]').click();
  panel.querySelector(words(q)).click();
  assert.equal(panel.querySelector('input[value="Red"]').checked, true);
  const kept = draw(q, { [q.key]: { labels: ['Red'], words: 'Teal', ownWordsSelected: false } });
  kept.querySelector(words(q)).focus();
  assert.equal(kept.querySelector('input[value="Red"]').checked, true, 'the keyboard passes through it');
});

test('the own words combine with the options of a question that takes more than one', () => {
  const q = question('shelf', ['Red', 'Blue'], { multiple: true });
  const panel = draw(q);
  panel.querySelector('input[value="Red"]').click();
  edit(panel, q, 'Teal');
  panel.querySelector('input[value="Blue"]').click();
  assert.ok(isChosen(panel, q));
  assert.deepEqual(toSend(saved(), [q]), [{ block: q.key, labels: ['Red', 'Blue'], words: 'Teal' }]);
});

test('clearing the text no longer chooses the own words and leaves the other options as they are', () => {
  for (const multiple of [false, true]) {
    const q = question('shelf', ['Red', 'Blue'], { multiple });
    const panel = draw(q, {});
    if (multiple) panel.querySelector('input[value="Red"]').click();
    edit(panel, q, 'Teal');
    edit(panel, q, '   ');
    assert.ok(!isChosen(panel, q));
    assert.equal(readyToSend(saved(), [q]), multiple);
    assert.equal(panel.querySelector('#send-own').disabled, !multiple);
  }
});

test('recommendations preserve the own words chosen but ignore text that is not', () => {
  const q = question('shelf', ['Red', 'Blue']);
  const chosen = say({}, q, 'Teal');
  assert.deepEqual(acceptRecommendations(chosen, [q]), chosen);
  const recommended = acceptRecommendations({ [q.key]: { labels: [], words: 'Teal' } }, [q]);
  assert.deepEqual(recommended[q.key].labels, ['Red']);
  assert.equal(recommended[q.key].words, 'Teal');
  assert.deepEqual(toSend(recommended, [q]), [{ block: q.key, labels: ['Red'] }]);
});

test('a draft restored shows its text, and as chosen only where it was, drafts of an earlier form included', () => {
  for (const multiple of [false, true]) {
    const q = question('shelf', ['Red', 'Blue'], { multiple });
    for (const selected of [undefined, false, true, 'legacy']) {
      for (const text of ['', 'Teal']) {
        const panel = draw(q, { [q.key]: { labels: [], words: text, ...(selected === undefined ? {} : { ownWordsSelected: selected }) } });
        assert.equal(isChosen(panel, q), selected === true);
        assert.equal(panel.querySelector(words(q)).value, text);
        assert.equal(panel.querySelector('#send-own').disabled, !(selected === true && text !== ''));
      }
    }
  }
});

test('editing restored text that is not chosen chooses it and sends only the fields of an answer', () => {
  const q = question('shelf', ['Red', 'Blue']);
  const panel = draw(q, { [q.key]: { labels: ['Red'], words: 'Teal', ownWordsSelected: false } });
  edit(panel, q, ' Green ');
  assert.ok(isChosen(panel, q));
  assert.equal(panel.querySelector('input[value="Red"]').checked, false);
  assert.deepEqual(toSend(saved(), [q]), [{ block: q.key, labels: [], words: 'Green' }]);
});
