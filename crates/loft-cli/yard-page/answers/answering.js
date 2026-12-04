// An open submission as the person answers it: each question's options to choose from, with the
// recommended ones marked and the person's own words where the question allows them; a way to
// accept the recommendations; sending every answer at once, offered only once each question
// has one; and approving or rejecting each approval or plan, a rejection with its reason.
// What the person chose and has not sent is kept in this browser only.

import * as api from './api.js';
import { h, html, markdown } from '../dom.js';
import { when, who } from '../format.js';
import { getJson, setJson } from '../prefs.js';
import { chosenState, letter, optionCard, optionGrid, questionHead } from './question-card.js';
import {
  PLAN_APPROVAL,
  acceptRecommendations,
  answerOf,
  choose,
  chooseOwnWords,
  clear,
  isAnswered,
  readyToSend,
  say,
  toSend,
  verdictToSend,
} from './answers.js';

/**
 * @typedef {{ tree: string, branch: string, refresh: () => void, notify: (text: string) => void }} Where
 */

/** @param {string} key */
function draftOf(key) {
  return getJson(`draft.${key}`, {});
}

/**
 * @param {string} key
 * @param {object} draft
 */
function keep(key, draft) {
  setJson(`draft.${key}`, Object.keys(draft).length ? draft : null);
}

/**
 * The panel of an open submission and the blocks it waits on, with the stations a rejection of
 * each of an Assembly's blocks may send it to, by the block's key.
 * @param {import('../activity/yard-log.js').Submission} submission
 * @param {import('../activity/yard-log.js').Block[]} waiting
 * @param {Where} where
 * @param {Map<string, { id: string, title: string }[]>} [stations]
 */
export function submissionPanel(submission, waiting, where, stations = new Map()) {
  const questions = waiting.filter((block) => block.kind === 'question');
  const message = messageLine();
  const send = h('button', { type: 'button', class: 'primary', id: `send-${submission.key}` }, 'Send answers');
  const update = () => {
    const draft = draftOf(submission.key);
    const ready = readyToSend(draft, questions);
    send.toggleAttribute('disabled', !ready);
    send.title = ready ? '' : 'Answer each question to send';
  };
  send.addEventListener('click', async () => {
    const draft = draftOf(submission.key);
    if (!readyToSend(draft, questions)) return;
    send.setAttribute('disabled', '');
    message.textContent = 'Sending…';
    const reply = await api.answer(where.tree, where.branch, toSend(draft, questions));
    if (isRecorded(reply)) keep(submission.key, {});
    else update();
    message.textContent = sentWords(reply);
    where.notify(message.textContent);
    where.refresh();
  });
  const recommended = questions.some((block) => block.version.body.options.some((option) => option.recommended));
  const panel = h(
    'section',
    { class: 'submission', id: `submission-${submission.key}`, dataset: { key: submission.key } },
    h(
      'header',
      { class: 'submission-head' },
      h('p', { class: 'sent' }, 'Sent by ', h('span', { class: 'who' }, who(submission.agent ?? submission.sent?.by)), ' at ', h('time', { datetime: submission.sent?.at }, when(submission.sent?.at))),
    ),
    waiting.map((block) => block.kind === 'question'
      ? questionForm(block, submission.key, update)
      : decisionForm(block, where, stations.get(block.key) ?? [])),
    questions.length
      ? h(
          'div',
          { class: 'send-row' },
          recommended
            ? h(
                'button',
                {
                  type: 'button',
                  class: 'secondary',
                  onclick: () => {
                    keep(submission.key, acceptRecommendations(draftOf(submission.key), questions));
                    where.refresh();
                  },
                },
                'Accept the recommendations',
              )
            : null,
          send,
        )
      : null,
    message,
  );
  update();
  return panel;
}

/**
 * Whether the page server recorded a send: what it did not record stays to be sent again.
 * @param {{ status: number, body: any }} reply
 */
function isRecorded(reply) {
  return ['answered', 'answered elsewhere'].includes(reply.body?.outcome);
}

/**
 * What the page says once answers are sent.
 * @param {{ status: number, body: any }} reply
 */
export function sentWords(reply) {
  const body = reply.body ?? {};
  if (body.outcome === 'answered') return 'Sent.';
  if (body.outcome === 'answered elsewhere') {
    const where = (body.elsewhere ?? []).map((block) => `${block.id} ${block.channel === 'terminal' ? 'in the terminal' : 'on the page'}`);
    return `Sent. ${where.length ? `Answered elsewhere first, so the first answer is kept: ${where.join(', ')}.` : ''}`.trim();
  }
  return notSentWords(reply);
}

