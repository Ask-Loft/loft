// Each block drawn by its kind, from its current version: a note, a question, drawn once answered
// as the decisions that settle it, an approval or a plan with its outcome, a task, a decision
// whose question is not in Yard Log, and a `loft` view. Each card offers who wrote it, its
// version and when, and its earlier versions, an approval's and a plan's each with its verdict.
// A block drawn in an Assembly's view also shows the marks that view draws for it, and a question
// that waits there is drawn as the form that answers it.

import { h, html, markdown, svg } from '../dom.js';
import { assignee, count, when, who } from '../format.js';
import { actor } from '../agents.js';
import * as kept from '../drawing/kept.js';
import { PLAN_APPROVAL } from '../answers/answers.js';
import { loftView } from '../loft/index.js';
import { optionCard, optionGrid, questionHead } from '../answers/question-card.js';
import { decidedVersions } from './yard-log.js';

/**
 * @typedef {import('./yard-log.js').Block} Block
 * @typedef {(block: Block) => Node | null} Marks What the view a block is drawn in shows of it
 *   beside what any block shows, such as an Assembly's marks.
 * @typedef {{ blocks: Map<string, Block>, decisions: Map<string, Block[]>, marked: Set<string>,
 *   waiting: Set<string>, onAnswer?: (block: Block) => void, branch?: string,
 *   marks?: Marks, answerHere?: (block: Block) => Node | null, folded?: boolean }} Context
 *   `folded` draws each block as its head and its short words, what it holds beyond them folded
 *   beneath, as an Assembly's record lists them. `answerHere` draws what
 *   answers a block that waits where the view answers it, the form of a question or the bar that
 *   decides an approval or a plan, and none where it does not.
 */

/**
 * Small icons drawn in light strokes on a square of 16: a check, a person, a pencil, a magnifier,
 * a document, an Assembly as a box on a line, a hollow circle, two bars of a pause, a start in a
 * circle, a ship as a check in a circle, the arc of a spinner and a cross.
 */
const ICONS = {
  check: ['M3.5 8.5l3 3 6-7'],
  person: ['M8 2.75a2.75 2.75 0 1 0 0 5.5a2.75 2.75 0 1 0 0-5.5z', 'M2.75 13.75c.6-2.5 2.75-3.75 5.25-3.75s4.65 1.25 5.25 3.75'],
  pencil: ['M10.5 2.75l2.75 2.75-7.5 7.5H3v-2.75z', 'M9 4.25l2.75 2.75'],
  search: ['M7 2.75a4.25 4.25 0 1 0 0 8.5a4.25 4.25 0 1 0 0-8.5z', 'M10.25 10.25l3 3'],
  document: ['M4 1.75h5.25L12 4.5v9.75H4z', 'M9.25 1.75V4.5H12', 'M6 8h4M6 10.5h4'],
  assembly: ['M4 3h8v6.5H4z', 'M6.75 3v2.5h2.5V3', 'M1.5 12.25h13', 'M4.5 12.25v1.5M11.5 12.25v1.5'],
  circle: ['M8 4.75a3.25 3.25 0 1 0 0 6.5a3.25 3.25 0 1 0 0-6.5z'],
  pause: ['M6 4.5v7', 'M10 4.5v7'],
  start: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M6.75 5.6v4.8L10.6 8z'],
  shipped: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 0 0 0-12.5z', 'M5.1 8.2l2.05 2.05l3.75-4.2'],
  spinner: ['M8 2.75a5.25 5.25 0 1 1-5.25 5.25'],
  cross: ['M5 5l6 6', 'M11 5l-6 6'],
};

/**
 * A small icon that a reader skips, its words beside it saying what it marks.
 * @param {keyof typeof ICONS} name
 */
export function icon(name) {
  return svg('svg', { class: ['icon', `icon--${name}`].join(' '), viewBox: '0 0 16 16', width: 14, height: 14, 'aria-hidden': 'true' }, ICONS[name].map((d) => svg('path', { d })));
}

const KINDS = {
  note: 'Note',
  question: 'Question',
  approval: 'Approval',
  plan: 'Plan',
  decision: 'Decision',
  task: 'Task',
  loft: 'Loft',
};

const CHANNELS = { page: 'on the page', terminal: 'in the terminal' };

/**
 * Who acted, when and where, after `sign` where one is given.
 * @param {any} response
 * @param {Node | null} [sign]
 */
export function byline(response, sign = null) {
  const channel = CHANNELS[response.channel] ?? response.channel ?? '';
  return h(
    'span',
    { class: 'byline' },
    sign,
    h('span', { class: 'who' }, actor(response.act?.by)),
    ' ',
    h('time', { datetime: response.act?.at }, when(response.act?.at)),
    channel ? ` ${channel}` : null,
  );
}

