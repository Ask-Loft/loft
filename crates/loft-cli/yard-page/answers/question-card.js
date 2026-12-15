// A question as the page draws it, in the timeline and in the panel of what waits alike: a head
// that gives its prompt as its title, beside it that the person picks any that apply where it
// takes more than one option, and at its right its header in small capitals and its state; its
// context beneath; and its options as cards side by side, at most three to a row, each its label
// first, a recommended one marked beside its label in small capitals, and its detail beneath. A
// chosen card is bordered and tinted in action blue. The panel's cards choose, and a control
// beside the state clears the choice; the timeline's only show.

import { h } from '../dom.js';

/**
 * The head of a question: its prompt as its title, what it asks of the person where it takes
 * more than one option, and at its right its header as a chip and its state.
 * @param {any} body the question's body
 * @param {{ id?: string, state: string, tone?: string, after?: Node }} shown its state, `tone`
 *   `chosen`, `answered` or `waiting`, and what follows the state, as the control that clears
 */
export function questionHead(body, { id, state, tone, after }) {
  return h(
    'header',
    { class: 'question-head' },
    h('h3', { class: 'prompt', id }, body.prompt),
    body.multiple ? h('span', { class: 'pick-any' }, 'Pick any that apply') : null,
    h(
      'span',
      { class: 'question-aside' },
      body.header ? h('span', { class: 'question-chip' }, body.header) : null,
      h('span', { class: ['question-state', tone ? `question-state--${tone}` : null], 'aria-live': 'polite' }, state),
      after ?? null,
    ),
  );
}

/**
 * The words of a question's state from how many of its choices are chosen: that nothing is yet,
 * that one is, or how many are of a question that takes more than one.
 * @param {number} chosen
 * @param {boolean} [multiple]
 */
export function chosenState(chosen, multiple) {
  if (!chosen) return 'Not chosen yet';
  return multiple ? `${chosen} chosen` : 'Chosen';
}

/**
 * An option's card: `tag` with `attributes`, its label first with a recommended one's mark beside
 * it, then its detail and anything else it holds.
 * @param {string} tag
 * @param {Record<string, any>} attributes
 * @param {{ label: Node, recommended?: boolean, chosen?: boolean, before?: any, after?: any[] }} option
 */
export function optionCard(tag, attributes, { label, recommended, chosen, before, after = [] }) {
  return h(
    tag,
    { ...attributes, class: [attributes.class, 'option-card', chosen ? 'is-chosen' : null] },
    before,
    h('span', { class: 'option-top' }, label, recommended ? h('span', { class: 'badge badge--recommended' }, 'Recommended') : null),
    ...after,
  );
}

/**
 * The grid the cards of a question's options stand in.
 * @param {any[]} cards
 * @param {string} [tag]
 */
export function optionGrid(cards, tag = 'div') {
  return h(tag, { class: 'options option-grid' }, cards);
}