/**
 * What the page says of a request the page server did not record: its errors, else its status.
 * @param {{ status: number, body: any }} reply
 */
export function notSentWords(reply) {
  const errors = (reply.body?.errors ?? []).map((/** @type {any} */ error) => error.message).join(' ');
  return `Not sent: ${errors || `the page server answered ${reply.status}`}.`;
}

/**
 * A line of a form that says what came of its request.
 */
export function messageLine() {
  return h('p', { class: 'send-message', role: 'status', 'aria-live': 'polite' });
}

/**
 * What a question's head says of the person's choice: the letters of the options chosen, the own
 * words' letter after the options', or that nothing is chosen yet.
 * @param {any} body
 * @param {import('./answers.js').Answer} answer
 */
function stateOf(body, answer) {
  const letters = body.options.flatMap((/** @type {any} */ option, /** @type {number} */ index) => (answer.labels.includes(option.label) ? [letter(index)] : []));
  if (answer.ownWordsSelected) letters.push(letter(body.options.length));
  return letters;
}

/**
 * A question as the person answers it: its card, whose options are lettered cards to choose,
 * the person's own words the last of them, with a way to clear the choice.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {string} key the submission's key
 * @param {() => void} update
 */
function questionForm(block, key, update) {
  const body = block.version.body;
  const draft = draftOf(key);
  const answer = answerOf(draft, block.key);
  const type = body.multiple ? 'checkbox' : 'radio';
  const name = `answer-${block.id}`;
  const letters = stateOf(body, answer);
  const clearing = /** @type {HTMLButtonElement} */ (
    h('button', { type: 'button', class: 'clear-choice', disabled: !letters.length, onclick: () => { keep(key, clear(draftOf(key), block)); sync(); } }, 'Clear')
  );
  const head = questionHead(body.header, chosenState(letters), letters.length ? 'chosen' : undefined, clearing);
  const state = /** @type {HTMLElement} */ (head.querySelector('.question-state'));
  const sync = () => {
    const draft = draftOf(key);
    const answer = answerOf(draft, block.key);
    body.options.forEach((option, index) => {
      /** @type {HTMLInputElement} */ (fieldset.querySelector(`#${name}-${index}`)).checked = answer.labels.includes(option.label);
    });
    const own = /** @type {HTMLInputElement | null} */ (fieldset.querySelector(`#${name}-words`));
    if (own) own.checked = answer.ownWordsSelected === true;
    const chosen = stateOf(body, answer);
    state.textContent = chosenState(chosen);
    state.classList.toggle('question-state--chosen', chosen.length > 0);
    clearing.disabled = !chosen.length;
    fieldset.classList.toggle('is-answered', isAnswered(draft, block));
    update();
  };
  const cards = body.options.map((option, index) =>
    optionCard('label', { class: 'choice', for: `${name}-${index}` }, {
      index,
      recommended: option.recommended,
      before: h('input', {
        type,
        name,
        id: `${name}-${index}`,
        class: 'option-input',
        value: option.label,
        checked: answer.labels.includes(option.label),
        onchange: () => {
          keep(key, choose(draftOf(key), block, option.label));
          sync();
        },
      }),
      label: h('span', { class: 'choice-label' }, option.label),
      after: [markdown(option.detailHtml, option.detail, 'choice-detail')],
    }),
  );
  const own = ownWordsForm(block, answer, () => {
    keep(key, chooseOwnWords(draftOf(key), block));
    sync();
  }, (event) => {
    keep(key, say(draftOf(key), block, event.target.value));
    sync();
  });
  // The prompt heads the question, above its head, and names its choices for a reader.
  const prompt = h('h3', { class: 'prompt', id: `prompt-${block.id}` }, body.prompt);
  const fieldset = h(
    'fieldset',
    { class: ['question-form', isAnswered(draft, block) ? 'is-answered' : null], dataset: { key: block.key }, 'aria-labelledby': `prompt-${block.id}` },
    body.contextHtml ? html(body.contextHtml, 'prose context') : null,
    body.multiple ? h('p', { class: 'hint' }, 'Choose one or more.') : null,
    optionGrid(cards),
    own,
  );
  const words = /** @type {HTMLTextAreaElement | null} */ (fieldset.querySelector('textarea'));
  if (words) words.value = answer.words ?? '';
  return h('div', { class: 'question-card' }, prompt, head, fieldset);
}

