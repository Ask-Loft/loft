// A question drawn as a card, in the panel of what waits and in the timeline alike: its prompt as
// its title with its header and its state at its right, its context beneath, its options as
// cards, and the person's own words behind a link beneath them.

import { forget, root } from '../dom.js';

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { beforeEach, test } from 'node:test';

import { answerOf, clear } from '../../../yard-page/answers/answers.js';
import { blocksByKey, decisionsByQuestion } from '../../../yard-page/activity/yard-log.js';
import { submissionPanel } from '../../../yard-page/answers/answering.js';
import { draftOf, keep } from '../../../yard-page/answers/question-form.js';
import { card } from '../../../yard-page/activity/blocks.js';
import { answer, log, question, stage } from '../fixtures.js';

beforeEach(forget);

const where = { tree: '/work/shelf', branch: 'feat/shelf', refresh() {}, notify() {} };
const css = readFileSync(new URL('../../../yard-page/yard.css', import.meta.url), 'utf8');

/** The panel of a submission of `q`, drawn on the page. */
function panelOf(q) {
  const panel = submissionPanel({ key: 'cards', state: 'open', blocks: [q.key], sent: q.version.act }, [q], where);
  root().replaceChildren(panel);
  return panel;
}

/** `q` drawn in the timeline, with `waiting` the keys of what waits on the person. */
function inTimeline(q, waiting = new Set()) {
  const shown = log([stage('s', 'S', 'active', [q])]);
  return card(q, { blocks: blocksByKey(shown), decisions: decisionsByQuestion(shown), marked: new Set(), waiting });
}

/** Clicks the element `selector` names in `within`. */
function click(within, selector) {
  /** @type {HTMLElement} */ (within.querySelector(selector)).click();
}

test('at the right of a question’s prompt stand its header in small monospace capitals and its state', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  const panel = panelOf(q);
  assert.ok(panel.querySelector('.question-head > .prompt + .question-aside'), 'beside the prompt');
  assert.equal(panel.querySelector('.question-aside .question-chip')?.textContent, q.version.body.header);
  const state = () => panel.querySelector('.question-aside .question-state')?.textContent;
  assert.equal(state(), 'Not chosen yet');
  click(panel, 'input[value="Bottom"]');
  assert.equal(state(), 'Chosen');
  const many = question('shelves', ['Top', 'Middle', 'Bottom'], { multiple: true });
  const both = panelOf(many);
  click(both, 'input[value="Top"]');
  click(both, 'input[value="Bottom"]');
  assert.equal(both.querySelector('.question-state')?.textContent, '2 chosen', 'how many of one that takes more than one');
  assert.equal(inTimeline(question('open', ['A', 'B'])).querySelector('.question-state')?.textContent, 'Not chosen yet');
  const waits = question('waits', ['A', 'B']);
  assert.equal(inTimeline(waits, new Set([waits.key])).querySelector('.question-state')?.textContent, 'Waits on you');
  assert.match(css, /\.question-head \.question-chip \{[^}]*font-family: var\(--mono\);[^}]*text-transform: uppercase;/);
  assert.match(css, /\.question-aside \{ margin-left: auto;/);
});

test('a question that takes more than one option says beside its prompt, in small monospace capitals, to pick any that apply', () => {
  const many = question('shelves', ['Top', 'Bottom'], { multiple: true });
  for (const drawn of [panelOf(many), inTimeline(many)]) {
    assert.equal(drawn.querySelector('.prompt + .pick-any')?.textContent, 'Pick any that apply');
  }
  assert.ok(!panelOf(question('shelf', ['Top', 'Bottom'])).querySelector('.pick-any'), 'not of one that takes one');
  assert.match(css, /\.pick-any \{ font-family: var\(--mono\);[^}]*text-transform: uppercase;/);
});

test('a question’s prompt is its title, and its context lies beneath it', () => {
  const q = question('shelf', ['Top', 'Bottom'], { contextHtml: '<p>Some context</p>' });
  for (const drawn of [panelOf(q), inTimeline(q)]) {
    const prompt = drawn.querySelector('.prompt');
    assert.equal(prompt?.textContent, 'Which shelf?');
    assert.ok(prompt && prompt.compareDocumentPosition(/** @type {Node} */ (drawn.querySelector('.context'))) & Node.DOCUMENT_POSITION_FOLLOWING);
  }
});

