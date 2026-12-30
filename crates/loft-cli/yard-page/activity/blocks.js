// Each block drawn by its kind, from its current version: a note, a question, drawn once answered
// as the decisions that settle it, an approval or a plan with its outcome, a task, a decision
// whose question is not in Yard Log, and a `loft` view. Each card offers who wrote it, its
// version and when, and its earlier versions, an approval's and a plan's each with its verdict,
// and the person's comments on it with who made them and when.
// A block drawn in an Assembly's view also shows the marks that view draws for it, and a question
// that waits there is drawn as the form that answers it.

import { h, html, markdown } from '../dom.js';
import { assignee, count, hostName, when, who } from '../format.js';
import { actor, named } from '../agents.js';
import * as kept from '../drawing/kept.js';
import { PLAN_APPROVAL } from '../answers/answers.js';
import { loftView } from '../loft/index.js';
import { icon } from '../drawing/icons.js';
import { optionCard, optionGrid, questionHead } from '../answers/question-card.js';
import { commentList } from '../answers/comment.js';
import { decidedVersions } from './yard-log.js';

/**
 * @typedef {import('./yard-log.js').Block} Block
 * @typedef {(block: Block) => Node | null} Marks What the view a block is drawn in shows of it
 *   beside what any block shows, such as an Assembly's marks.
 * @typedef {{ blocks: Map<string, Block>, decisions: Map<string, Block[]>, marked: Set<string>,
 *   waiting: Set<string>, onAnswer?: (block: Block) => void, branch?: string,
 *   marks?: Marks, gap?: Marks, replaced?: Map<string, import('./yard-log.js').Replaced>,
 *   onBlock?: (key: string) => void, answerHere?: (block: Block) => Node | null, folded?: boolean }} Context
 *   `folded` draws each block as its head and its short words, what it holds beyond them folded
 *   beneath, as an Assembly's record lists them. `answerHere` draws what
 *   answers a block that waits where the view answers it, the form of a question or the bar that
 *   decides an approval or a plan, and none where it does not. `gap` draws what a question that
 *   raises a gap of a sub-assembly stands on, beside its prompt, whether it is asked, open or
 *   answered.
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
    actor(response.act?.by),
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
  const asking = block.kind === 'question' && here !== null;
  const settled = isSettled(block, context);
  const classes = [
    'block',
    `block--${block.kind}`,
    body.tone ? `tone--${body.tone}` : null,
    marked ? 'is-new' : null,
    waiting ? 'is-waiting' : null,
    here ? 'is-answered-here' : null,
    settled ? 'is-settled' : null,
    numbered(block, context) ? 'has-number' : null,
  ];
  return h(
    'article',
    { class: classes, id: `block-${block.id}`, dataset: { key: block.key, kind: block.kind } },
    asking ? [here, context.gap?.(block) ?? null] : content(block, context, here),
    // What answers a block here shows its comments with the field that sends another.
    here ? null : commentList(block),
    // A question answered here asks, and says no more: not where it was asked, nor who wrote it. What
    // is settled in an Assembly's record says both in its own line and its fold.
    asking || settled ? null : context.marks?.(block) ?? null,
    marked ? newMark() : null,
    asking || settled ? null : meta(block),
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
      return isSettled(block, context) ? [decisionRow(block, context, {}, takenBy(block)), earlierOf(block)] : decisionRow(block, { ...context, marks: undefined });
    case 'task':
      return task(block, context);
    case 'loft':
      return loft(block, context);
    default:
      return h('p', {}, `A ${block.kind} block, which this page does not draw.`);
  }
}

/** The star that marks what is new since the person's last visit, its words given on hover. */
export function newMark() {
  const words = 'New since your last visit';
  return h('span', { class: 'new-mark', title: words }, icon('new'), h('span', { class: 'sr-only' }, words));
}

/**
 * Whether a block is drawn in an Assembly's record, which gives its marks, as what was settled: an
 * answered question, or a decision that settles none drawn there.
 * @param {Block} block
 * @param {Context} context
 */