/** The person's own words, a card of its own beneath a question's options, lettered after them: its own
 * selection control and a labeled text field, the text kept while it is not selected.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {import('./answers.js').Answer} answer
 * @param {() => void} choose
 * @param {(event: any) => void} edit
 */
function ownWordsForm(block, answer, choose, edit) {
  const name = `answer-${block.id}`;
  return optionCard('div', { class: 'own-words' }, {
    index: block.version.body.options.length,
    label: h('label', { class: 'choice', for: `${name}-words` },
      h('input', { id: `${name}-words`, name, class: 'option-input', type: block.version.body.multiple ? 'checkbox' : 'radio',
        checked: answer.ownWordsSelected === true, onchange: choose }),
      h('span', { class: 'choice-label' }, 'In your own words')),
    after: [h('label', { class: 'words', for: `words-${block.id}` }, 'Your answer',
      h('textarea', { id: `words-${block.id}`, rows: 2, oninput: edit }))],
  });
}

/**
 * Where a rejection of an Assembly's block sends it: the block's station, chosen, where the
 * Assembly stays and the agent revises the block, or a station before it; none for a plain Yard
 * Log's block.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {{ id: string, title: string }[]} choices
 * @returns {HTMLSelectElement | null}
 */
function stationPicker(block, choices) {
  if (!choices.length) return null;
  const own = choices.length - 1;
  const picker = /** @type {HTMLSelectElement} */ (
    h(
      'select',
      { id: `station-${block.id}` },
      choices.map((choice, at) => h(
        'option',
        { value: choice.id, selected: at === own },
        at === own ? `Stay at ${choice.title}` : `Back to ${choice.title}`,
      )),
    )
  );
  picker.value = choices[own].id;
  return picker;
}

/**
 * Approving or rejecting an approval or a plan; a rejection of an Assembly's block names where
 * the Assembly goes.
 * @param {import('../activity/yard-log.js').Block} block
 * @param {Where} where
 * @param {{ id: string, title: string }[]} [choices]
 */
function decisionForm(block, where, choices = []) {
  const body = block.version.body;
  // The reason typed and not sent is kept in this browser, as a chosen answer is, so that a
  // change drawn while the person types does not lose it.
  const kept = `reason.${block.key}`;
  const reason = /** @type {HTMLTextAreaElement} */ (
    h('textarea', {
      id: `reason-${block.id}`,
      rows: 2,
      placeholder: 'Why it is rejected',
      oninput: (event) => setJson(kept, event.target.value || null),
    })
  );
  reason.value = getJson(kept, '');
  const station = stationPicker(block, choices);
  const message = messageLine();
  const decide = async (verdict) => {
    const sent = verdictToSend(block, verdict, reason.value, station?.value);
    if (!sent) {
      message.textContent = 'Give the reason for the rejection; it is not sent without one.';
      reason.focus();
      return;
    }
    message.textContent = 'Sending…';
    const reply = await api.answer(where.tree, where.branch, [sent]);
    if (isRecorded(reply)) setJson(kept, null);
    const elsewhere = reply.body?.outcome === 'answered elsewhere';
    message.textContent = elsewhere
      ? 'It was decided elsewhere first, so the first outcome is kept.'
      : sentWords(reply).replace('Sent.', verdict === 'approved' ? 'Approved.' : 'Rejected.');
    where.notify(message.textContent);
    where.refresh();
  };
  return h(
    'div',
    { class: 'decision-form', dataset: { key: block.key } },
    h('h4', {}, h('span', { class: 'kind' }, block.kind === 'plan' ? 'Plan' : 'Approval'), ' ', body.title),
    block.kind === 'plan' ? h('p', { class: 'plan-mode' }, PLAN_APPROVAL) : null,
    html(body.html ?? ''),
    h(
      'div',
      { class: 'decide-row' },
      h('button', { type: 'button', class: 'primary', id: `approve-${block.id}`, onclick: () => decide('approved') }, 'Approve'),
      h('label', { class: 'reason', for: `reason-${block.id}` }, 'Reason for a rejection', reason),
      station
        ? h('label', { class: 'station', for: `station-${block.id}` }, 'A rejection sends the Assembly', station)
        : null,
      h('button', { type: 'button', class: 'danger', id: `reject-${block.id}`, onclick: () => decide('rejected') }, 'Reject'),
    ),
    message,
  );
}