test('a question’s prompt is set as a block’s title is, at 15 pixels and semibold', () => {
  assert.match(css, /\.prompt \{[^}]*font-size: 15px; font-weight: 600;/);
  assert.match(css, /\.block-head h4 \{ font-size: 15px; font-weight: 600;/, 'as a block’s title');
});

test('a question’s header chip, its state, its options’ labels and its answer are no larger than 14 pixels', () => {
  const size = (rule) => Number(new RegExp(`${rule} \\{[^}]*font-size: (\\d+)px`).exec(css)?.[1]);
  for (const rule of ['\\.question-head \\.question-chip', '\\.question-state', ':is\\(\\.option-label, \\.choice-label\\)', '\\.answer-text']) {
    assert.ok(size(rule) <= 14, `${rule} at ${size(rule)}px`);
  }
  // The block's title rule does not outrank the chip's, which once made it a title's size.
  assert.match(css, /\.question-head \.question-chip \{/);
});

test('nothing in a question is bolder than semibold', () => {
  const rules = css.match(/^[^{}\n]*(?:question|prompt|option|choice|answer-text|clear-choice|own-words|pick-any)[^{}\n]*\{[^}]*\}/gm) ?? [];
  assert.ok(rules.length > 8);
  for (const rule of rules) {
    for (const [, weight] of rule.matchAll(/font-weight: (\d+)/g)) assert.ok(Number(weight) <= 600, rule);
  }
});

test('each option is a card of its own, its label first with its detail beneath, a recommended one marked in small monospace capitals beside its label', () => {
  const q = question('shelf', ['Top', 'Middle', 'Bottom']);
  q.version.body.options = q.version.body.options.map((option, index) => ({ ...option, recommended: index === 1, detail: `About ${option.label}`, detailHtml: `<p>About ${option.label}</p>` }));
  for (const drawn of [panelOf(q), inTimeline(q)]) {
    const cards = [...drawn.querySelectorAll('.option-grid > .option-card')];
    assert.equal(cards.length, 3);
    assert.deepEqual(cards.map((each) => each.querySelector('.option-top')?.firstElementChild?.textContent), ['Top', 'Middle', 'Bottom'], 'the label first');
    assert.deepEqual(cards.map((each) => each.querySelector('.option-top > :first-child + .badge--recommended')?.textContent ?? null), [null, 'Recommended', null], 'marked beside its label');
    assert.ok(!drawn.querySelector('.option-letter'), 'no letter');
    const middle = cards[1];
    assert.ok(middle.querySelector('.option-top')?.compareDocumentPosition(/** @type {Node} */ (middle.querySelector(':is(.option-detail, .choice-detail)'))) & Node.DOCUMENT_POSITION_FOLLOWING, 'its detail beneath');
    assert.equal(middle.querySelector(':is(.option-detail, .choice-detail)')?.textContent, 'About Middle');
  }
  assert.match(css, /\.badge \{ font-family: var\(--mono\);/);
  assert.match(css, /\.badge--recommended \{[^}]*font-size: 10\.5px;[^}]*text-transform: uppercase;/);
});

test('the person’s own words lie beneath the options’ cards, behind a link that opens their field', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  const panel = panelOf(q);
  assert.ok(!panel.querySelector('.option-grid .own-words'), 'not among the options’ cards');
  const own = /** @type {HTMLElement} */ (panel.querySelector('.option-grid + .own-words'));
  const opener = /** @type {HTMLButtonElement} */ (own.querySelector('.own-words-open'));
  const field = /** @type {HTMLElement} */ (own.querySelector('.own-words-field'));
  assert.equal(opener.textContent, 'Answer in your own words');
  assert.equal(field.hidden, true, 'closed until the person opens it');
  assert.ok(field.querySelector(`textarea#words-${q.id}`) && field.querySelector(`#answer-${q.id}-words`), 'their field holds their text and their control');
  opener.click();
  assert.equal(field.hidden, false);
  assert.equal(opener.hidden, true);
  assert.equal(field.querySelector('.own-words-choice')?.textContent, 'In your own words');
  click(panel, `#answer-${q.id}-words`);
  assert.equal(panel.querySelector('.question-state')?.textContent, 'Chosen');
});

test('the field of the person’s own words is open while they are selected or hold text, until the person opens or cancels them, and stays as left', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  const field = () => /** @type {HTMLElement} */ (panelOf(q).querySelector('.own-words-field'));
  assert.equal(field().hidden, true);
  keep('cards', { [q.key]: { labels: ['Top'], words: 'Teal' } });
  assert.equal(field().hidden, false, 'open while it holds text');
  keep('cards', { [q.key]: { labels: [], ownWordsSelected: true } });
  assert.equal(field().hidden, false, 'open while selected');
  click(panelOf(q), '.own-words-cancel');
  assert.equal(field().hidden, true, 'canceled, it stays closed when drawn again');
  click(panelOf(q), '.own-words-open');
  keep('cards', { ...draftOf('cards'), [q.key]: { ...answerOf(draftOf('cards'), q.key), words: '' } });
  assert.equal(field().hidden, false, 'opened, it stays open when drawn again');
});