function isSettled(block, context) {
  return Boolean(context.marks) && (block.kind === 'decision' || (block.kind === 'question' && Boolean(block.answer)));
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
 * A note folded to its title, as the study of a station's record lists it, and opened, its tone
 * beside the title, its Markdown, its marks and who wrote it, its version and when. The person's fold is
 * kept, as a folded note's is.
 * @param {Block} block
 * @param {Context} context
 */
export function noteFold(block, context) {
  const body = block.version.body;
  return kept.details(
    { path: `${block.key}/note`, open: false },
    {
      class: ['note-fold', body.tone ? `tone--${body.tone}` : null],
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
 * A decision as a row: its number in the margin at its left, its title and who decided it where
 * the view says so, its consequence and the marks of the view it is drawn in.
 * @param {Block} decision
 * @param {Context} context
 * @param {Record<string, any>} [attributes]
 * @param {Node | null} [by]
 */
function decisionRow(decision, context, attributes = {}, by = null) {
  const body = decision.version.body;
  const title = h('h4', { class: 'decision-title' }, body.title);
  return h(
    'div',
    { ...attributes, class: ['decision-line', attributes.class] },
    h('span', { class: 'decision-number' }, `D${decision.number ?? ''}`),
    by ? titleRow(title, by) : title,
    markdown(body.consequenceHtml, body.consequence, 'consequence'),
    context.marks?.(decision) ?? null,
  );
}

/**
 * Who took a decision, in words: the person, or the agent with its host and the model it ran on.
 * @param {any} taken
 */
function takenWords(taken) {
  if (taken.name) return `Decided by ${taken.name}`;
  const agent = taken.agent || taken.agentType ? `the ${taken.agentType ?? ''} subagent`.replace('  ', ' ') : 'the main agent';
  return `Decided by ${agent}${taken.host ? ` in ${hostName(taken.host)}` : ''}${taken.model ? ` on ${taken.model}` : ''}`;
}

/**
 * Who settled something and when, as it stands after its title in an Assembly's record: the badge
 * of the person, or of the agent as `agent` or the subagent's type, what they did and what is known
 * of the time given while each is pointed at and to a reader.
 * @param {any} by
 * @param {{ told: string, at: string, when: string | null }} words
 */
function settledBy(by, { told, at, when: known }) {
  return h(
    'p',
    { class: 'settled-by' },
    h('span', { class: 'byline', title: told }, h('span', { 'aria-hidden': 'true' }, actor(by, by?.name ?? by?.agentType ?? (by?.agent ? 'subagent' : 'agent'))), h('span', { class: 'sr-only' }, told)),
    h('time', { datetime: at, title: known }, when(at)),
  );
}

/**
 * Who took a decision drawn in an Assembly's record, and when: as the person answered the question
 * it settles, where it is drawn with one, or else as it was written.
 * @param {Block} decision
 * @param {any} [answer]
 */
function takenBy(decision, answer) {
  const { act, body, number } = decision.version;
  const taken = body.takenBy ?? answer?.act?.by ?? act.by;
  return settledBy(taken, {
    told: takenWords(taken),
    at: answer?.act?.at ?? act.at,
    when: answer ? answeredWords(answer) : `Version ${number}, written by ${who(act.by)}`,
  });
}

/**
 * Who answered a question that no decision drawn with it settles, and when.
 * @param {any} answer
 */
function answeredBy(answer) {
  return settledBy(answer.act?.by, { told: `Answered by ${who(answer.act?.by)}`, at: answer.act?.at, when: answeredWords(answer) });
}

/**
 * A title with who settled it and when after it.
 * @param {Node} title
 * @param {Node} by
 */
function titleRow(title, by) {
  return h('div', { class: 'title-row' }, title, by);
}

/** Who answered a question, and on which channel. @param {any} answer */
function answeredWords(answer) {
  return [`Answered by ${who(answer.act?.by)}`, CHANNELS[answer.channel]].filter(Boolean).join(' ');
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
    byline(answer),
  );
}

/**
 * The title of a question whose decision was replaced: the decision it had, muted, beside the one
 * that took its place, an icon with its number, which it leads to.
 * @param {import('./yard-log.js').Replaced} replaced
 * @param {Context} context
 */
function replacedTitle({ decision, was }, context) {
  const number = `D${decision.number ?? ''}`;
  const words = [icon('replaced'), h('span', { class: 'sr-only' }, 'Replaced by '), number];
  const title = `Replaced by ${number}: ${decision.version.body.title}`;
  return h(
    'div',
    { class: 'replaced' },
    h('h4', { class: 'decision-title' }, was.body.title),
    context.onBlock ? h('button', { type: 'button', class: 'replaced-by', title, onclick: () => context.onBlock?.(decision.key) }, words) : h('span', { class: 'replaced-by', title }, words),
  );
}

/**
 * What heads the fold of an answered question in an Assembly's record: its prompt where its title
 * is not it, and its answer marked with a check.
 * @param {any} body
 * @param {any} answer
 * @param {boolean} prompted
 */
function answeredHead(body, answer, prompted) {
  return [prompted ? [h('span', { class: 'answer-prompt' }, body.prompt), ' '] : null, h('span', { class: 'answer-text' }, icon('check'), h('span', { class: 'sr-only' }, 'Answer: '), answerText(answer))];
}

/**
 * A question in the timeline: its card as the panel draws it, read only, titled by its prompt with
 * its header and its state at its right, its options as cards, those chosen bordered. Once
 * answered it is drawn as the decisions that settle it, or titled by its prompt where none does,
 * then the line of its answer, with its context and its options folded beneath. In an Assembly's
 * record who decided and when stand after the title, as every decision's do, and the question
 * and its answer head the fold, which also holds where it was asked and who wrote it; one whose
 * decision was replaced is titled by it.
 * @param {Block} block
 * @param {Context} context
 */
function question(block, context) {
  const body = block.version.body;
  const decisions = context.decisions.get(block.key) ?? [];
  const answer = block.answer;
  const chosen = new Set(answer?.labels ?? []);
  const cards = body.options.map((/** @type {any} */ option, /** @type {number} */ index) =>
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
      chosen: true,
      label: h('span', { class: 'option-label' }, 'In your own words'),
      after: [h('p', { class: 'option-detail' }, answer.words)],
    })
    : null;
  const options = [optionGrid(cards), own];
  const context_ = body.contextHtml ? html(body.contextHtml, 'prose context') : null;
  const settled = isSettled(block, context);
  const decided = decisions.map((decision) => decisionRow(decision, context, { id: `block-${decision.id}`, dataset: { key: decision.key } }, settled ? takenBy(decision, answer) : null));
  const gap = context.gap?.(block) ?? null;
  if (answer) {
    const replaced = settled && !decided.length ? context.replaced?.get(block.key) : undefined;
    const prompt = h('h4', { class: 'prompt' }, body.prompt);
    return [
      decided.length ? decided : settled ? titleRow(replaced ? replacedTitle(replaced, context) : prompt, answeredBy(answer)) : prompt,
      gap,
      settled ? null : answerLine(body, answer, decided.length > 0),
      answer.notes ? h('p', { class: 'answer-notes' }, answer.notes) : null,
      kept.details(
        { path: `${block.key}/options`, open: false },
        { class: 'fold' },
        h('summary', {}, settled ? answeredHead(body, answer, Boolean(decided.length || replaced)) : decisions.length ? 'Context and options' : 'The options'),
        context_,
        options,
        settled ? [context.marks?.(block) ?? null, meta(block)] : null,
      ),
    ];
  }
  const waiting = context.waiting.has(block.key);
  const head = questionHead(body, { state: waiting ? 'Waits on you' : 'Not chosen yet', tone: waiting ? 'waiting' : undefined });
  return [
    decided,
    head,
    gap,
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

/** Each type of task that is marked, by its word: the mark's text and what it says on hover. */
const TASK_TYPES = new Map([
  ['fix', ['Fix', 'A fix the person asked for']],
  ['review', ['Review', 'A review of the change']],
]);

/**
 * The mark of a task of the type `type`; a regular task has none.
 * @param {string} type
 */
function typeMark(type) {
  const mark = TASK_TYPES.get(type);
  return mark ? h('span', { class: ['task-type', `task-type--${type}`], title: mark[1] }, mark[0]) : null;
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
      typeMark(body.type),
      h('h4', {}, body.title),
    ),
    body.assignee ? h('p', { class: 'task-assignee' }, 'Assigned to ', named(body.assignee, assignee(body.assignee))) : null,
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
  return h(
    'footer',
    { class: 'block-meta' },
    actor(version.act.by),
    h('span', {}, `version ${version.number}`),
    h('span', {}, 'Created ', first ? h('time', { datetime: first.act.at }, when(first.act.at)) : 'unavailable'),
    version.number > 1
      ? h('span', {}, 'Updated ', h('time', { datetime: version.act.at }, when(version.act.at)))
      : null,
    earlierOf(block),
  );
}

/**
 * The earlier versions of a block, the latest first, folded beneath their count; none where it has
 * one version.
 * @param {Block} block
 */
function earlierOf(block) {
  const earlier = (block.versions ?? []).filter((each) => each.key !== block.version.key).reverse();
  if (!earlier.length) return null;
  const verdicts = new Map(
    block.kind === 'approval' || block.kind === 'plan' ? decidedVersions(block).map(({ version: each, decided }) => [each.key, decided]) : [],
  );
  return kept.details(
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
          h('span', { class: 'version-head' }, `Version ${each.number}, by `, actor(each.act.by), ` ${when(each.act.at)}`),
          verdicts.has(each.key) ? versionVerdict(verdicts.get(each.key)) : null,
          earlierBody(each.body),
        ),
      ),
    ),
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
    `${decided.verdict === 'approved' ? 'Approved' : 'Rejected'} by `,
    actor(decided.act.by),
    ' ',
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