/**
 * The card of a block.
 * @param {Block} block
 * @param {Context} context
 */
export function card(block, context) {
  const body = block.version.body;
  const marked = context.marked.has(block.key);
  const waiting = context.waiting.has(block.key);
  const here = waiting ? context.answerHere?.(block) ?? null : null;
  const classes = [
    'block',
    `block--${block.kind}`,
    body.tone ? `tone--${body.tone}` : null,
    marked ? 'is-new' : null,
    waiting ? 'is-waiting' : null,
    here ? 'is-answered-here' : null,
    numbered(block, context) ? 'has-number' : null,
  ];
  return h(
    'article',
    { class: classes, id: `block-${block.id}`, dataset: { key: block.key, kind: block.kind } },
    block.kind === 'question' && here ? here : content(block, context, here),
    context.marks?.(block) ?? null,
    marked ? h('span', { class: 'new-mark' }, 'New since your last visit') : null,
    meta(block),
  );
}

/**
 * @param {Block} block
 * @param {Context} context
 * @param {Node | null} here what decides the block where the view decides it
 */
function content(block, context, here) {
  switch (block.kind) {
    case 'note':
      return note(block);
    case 'question':
      return question(block, context);
    case 'approval':
    case 'plan':
      return decidable(block, context, here);
    case 'decision':
      return decisionRow(block, { ...context, marks: undefined });
    case 'task':
      return task(block, context);
    case 'loft':
      return loft(block, context);
    default:
      return h('p', {}, `A ${block.kind} block, which this page does not draw.`);
  }
}

/**
 * Whether a block is drawn with its decision's number in the margin at its left: a decision, and
 * a question that decisions settle.
 * @param {Block} block
 * @param {Context} context
 */
function numbered(block, context) {
  return block.kind === 'decision' || (block.kind === 'question' && (context.decisions.get(block.key) ?? []).length > 0);
}

/** @param {Block} block */
function toneWord(block) {
  const tone = block.version.body.tone;
  return tone ? h('span', { class: ['tone-word', `tone--${tone}`] }, tone) : null;
}

/** @param {Block} block */
function note(block) {
  const body = block.version.body;
  const text = html(body.html ?? '', 'prose');
  if (body.folded) {
    return kept.details(
      { path: `${block.key}/note`, open: false },
      { class: 'fold' },
      h('summary', {}, h('span', { class: 'kind' }, KINDS.note), ' ', body.title ?? 'A folded note', ' ', toneWord(block)),
      text,
    );
  }
  return [
    h('header', { class: 'block-head' }, h('span', { class: 'kind' }, KINDS.note), body.title ? h('h4', {}, body.title) : null, toneWord(block)),
    text,
  ];
}

/**
 * A note folded to its title and its tone, as the study of a station's record lists it, and
 * opened, its Markdown, its marks and who wrote it, its version and when. The person's fold is
 * kept, as a folded note's is.
 * @param {Block} block
 * @param {Context} context
 */
export function noteFold(block, context) {
  const body = block.version.body;
  return kept.details(
    { path: `${block.key}/note`, open: false },
    {
      class: ['note-fold', body.tone ? `tone--${body.tone}` : null, context.marked.has(block.key) ? 'is-new' : null],
      id: `block-${block.id}`,
      dataset: { key: block.key, kind: block.kind },
    },
    h('summary', {}, h('span', { class: 'note-title' }, body.title || 'A note'), toneWord(block)),
    h('div', { class: 'note-body' }, html(body.html ?? '', 'prose'), context.marks?.(block) ?? null, meta(block)),
  );
}

/**
 * The person's answer to a question, in words.
 * @param {any} answer
 */
export function answerText(answer) {
  const parts = [...(answer.labels ?? [])];
  if (answer.words) parts.push(`“${answer.words}”`);
  return parts.join(', ') || 'no option';
}

/**
 * A decision as a row: its number in the margin at its left, its title, its consequence and the
 * marks of the view it is drawn in.
 * @param {Block} decision
 * @param {Context} context
 * @param {Record<string, any>} [attributes]
 */
function decisionRow(decision, context, attributes = {}) {
  const body = decision.version.body;
  return h(
    'div',
    { ...attributes, class: ['decision-line', attributes.class] },
    h('span', { class: 'decision-number' }, `D${decision.number ?? ''}`),
    h('h4', { class: 'decision-title' }, body.title),
    markdown(body.consequenceHtml, body.consequence, 'consequence'),
    context.marks?.(decision) ?? null,
  );
}

/**
 * The line of an answered question: its prompt where the decisions it became title it, its answer
 * marked with a check, who gave it, when and on which channel.
 * @param {any} body
 * @param {any} answer
 * @param {boolean} decided
 */