test('a control beside the open field of the person’s own words cancels them, closes their field and keeps their text', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  const panel = panelOf(q);
  click(panel, '.own-words-open');
  const words = /** @type {HTMLTextAreaElement} */ (panel.querySelector(`#words-${q.id}`));
  words.value = 'Teal';
  words.dispatchEvent(new Event('input', { bubbles: true }));
  assert.equal(/** @type {HTMLInputElement} */ (panel.querySelector(`#answer-${q.id}-words`)).checked, true, 'typing selects them');
  const cancel = /** @type {HTMLButtonElement} */ (panel.querySelector('.own-words-field > textarea + .own-words-cancel'));
  assert.equal(cancel.textContent, 'Cancel', 'beside the field');
  cancel.click();
  assert.equal(/** @type {HTMLInputElement} */ (panel.querySelector(`#answer-${q.id}-words`)).checked, false);
  assert.equal(/** @type {HTMLElement} */ (panel.querySelector('.own-words-field')).hidden, true);
  assert.equal(/** @type {HTMLElement} */ (panel.querySelector('.own-words-open')).hidden, false);
  assert.equal(answerOf(draftOf('cards'), q.key).words, 'Teal', 'the text kept');
  assert.equal(panel.querySelector('.question-state')?.textContent, 'Not chosen yet');
});

test('the cards of the options stand side by side, at most three to a row, and one beneath another when narrow', () => {
  assert.match(css, /\.option-grid \{[^}]*grid-template-columns: repeat\(auto-fit, minmax\(max\(220px, calc\(\(100% - 24px\) \/ 3\)\), 1fr\)\); gap: 12px;/);
  assert.match(css, /@media \(max-width: 640px\) \{ \.option-grid \{ grid-template-columns: minmax\(0, 1fr\); \} \}/, 'one beneath another in a narrow window');
});

test('the card of a chosen option is bordered in action blue and tinted with its soft shade', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  q.answer = answer(['Bottom'], 'page');
  const drawn = inTimeline(q);
  assert.deepEqual([...drawn.querySelectorAll('.option-card')].map((each) => each.classList.contains('is-chosen')), [false, true]);
  assert.match(css, /\.option-card\.is-chosen, \.option-card:has\(\.option-input:checked\) \{ border-color: var\(--signal\); background: var\(--signal-soft\); \}/);
});

test('in a plain Yard Log’s timeline, a question’s cards offer no control that chooses an option', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  const drawn = inTimeline(q, new Set([q.key]));
  assert.equal(drawn.querySelectorAll('.option-card').length, 2);
  assert.ok(!drawn.querySelector('.option-grid input, .option-grid textarea, .option-grid button, .own-words-open'));
  assert.equal(drawn.querySelector('.question-state')?.textContent, 'Waits on you');
});

test('clearing a question’s choice deselects its options and its own words, and keeps the text the person typed', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  assert.deepEqual(clear({ [q.key]: { labels: ['Top'], words: 'Teal', ownWordsSelected: true } }, q)[q.key], { labels: [], words: 'Teal', ownWordsSelected: false });
  const panel = panelOf(q);
  click(panel, 'input[value="Top"]');
  const words = /** @type {HTMLTextAreaElement} */ (panel.querySelector(`#words-${q.id}`));
  words.value = 'Teal';
  words.dispatchEvent(new Event('input', { bubbles: true }));
  click(panel, '.clear-choice');
  assert.ok(![...panel.querySelectorAll('.option-input')].some((input) => /** @type {HTMLInputElement} */ (input).checked), 'nothing chosen');
  assert.equal(words.value, 'Teal', 'the text kept');
  assert.equal(panel.querySelector('.question-state')?.textContent, 'Not chosen yet');
});

test('a control beside the question’s state clears its choice, disabled while nothing is chosen', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  const panel = panelOf(q);
  const button = /** @type {HTMLButtonElement} */ (panel.querySelector('.question-aside .question-state + button.clear-choice'));
  assert.ok(button, 'beside the state');
  assert.equal(button.disabled, true);
  click(panel, 'input[value="Top"]');
  assert.equal(button.disabled, false);
  button.click();
  assert.equal(button.disabled, true);
  assert.equal(panel.querySelector('.question-state')?.textContent, 'Not chosen yet');
});

test('only the panel’s title says that blocks wait: a submission in it has no heading of its own', () => {
  const panel = panelOf(question('shelf', ['Top', 'Bottom']));
  assert.ok(!panel.querySelector('.submission-head h3, .submission-head h2'));
  assert.doesNotMatch(panel.querySelector('.submission-head')?.textContent ?? '', /wait/i);
  assert.match(panel.querySelector('.submission-head .sent')?.textContent ?? '', /^Sent by /);
});

test('a question in the panel is headed by its prompt, with its header chip and its state at its right, and its prompt names its choices', () => {
  const q = question('shelf', ['Top', 'Bottom']);
  const panel = panelOf(q);
  const head = panel.querySelector('.question-card > .question-head:first-child');
  assert.equal(head?.firstElementChild?.matches('h3.prompt'), true, 'the prompt first');
  assert.ok(head?.querySelector('.prompt ~ .question-aside > .question-chip + .question-state'), 'then the chip and the state at its right');
  const prompt = /** @type {HTMLElement} */ (head?.firstElementChild);
  assert.equal(panel.querySelector('fieldset')?.getAttribute('aria-labelledby'), prompt.id);
});
