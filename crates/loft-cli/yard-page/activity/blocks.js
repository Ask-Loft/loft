// Each block drawn by its kind, from its current version: a note, a question with the decisions
// that settle it drawn at its head, an approval or a plan with its outcome, a task, a decision
// whose question is not in Yard Log, and a `loft` view. Each card offers who wrote it, its
// version and when, and its earlier versions, an approval's and a plan's each with its verdict.
// A block drawn in an Assembly's view also shows the marks that view draws for it.

import { h, html, markdown } from '../dom.js';
import { assignee, count, when, who } from '../format.js';
import * as kept from '../kept.js';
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
 *   marks?: Marks }} Context
 */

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
 * Who acted, when and where.
 * @param {any} response
 */
export function byline(response) {
  const channel = CHANNELS[response.channel] ?? response.channel ?? '';
  return h(
    'span',
    { class: 'byline' },
    h('span', { class: 'who' }, who(response.act?.by)),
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
  const classes = [
    'block',
    `block--${block.kind}`,
    body.tone ? `tone--${body.tone}` : null,
    marked ? 'is-new' : null,
    waiting ? 'is-waiting' : null,
  ];
  return h(
    'article',
    { class: classes, id: `block-${block.id}`, dataset: { key: block.key, kind: block.kind } },
    content(block, context),
    context.marks?.(block) ?? null,
    marked ? h('span', { class: 'new-mark' }, 'New since your last visit') : null,
    meta(block),
  );
}

/**
 * @param {Block} block
 * @param {Context} context
 */
function content(block, context) {
  switch (block.kind) {
    case 'note':
      return note(block);
    case 'question':
      return question(block, context);
    case 'approval':
    case 'plan':
      return decidable(block, context);
    case 'decision':
      return decision(block);
    case 'task':
      return task(block);
    case 'loft':
      return loft(block, context);
    default:
      return h('p', {}, `A ${block.kind} block, which this page does not draw.`);
  }
}

/** @param {Block} block */
function note(block) {
  const body = block.version.body;
  const tone = body.tone ? h('span', { class: ['tone-word', `tone--${body.tone}`] }, body.tone) : null;
  const text = html(body.html ?? '', 'prose');
  if (body.folded) {
    return kept.details(
      { path: `${block.key}/note`, open: false },
      { class: 'fold' },
      h('summary', {}, h('span', { class: 'kind' }, KINDS.note), ' ', body.title ?? 'A folded note', ' ', tone),
      text,
    );
  }
  return [
    h('header', { class: 'block-head' }, h('span', { class: 'kind' }, KINDS.note), body.title ? h('h4', {}, body.title) : null, tone),
    text,
  ];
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
 * A question in the timeline: its card as the panel draws it, read only, headed by its header and
 * its state, or by the decisions that settle it; its options as lettered cards, those chosen
 * outlined, folded beneath the answer once it is answered.
 * @param {Block} block
 * @param {Context} context
 */
function question(block, context) {
  const body = block.version.body;
  const decisions = context.decisions.get(block.key) ?? [];
  const answer = block.answer;
  const chosen = new Set(answer?.labels ?? []);
  const cards = body.options.map((option, index) =>
    optionCard('div', { class: 'option' }, {
      index,
      chosen: chosen.has(option.label),
      recommended: option.recommended,
      label: h('span', { class: 'option-label' }, option.label),
      after: [markdown(option.detailHtml, option.detail, 'option-detail')],
    }),
  );
  const own = answer?.words
    ? optionCard('div', { class: 'option own-words' }, {
      index: body.options.length,
      chosen: true,
      label: h('span', { class: 'option-label' }, 'In your own words'),
      after: [h('p', { class: 'option-detail' }, answer.words)],
    })
    : null;
  const options = [optionGrid(cards), own];
  const context_ = body.contextHtml ? html(body.contextHtml, 'prose context') : null;
  const prompt = h('p', { class: 'prompt' }, body.prompt);
  const waiting = context.waiting.has(block.key);
  const state = answer ? answerText(answer) : waiting ? 'Waits on you' : 'Not chosen yet';
  const head = questionHead(body.header, state, answer ? 'answered' : waiting ? 'waiting' : undefined);
  const decided = decisions.length
    ? h(
        'header',
        { class: 'decision-head' },
        decisions.map((decision) =>
          h(
            'div',
            { class: 'decision-line', id: `block-${decision.id}`, dataset: { key: decision.key } },
            h('span', { class: 'decision-number' }, `Decision ${decision.number ?? ''}`.trim()),
            h('h4', {}, decision.version.body.title),
            markdown(decision.version.body.consequenceHtml, decision.version.body.consequence, 'consequence'),
            context.marks?.(decision) ?? null,
          ),
        ),
      )
    : null;
  if (answer) {
    const answered = h(
      'p',
      { class: 'answer' },
      h('span', { class: 'answer-text' }, answerText(answer)),
      ' ',
      byline(answer),
      answer.notes ? h('span', { class: 'answer-notes' }, ` ${answer.notes}`) : null,
    );
    return [
      decided,
      head,
      prompt,
      answered,
      kept.details(
        { path: `${block.key}/options`, open: false },
        { class: 'fold' },
        h('summary', {}, decisions.length ? 'Context and options' : 'The options'),
        context_,
        options,
      ),
    ];
  }
  return [
    decided,
    head,
    prompt,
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
 * @param {Block} block
 * @param {Context} context
 */
function decidable(block, context) {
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
    html(body.html ?? '', 'prose'),
    waiting
      ? h(
          'p',
          { class: 'waits' },
          'This waits on you. ',
          context.onAnswer
            ? h('button', { type: 'button', class: 'link', onclick: () => context.onAnswer?.(block) }, 'Decide it')
            : null,
        )
      : null,
  ];
}

/** @param {Block} block */
function decision(block) {
  const body = block.version.body;
  return [
    h('header', { class: 'block-head' }, h('span', { class: 'decision-number' }, `Decision ${block.number ?? ''}`.trim()), h('h4', {}, body.title)),
    markdown(body.consequenceHtml, body.consequence, 'consequence'),
  ];
}

const TASK_STATES = { open: 'Open', active: 'Active', done: 'Done', dropped: 'Dropped' };

/** @param {Block} block */
function task(block) {
  const body = block.version.body;
  return [
    h(
      'header',
      { class: 'block-head' },
      h('span', { class: ['state', `state--${body.state}`] }, TASK_STATES[body.state] ?? body.state),
      body.type === 'fix' ? h('span', { class: ['task-type', 'task-type--fix'], title: 'A fix the person asked for' }, 'Fix') : null,
      h('h4', {}, body.title),
    ),
    body.assignee ? h('p', { class: 'task-assignee' }, `Assigned to ${assignee(body.assignee)}`) : null,
    markdown(body.detailHtml, body.detail, 'detail'),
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
    loftView(body, { branch: context.branch, key: block.key }),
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
    h('span', { class: 'who' }, who(version.act.by)),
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
                h('span', { class: 'version-head' }, `Version ${each.number}, by ${who(each.act.by)}, ${when(each.act.at)}`),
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
