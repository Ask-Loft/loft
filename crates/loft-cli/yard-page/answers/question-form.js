// A question as the person answers it, in the panel of what waits and in an Assembly's station
// record alike: its head, whose control beside the state clears the choice; its options as cards
// to choose; and beneath them the person's own words, behind a link that opens their field, with
// a control beside the field that cancels them. What the person chooses and types is kept in this
// browser until it is sent, and every form drawn of the same submission shows it at once.

import { h, html, markdown } from '../dom.js';
import { getJson, setJson } from '../prefs.js';
import { chosenState, optionCard, optionGrid, questionHead } from './question-card.js';
import { answerOf, cancelOwnWords, choose, chooseOwnWords, clear, isAnswered, openOwnWords, ownWordsOpen, say } from './answers.js';

/**
 * Where a form is drawn: in the panel of what waits, or in the record the page shows.
 * @typedef {'panel' | 'here'} Scope
 */

/** The prefix of the ids of what a form drawn in `scope` holds, unique on the page. @param {Scope} scope */
export function prefixOf(scope) {
  return scope === 'here' ? 'here-' : '';
}

/**
 * The draft of the submission `key`, as this browser keeps it.
 * @param {string} key
 * @returns {import('./answers.js').Draft}
 */
export function draftOf(key) {
  return getJson(`draft.${key}`, {});
}

/**
 * Keeps `draft` as the submission `key`'s, or forgets it where it is empty.
 * @param {string} key
 * @param {object} draft
 */
export function keep(key, draft) {
  setJson(`draft.${key}`, Object.keys(draft).length ? draft : null);
}

/** What each form drawn in a scope shows of its submission's draft, while the form is on the page. */
const followers = /** @type {Record<Scope, { form: Node, key: string, sync: () => void }[]>} */ ({ panel: [], here: [] });

/**
 * Forgets the forms drawn in `scope` before that left the page, as it is drawn again; one that
 * stays in place goes on showing the draft.
 * @param {Scope} scope
 */
export function begin(scope) {
  followers[scope] = followers[scope].filter(({ form }) => form.isConnected);
}

/**
 * Has `sync` show the draft of the submission `key` in `form` whenever it changes.
 * @param {Scope} scope
 * @param {Node} form
 * @param {string} key
 * @param {() => void} sync
 */
export function follow(scope, form, key, sync) {
  followers[scope].push({ form, key, sync });
}

/**
 * Keeps `draft` as the submission `key`'s and shows it in every form drawn of the submission.
 * @param {string} key
 * @param {object} draft
 */
export function change(key, draft) {
  keep(key, draft);
  for (const follower of [...followers.panel, ...followers.here]) if (follower.key === key) follower.sync();
}

/**
 * How many of a question's choices the answer chooses: its options and its own words.
 * @param {any} body
 * @param {import('./answers.js').Answer} answer
 */
function chosenCount(body, answer) {
  return body.options.filter((/** @type {any} */ option) => answer.labels.includes(option.label)).length + (answer.ownWordsSelected ? 1 : 0);
}

/**
 * A question as the person answers it: its head with the control that clears its choice, its
 * options as cards to choose, and its own words beneath them.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {string} key the submission's key
 * @param {Scope} scope
 */