function answerLine(body, answer, decided) {
  const dot = () => h('span', { class: 'dot', 'aria-hidden': 'true' }, '·');
  return h(
    'p',
    { class: 'answer' },
    decided ? [h('span', { class: 'answer-prompt' }, body.prompt), dot()] : null,
    h('span', { class: 'answer-text' }, icon('check'), answerText(answer)),
    dot(),
    byline(answer, icon('person')),
  );
}

/**
 * A question in the timeline: its card as the panel draws it, read only, titled by its prompt with
 * its header and its state at its right, its options as cards, those chosen bordered. Once
 * answered it is drawn as the decisions that settle it, or titled by its prompt where none does,
 * then the line of its answer, with its context and its options folded beneath.
 * @param {Block} block
 * @param {Context} context
 */
function question(block, context) {
  const body = block.version.body;
  const decisions = context.decisions.get(block.key) ?? [];
  const answer = block.answer;
  const chosen = new Set(answer?.labels ?? []);
  const cards = body.options.map((/** @type {any} */ option) =>
    optionCard('div', { class: 'option' }, {
      chosen: chosen.has(option.label),
      recommended: option.recommended,
      label: h('span', { class: 'option-label' }, option.label),
      after: [markdown(option.detailHtml, option.detail, 'option-detail')],
    }),
  );
  const own = answer?.words
    ? optionCard('div', { class: 'option own-words' }, {
      chosen: true,
      label: h('span', { class: 'option-label' }, 'In your own words'),
      after: [h('p', { class: 'option-detail' }, answer.words)],
    })
    : null;
  const options = [optionGrid(cards), own];
  const context_ = body.contextHtml ? html(body.contextHtml, 'prose context') : null;
  const decided = decisions.map((decision) => decisionRow(decision, context, { id: `block-${decision.id}`, dataset: { key: decision.key } }));
  if (answer) {
    return [
      decided.length ? decided : h('h4', { class: 'prompt' }, body.prompt),
      answerLine(body, answer, decided.length > 0),
      answer.notes ? h('p', { class: 'answer-notes' }, answer.notes) : null,
      kept.details(
        { path: `${block.key}/options`, open: false },
        { class: 'fold' },
        h('summary', {}, decisions.length ? 'Context and options' : 'The options'),
        context_,
        options,
      ),
    ];
  }
  const waiting = context.waiting.has(block.key);
  const head = questionHead(body, { state: waiting ? 'Waits on you' : 'Not chosen yet', tone: waiting ? 'waiting' : undefined });
  return [
    decided,
    head,
    context_,
    options,
    waiting
      ? h(
          'p',
          { class: 'waits' },
          'This waits on you. ',
          context.onAnswer
            ? h('button', { type: 'button', class: 'link', onclick: () => context.onAnswer?.(block) }, 'Answer it')
            : null,
        )
      : null,
  ];
}

/**
 * An approval or a plan: its title, its outcome once decided, and its text; while it waits, what
 * decides it where the view decides it, and else the link to where the person decides it.
 * @param {Block} block
 * @param {Context} context
 * @param {Node | null} here
 */
function decidable(block, context, here) {
  const body = block.version.body;
  const outcome = block.outcome;
  const head = h(
    'header',
    { class: 'block-head' },
    h('span', { class: 'kind' }, KINDS[block.kind]),
    h('h4', {}, body.title),
  );
  // The outcome is given once, in the line that names who decided it and when.
  const decided = outcome
    ? h(
        'p',
        { class: 'outcome' },
        h('span', { class: ['verdict-word', `verdict--${outcome.verdict}`] }, outcome.verdict === 'approved' ? 'Approved' : 'Rejected'),
        ' ',
        byline(outcome),
        outcome.reason
          ? h('span', { class: 'reason' }, `: ${outcome.reason}`)
          : outcome.verdict === 'rejected'
            ? h('span', { class: 'reason is-none' }, ', with no reason given')
            : null,
      )
    : null;
  const waiting = context.waiting.has(block.key);
  return [
    head,
    decided,
    body.path ? h('p', { class: 'path' }, body.path) : null,
    block.kind === 'plan'
      ? h('p', { class: 'plan-mode' }, PLAN_APPROVAL)
      : null,
    // What waits on the person stands open; what is decided folds to its head and its outcome.
    foldedRest(block, context, block.kind === 'plan' ? 'The plan' : 'What was sent', html(body.html ?? '', 'prose'), waiting),
    here ?? (waiting
      ? h(
          'p',
          { class: 'waits' },
          'This waits on you. ',
          context.onAnswer
            ? h('button', { type: 'button', class: 'link', onclick: () => context.onAnswer?.(block) }, 'Decide it')
            : null,
        )
      : null),
  ];
}

const TASK_STATES = { open: 'Open', active: 'Active', done: 'Done', dropped: 'Dropped' };

/**
 * What a block holds beyond its head and its short words: in a view that folds it, behind a fold
 * titled `title`, folded unless `open`; else as it is.
 * @param {Block} block
 * @param {Context} context
 * @param {string} title
 * @param {Node | Node[] | null} rest
 * @param {boolean} [open]
 */
function foldedRest(block, context, title, rest, open = false) {
  if (!context.folded || !rest) return rest;
  return kept.details({ path: `${block.key}/rest`, open }, { class: 'fold block-rest' }, h('summary', {}, title), rest);
}

/**
 * Why a task was dropped, where it was and says why.
 * @param {any} body the task's current version
 */
export function dropReason(body) {
  return body.state === 'dropped' && body.reason ? h('p', { class: 'task-dropped' }, `Dropped: ${body.reason}`) : null;
}

/**
 * @param {Block} block
 * @param {Context} context
 */
function task(block, context) {
  const body = block.version.body;
  return [
    h(
      'header',
      { class: 'block-head' },
      h('span', { class: ['state', `state--${body.state}`] }, TASK_STATES[body.state] ?? body.state),
      body.type === 'fix' ? h('span', { class: ['task-type', 'task-type--fix'], title: 'A fix the person asked for' }, 'Fix') : null,
      h('h4', {}, body.title),
    ),
    body.assignee ? h('p', { class: 'task-assignee' }, 'Assigned to ', actor(body.assignee, assignee(body.assignee))) : null,
    dropReason(body),
    foldedRest(block, context, 'What it does', markdown(body.detailHtml, body.detail, 'detail')),
  ];
}

/**
 * @param {Block} block
 * @param {Context} context
 */
function loft(block, context) {
  const body = block.version.body;
  return [
    h('header', { class: 'block-head' }, h('span', { class: 'kind' }, KINDS.loft), h('h4', {}, VIEW_NAMES[body.view] ?? body.view)),
    markdown(body.noteHtml, body.note, 'note'),
    foldedRest(block, context, 'The view', loftView(body, { branch: context.branch, key: block.key })),
  ];
}

const VIEW_NAMES = {
  'spec-change': 'Spec change',
  findings: 'Check findings',
  trace: 'Trace coverage',
  decision: 'Decision',
  publish: 'Publish state',
};

/**
 * Who wrote the block, its version and when, and its earlier versions.
 * @param {Block} block
 */
function meta(block) {
  const version = block.version;
  const first = (block.versions ?? []).find((each) => each.number === 1)
    ?? (version.number === 1 ? version : null);
  const earlier = (block.versions ?? []).filter((each) => each.key !== version.key).reverse();
  const verdicts = new Map(
    block.kind === 'approval' || block.kind === 'plan' ? decidedVersions(block).map(({ version: each, decided }) => [each.key, decided]) : [],
  );
  return h(
    'footer',
    { class: 'block-meta' },
    h('span', { class: 'who' }, actor(version.act.by)),
    h('span', {}, `version ${version.number}`),
    h('span', {}, 'Created ', first ? h('time', { datetime: first.act.at }, when(first.act.at)) : 'unavailable'),
    version.number > 1
      ? h('span', {}, 'Updated ', h('time', { datetime: version.act.at }, when(version.act.at)))
      : null,
    earlier.length
      ? kept.details(
          { path: `${block.key}/versions`, open: false },
          { class: 'versions' },
          h('summary', {}, count(earlier.length, 'earlier version')),
          h(
            'ol',
            {},
            earlier.map((each) =>
              h(
                'li',
                {},
                h('span', { class: 'version-head' }, `Version ${each.number}, by `, actor(each.act.by), `, ${when(each.act.at)}`),
                verdicts.has(each.key) ? versionVerdict(verdicts.get(each.key)) : null,
                earlierBody(each.body),
              ),
            ),
          ),
        )
      : null,
  );
}

/**
 * The verdict that decided an earlier version of an approval or a plan: who approved or rejected
 * it and when, with a rejection's reason.
 * @param {any} decided
 */
function versionVerdict(decided) {
  if (!decided) return h('p', { class: 'version-verdict is-none' }, 'Not decided');
  return h(
    'p',
    { class: ['version-verdict', `verdict--${decided.verdict}`] },
    `${decided.verdict === 'approved' ? 'Approved' : 'Rejected'} by ${who(decided.act.by)}, `,
    h('time', { datetime: decided.act.at }, when(decided.act.at)),
    decided.reason ? `: ${decided.reason}` : null,
  );
}

/** @param {any} body */
function earlierBody(body) {
  const title = body.title ?? body.prompt ?? body.header;
  return [
    title ? h('strong', {}, title) : null,
    body.html ? html(body.html, 'prose') : null,
    markdown(body.goalHtml, body.goal, 'earlier-goal'),
  ];
}