export function questionForm(block, key, scope) {
  const body = block.version.body;
  const prefix = prefixOf(scope);
  const answer = answerOf(draftOf(key), block.key);
  const type = body.multiple ? 'checkbox' : 'radio';
  const name = `${prefix}answer-${block.id}`;
  const edit = (/** @type {(draft: any) => any} */ next) => change(key, next(draftOf(key)));
  const chosen = chosenCount(body, answer);
  const clearing = /** @type {HTMLButtonElement} */ (
    h('button', { type: 'button', class: 'clear-choice', disabled: !chosen, onclick: () => edit((draft) => clear(draft, block)) }, 'Clear')
  );
  const head = questionHead(body, { id: `${prefix}prompt-${block.id}`, state: chosenState(chosen, body.multiple), tone: chosen ? 'chosen' : undefined, after: clearing });
  const state = /** @type {HTMLElement} */ (head.querySelector('.question-state'));
  const cards = body.options.map((/** @type {any} */ option, /** @type {number} */ index) =>
    optionCard('label', { class: 'choice', for: `${name}-${index}` }, {
      recommended: option.recommended,
      before: h('input', {
        type,
        name,
        id: `${name}-${index}`,
        class: 'option-input',
        value: option.label,
        checked: answer.labels.includes(option.label),
        onchange: () => edit((draft) => choose(draft, block, option.label)),
      }),
      label: h('span', { class: 'choice-label' }, option.label),
      after: [markdown(option.detailHtml, option.detail, 'choice-detail')],
    }),
  );
  const own = ownWords(block, prefix, name, type, edit);
  const fieldset = h(
    'fieldset',
    {
      class: ['question-form', isAnswered(draftOf(key), block) ? 'is-answered' : null],
      dataset: { key: block.key, submission: key, ...(scope === 'here' ? { here: 'true' } : {}) },
      'aria-labelledby': `${prefix}prompt-${block.id}`,
    },
    body.contextHtml ? html(body.contextHtml, 'prose context') : null,
    optionGrid(cards),
    own.node,
  );
  const sync = () => {
    const draft = draftOf(key);
    const now = answerOf(draft, block.key);
    body.options.forEach((/** @type {any} */ option, /** @type {number} */ index) => {
      /** @type {HTMLInputElement} */ (fieldset.querySelector(`#${name}-${index}`)).checked = now.labels.includes(option.label);
    });
    const count = chosenCount(body, now);
    state.textContent = chosenState(count, body.multiple);
    state.classList.toggle('question-state--chosen', count > 0);
    clearing.disabled = !count;
    own.sync(now);
    fieldset.classList.toggle('is-answered', isAnswered(draft, block));
  };
  own.sync(answer);
  follow(scope, fieldset, key, sync);
  return h('div', { class: 'question-card' }, head, fieldset);
}

/**
 * The person's own words beneath a question's options: a link that opens their field, and the
 * field with its own selection control, labeled, its text and a control that cancels them. The
 * text is kept while they are not selected.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {string} prefix
 * @param {string} name the name of the question's options' controls
 * @param {string} type `radio` or `checkbox`
 * @param {(next: (draft: any) => any) => void} edit
 */
function ownWords(block, prefix, name, type, edit) {
  const fieldId = `${prefix}own-${block.id}`;
  const input = /** @type {HTMLInputElement} */ (
    h('input', { id: `${name}-words`, name, class: 'option-input', type, onchange: () => edit((draft) => chooseOwnWords(draft, block)) })
  );
  const words = /** @type {HTMLTextAreaElement} */ (
    h('textarea', { id: `${prefix}words-${block.id}`, rows: 3, 'aria-label': 'Your answer', oninput: (/** @type {any} */ event) => edit((draft) => say(draft, block, event.target.value)) })
  );
  const opener = /** @type {HTMLButtonElement} */ (
    h('button', { type: 'button', class: 'link own-words-open', 'aria-controls': fieldId, 'aria-expanded': 'false', onclick: () => { edit((draft) => openOwnWords(draft, block)); words.focus(); } }, 'Answer in your own words')
  );
  const field = h(
    'div',
    { class: 'own-words-field', id: fieldId },
    h('label', { class: 'choice own-words-choice', for: `${name}-words` }, input, h('span', { class: 'choice-label', id: `${name}-words-label` }, 'In your own words')),
    words,
    h('button', { type: 'button', class: 'link own-words-cancel', onclick: () => edit((draft) => cancelOwnWords(draft, block)) }, 'Cancel'),
  );
  const node = h('div', { class: 'own-words' }, opener, field);
  /** @param {import('./answers.js').Answer} answer */
  const sync = (answer) => {
    const open = ownWordsOpen(answer);
    input.checked = answer.ownWordsSelected === true;
    // The text the person is typing is theirs; only a change made elsewhere is written over it.
    if (words.value !== (answer.words ?? '')) words.value = answer.words ?? '';
    field.hidden = !open;
    opener.hidden = open;
    opener.setAttribute('aria-expanded', open ? 'true' : 'false');
    node.classList.toggle('is-open', open);
    node.classList.toggle('is-chosen', answer.ownWordsSelected === true);
  };
  return { node, sync };
}
