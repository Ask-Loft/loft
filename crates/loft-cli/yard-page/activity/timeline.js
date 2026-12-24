// The timeline, as Loft Web lists what a page holds beside a pane of the one chosen: at its left,
// the stages of a branch's Yard Log in their order on a rail, each with its title, its status in a
// word and a color, the agent that owns it and the counts of its blocks that wait on the person
// and that changed since the last visit, a line where the stages done or dropped end and the
// planned ones begin, and each stage open to its blocks or folded to its row; while Yard Log holds
// a single stage, its blocks in place of it, each drawn as a stage's row is. At its right, the
// stage chosen, with its goal and each of its blocks in full, those written during one stretch of
// plan or spec mode drawn under a band. A splitter between them sets the list's width.

import { h, markdown, svg } from '../dom.js';
import { separator } from '../shell/separator.js';
import * as kept from '../drawing/kept.js';
import * as prefs from '../prefs.js';
import { count, length, ms, when, who } from '../format.js';
import { actor } from '../agents.js';
import { agentLabel, drawnInQuestion, grouped, guardDid, ordered, withGuards } from './yard-log.js';
import { card } from './blocks.js';
import { consultLine } from './consult-line.js';
import { summary } from './consulted.js';

const STATUS = { planned: 'Planned', active: 'Active', done: 'Done', dropped: 'Dropped' };

const KINDS = { note: 'Note', question: 'Question', approval: 'Approval', plan: 'Plan', decision: 'Decision', task: 'Task', loft: 'Loft' };

/** Each kind's icon beneath a stage of the list, drawn in light strokes on a square of 16. */
export const KIND_ICONS = {
  note: ['M4 2.5h5.5L12 5v8.5H4z', 'M6.25 8h3.5M6.25 10.5h3.5'],
  question: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 1 0 0-12.5z', 'M6.25 6.25a1.75 1.75 0 1 1 2.5 1.6c-.5.25-.75.6-.75 1.15v.5', 'M8 11.25v.5'],
  approval: ['M8 1.75a6.25 6.25 0 1 0 0 12.5a6.25 6.25 0 1 0 0-12.5z', 'M5.5 8.25l1.75 1.75 3.25-3.5'],
  plan: ['M5.5 3H3.5v10.5h9V3h-2', 'M6 2h4v2H6z', 'M5.75 7.5h4.5M5.75 10h3'],
  decision: ['M8 14V8.5L4.5 4M8 8.5L11.5 4', 'M3.5 6.25V3.5h2.75M12.5 6.25V3.5H9.75'],
  task: ['M3 3h10v10H3z', 'M5.5 8l1.75 1.75L10.75 6'],
  loft: ['M5.75 3.5v9h5'],
};

/**
 * A block's kind as a small light icon, named to a reader and while the pointer rests on it.
 * @param {string} kind
 */
export function kindIcon(kind) {
  const name = KINDS[/** @type {keyof typeof KINDS} */ (kind)] ?? kind;
  const paths = KIND_ICONS[/** @type {keyof typeof KIND_ICONS} */ (kind)] ?? KIND_ICONS.note;
  return h(
    'span',
    { class: 'kind-icon', role: 'img', 'aria-label': name, title: name, dataset: { kind } },
    svg('svg', { viewBox: '0 0 16 16', width: 14, height: 14, 'aria-hidden': 'true' }, paths.map((d) => svg('path', { d }))),
  );
}

/** The list's width: its default, its bounds and the step of an arrow key, in pixels. */
export const LIST = { width: 360, least: 240, most: 640, step: 16 };

/**
 * @typedef {import('./blocks.js').Context & {
 *   order: 'newest' | 'oldest', modes: any[], guards?: import('./yard-log.js').GuardMark[], now: number,
 *   chosen?: { stage?: string, block?: string },
 *   onChoose?: (stage: string, block?: string) => void,
 *   consulted?: Map<string, import('./consulted.js').StageSums>, unbanded?: boolean,
 * }} TimelineContext
 * `unbanded` draws no band around what was written in plan or spec mode, as in an Assembly's record.
 */

/**
 * The stage chosen: the one the address names, or the stage of the block it names, else the first
 * `active` stage in the order shown, else the first stage.
 * @param {any[]} list the stages in the order shown
 * @param {{ stage?: string, block?: string }} [chosen]
 */
export function chosenStage(list, chosen = {}) {
  const named = list.find((stage) => stage.id === chosen.stage);
  if (named) return named;
  const holding = chosen.block ? list.find((stage) => (stage.blocks ?? []).some((block) => block.id === chosen.block)) : undefined;
  return holding ?? list.find((stage) => stage.version.body.status === 'active') ?? list[0];
}

/**
 * @param {any} log
 * @param {TimelineContext} given
 */
export function timeline(log, given) {
  const context = { ...given, consulted: given.consulted ?? summary(log.consultationSums).byStage };
  const { list, line } = ordered(log.stages ?? [], context.order);
  if (!list.length) return h('p', { class: 'empty' }, 'No stage has been written yet.');
  const chosen = chosenStage(list, context.chosen);
  const items = [];
  if (list.length === 1) items.push(...shownBlocks(chosen, context).map((block) => blockStation(chosen, block, context)));
  else list.forEach((stage, index) => {
    if (index === line) {
      const words = context.order === 'oldest' ? 'Planned from here on' : 'Planned above this line';
      items.push(h('li', { class: 'rail-line' }, h('span', {}, words)));
    }
    items.push(stageRow(stage, stage === chosen, context));
  });
  return h(
    'div',
    { class: 'timeline', style: `--list: ${listWidth()}px`, parts: true },
    h('nav', { class: 'stage-list', 'aria-label': 'Stages', parts: true }, h('ol', { class: 'stages', parts: true }, items)),
    splitter(),
    h('div', { class: 'stage-pane', id: 'stage-pane', parts: true }, stagePane(chosen, context)),
  );
}

/** The list's width this browser keeps, within its bounds. */
function listWidth() {
  const kept = prefs.size('split');
  return kept === null ? LIST.width : bounded(kept);
}

/** @param {number} width */
function bounded(width) {
  return Math.round(Math.min(LIST.most, Math.max(LIST.least, width)));
}

/**
 * The splitter between the list and the pane: dragged, or moved by the arrow keys left and right,
 * it narrows and widens the list, and the browser keeps the width.
 */
function splitter() {
  let width = listWidth();
  const handle = separator({
    axis: 'x',
    step: LIST.step,
    attributes: {
      class: 'splitter',
      'aria-label': 'Width of the list of stages',
      'aria-controls': 'stage-pane',
      'aria-valuemin': LIST.least,
      'aria-valuemax': LIST.most,
      'aria-valuenow': width,
    },
    read: () => width,
    show: (size) => {
      width = bounded(size);
      handle.parentElement?.style.setProperty('--list', `${width}px`);
      handle.setAttribute('aria-valuenow', String(width));
    },
    keep: () => prefs.set('split', String(width)),
  });
  return handle;
}

/** A chevron, pointing right while folded and down while open. */
function chevron() {
  return svg('svg', { class: 'chevron', viewBox: '0 0 16 16', width: 14, height: 14, 'aria-hidden': 'true' }, svg('path', { d: 'M6 4l4 4-4 4' }));
}

/** A stage's blocks, but those drawn in the question they answer. @param {any} stage @param {TimelineContext} context */
function shownBlocks(stage, context) {
  return (stage.blocks ?? []).filter((block) => !drawnInQuestion(block, context.blocks));
}

/**
 * The button of a row of the list, as a stage's row is drawn: its title on its first line and,
 * on its second, its facts.
 * @param {{ title: any, facts: any[], chosen: boolean, onclick: () => void }} row
 */
function rowButton({ title, facts, chosen, onclick }) {
  return h(
    'button',
    { type: 'button', class: 'stage-choose', 'aria-current': chosen ? 'true' : null, onclick },
    h('span', { class: 'stage-title' }, title),
    h('span', { class: 'stage-facts' }, facts),
  );
}

const STATES = { open: 'Open', active: 'Active', done: 'Done', dropped: 'Dropped' };

/**
 * A block's state as a dot and a word, with the status whose mark its row takes on the rail: a
 * task's state, whether a question was answered, an approval's or a plan's verdict, or that it
 * waits on the person. A note, a decision or a report of Loft has none.
 * @param {any} block
 * @param {TimelineContext} context
 * @returns {[string, string, string] | null} the word, its class and the status of its mark
 */
export function blockState(block, context) {
  if (context.waiting.has(block.key)) return ['Waits on you', 'state--waiting', 'active'];
  const body = block.version.body ?? {};
  if (block.kind === 'task') {
    const state = body.state ?? 'open';
    return [STATES[state] ?? state, `state--${state}`, state === 'open' ? 'planned' : state];
  }
  if (block.kind === 'question') return block.answer ? ['Answered', 'state--done', 'done'] : ['Open', 'state--open', 'planned'];
  if (block.kind === 'approval' || block.kind === 'plan') {
    const verdict = block.outcome?.verdict;
    if (verdict === 'approved') return ['Approved', 'state--done', 'done'];
    if (verdict === 'rejected') return ['Rejected', 'state--dropped', 'dropped'];
    return ['Open', 'state--open', 'planned'];
  }
  return null;
}

/**
 * The row of a block of a lone stage, drawn as a stage's row is: its title, then its kind and,
 * where it has one, its state. Choosing it brings the block into view in the pane.
 * @param {any} stage
 * @param {any} block
 * @param {TimelineContext} context
 */
function blockStation(stage, block, context) {
  const state = blockState(block, context);
  const chosen = context.chosen?.block === block.id;
  return h(
    'li',
    {
      class: ['station', 'station--block', `status--${state?.[2] ?? 'note'}`, chosen ? 'is-chosen' : null, context.marked.has(block.key) ? 'is-new' : null],
      id: `row-${block.id}`,
      dataset: { key: block.key, block: block.id },
    },
    h(
      'div',
      { class: 'list-row' },
      rowButton({
        title: blockTitle(block),
        chosen,
        onclick: () => context.onChoose?.(stage.id, block.id),
        facts: [
          h('span', { class: 'kind' }, KINDS[block.kind] ?? block.kind),
          state ? h('span', { class: ['state', state[1]] }, state[0]) : null,
          context.marked.has(block.key) ? h('span', { class: 'changed-mark' }, 'new') : null,
        ],
      }),
    ),
  );
}

/**
 * A stage's row in the list: the button that folds it, the row that chooses it, and while open
 * the rows of its blocks, each of which chooses it and brings the block into view.
 * @param {any} stage
 * @param {boolean} chosen
 * @param {TimelineContext} context
 */
function stageRow(stage, chosen, context) {
  const body = stage.version.body;
  const blocks = shownBlocks(stage, context);
  const owner = stage.owner;
  const path = `${stage.key}/open`;
  // Open while active or chosen and folded otherwise, unless the person chose otherwise under its
  // status; and open still where the last draw left it open, until the person folds it.
  const fallback = body.status === 'active' || chosen;
  let open = kept.opened(path, fallback, body.status);
  const waits = blocks.filter((block) => context.waiting.has(block.key)).length;
  const marked = blocks.filter((block) => context.marked.has(block.key)).length + (context.marked.has(stage.key) ? 1 : 0);
  const listId = `rows-${stage.id}`;
  const rows = h(
    'ul',
    { class: 'block-rows', id: listId, hidden: !open },
    blocks.map((block) =>
      h(
        'li',
        {},
        h(
          'button',
          {
            type: 'button',
            class: ['block-row', `block-row--${block.kind}`, chosen && context.chosen?.block === block.id ? 'is-chosen' : null, context.waiting.has(block.key) ? 'is-waiting' : null, context.marked.has(block.key) ? 'is-new' : null],
            dataset: { block: block.id },
            onclick: () => context.onChoose?.(stage.id, block.id),
          },
          block.kind === 'task' && block.version?.body?.state === 'active' ? h('span', { class: 'active-dot', role: 'img', 'aria-label': 'Active', title: 'Active' }) : null,
          kindIcon(block.kind),
          h('span', { class: 'block-row-title' }, blockTitle(block)),
        ),
      ),
    ),
  );
  const fold = h(
    'button',
    {
      type: 'button',
      class: 'fold-button',
      'aria-expanded': open ? 'true' : 'false',
      'aria-controls': listId,
      'aria-label': `${open ? 'Fold' : 'Open'} ${body.title}`,
      onclick: (/** @type {Event} */ event) => {
        open = !open;
        kept.set(path, open, fallback, body.status);
        const button = /** @type {HTMLElement} */ (event.currentTarget);
        button.setAttribute('aria-expanded', open ? 'true' : 'false');
        button.setAttribute('aria-label', `${open ? 'Fold' : 'Open'} ${body.title}`);
        rows.hidden = !open;
      },
    },
    chevron(),
  );
  kept.track(fold, { path, open: fallback, basis: body.status });
  return h(
    'li',
    {
      class: ['station', `status--${body.status}`, chosen ? 'is-chosen' : null, context.marked.has(stage.key) ? 'is-new' : null],
      id: `row-${stage.id}`,
      dataset: { key: stage.key },
    },
    h(
      'div',
      { class: 'list-row' },
      fold,
      rowButton({
        title: body.title,
        chosen,
        onclick: () => context.onChoose?.(stage.id),
        facts: [
          h('span', { class: ['status', `status--${body.status}`] }, STATUS[body.status] ?? body.status),
          ownerName(owner),
          waits ? h('span', { class: 'waiting-count', title: `${waits} wait on you` }, `${waits} waiting`) : null,
          marked ? h('span', { class: 'changed-mark', title: `${marked} changed since your last visit` }, `${marked} new`) : null,
          consultLine(context.consulted?.get(stage.key)),
        ],
      }),
    ),
    rows,
  );
}

/**
 * What a block's row in the list calls it, by its kind.
 * @param {any} block
 */
export function blockTitle(block) {
  const body = block.version.body ?? {};
  switch (block.kind) {
    case 'question':
      return body.header || body.prompt || block.id;
    case 'decision':
      return [block.number ? `${block.number}. ` : '', body.title ?? block.id].join('');
    case 'loft':
      return body.view ? `${body.view} view` : block.id;
    case 'note':
      return body.title || firstLine(body.markdown) || block.id;
    default:
      return body.title || block.id;
  }
}

/** @param {string | undefined} text */
function firstLine(text) {
  const line = String(text ?? '').split('\n').find((each) => each.trim()) ?? '';
  return line.replace(/[#*_`>]/g, '').trim().slice(0, 80);
}

/**
 * The agent that owns a stage, where one does.
 * @param {import('../format.js').Actor | undefined} owner
 */
function ownerName(owner) {
  return owner ? h('span', { class: 'owner' }, actor(owner, owner.agent ? `${who(owner)} subagent` : 'main agent')) : null;
}

/**
 * What the head of a stage says above its title: its status, the agent that owns it, its count of
 * blocks and what it consulted.
 * @param {any} stage
 * @param {TimelineContext} context
 */
export function stageKicker(stage, context) {
  const body = stage.version.body;
  return h(
    'p',
    { class: 'pane-kicker' },
    h('span', { class: ['status', `status--${body.status}`] }, STATUS[body.status] ?? body.status),
    ownerName(stage.owner),
    h('span', { class: 'count' }, count(shownBlocks(stage, context).length, 'block')),
    consultLine(context.consulted?.get(stage.key)),
  );
}

/**
 * The blocks of a stage, each drawn by `draw`, those written during one stretch of plan or spec
 * mode under a band unless the context is `unbanded`, with the guards' marks; or that the stage
 * holds none yet.
 * @param {any} stage
 * @param {TimelineContext} context
 * @param {(block: any) => any} [draw]
 */
export function stageBlocks(stage, context, draw = (block) => card(block, context)) {
  // A stage whose only items are guard marks is drawn with them, not said to be empty.
  const blocks = shownBlocks(stage, context);
  const items = withGuards(context.unbanded ? blocks.map((block) => ({ block })) : grouped(blocks, context.modes, context.now), context.guards ?? [], stage.key, context.now);
  if (!items.length) return h('p', { class: 'empty' }, 'No block has been written in this stage yet.');
  return h(
    'div',
    { class: 'blocks', parts: true },
    items.map((item) => {
      if ('stretch' in item) return stretchBand(item, context, draw);
      if ('guard' in item) return guardLine(item);
      return draw(item.block);
    }),
  );
}

/**
 * The stage chosen, in full: its status, the agent that owns it and its count of blocks above its
 * title, its goal and when it started and ended, then each of its blocks.
 * @param {any} stage
 * @param {TimelineContext} context
 */
function stagePane(stage, context) {
  const body = stage.version.body;
  const times = stage.times ?? {};
  return h(
    'section',
    {
      class: ['stage', `status--${body.status}`, context.marked.has(stage.key) ? 'is-new' : null],
      id: `block-${stage.id}`,
      dataset: { key: stage.key },
      'aria-labelledby': 'stage-title',
      parts: true,
    },
    h(
      'header',
      { class: 'stage-head' },
      stageKicker(stage, context),
      h('h2', { class: 'stage-title', id: 'stage-title' }, body.title),
      markdown(body.goalHtml, body.goal, 'goal'),
      times.started
        ? h(
            'p',
            { class: 'stage-times' },
            'Started ',
            h('time', { datetime: times.started }, when(times.started)),
            times.ended ? [', ended ', h('time', { datetime: times.ended }, when(times.ended))] : null,
          )
        : null,
    ),
    stageBlocks(stage, context),
  );
}

/**
 * The blocks written during one stretch of plan or spec mode, each drawn by `draw`, under a band
 * that names it and, where the stage holds more than one agent's blocks, its agent.
 * @param {{ stretch: any, blocks: any[], label?: string, continued?: boolean, guards?: import('./yard-log.js').GuardMark[] }} item
 * @param {import('./blocks.js').Context & { now: number }} context
 * @param {(block: any) => any} draw
 */
function stretchBand(item, context, draw) {
  const { stretch } = item;
  const mode = stretch.mode === 'plan' ? 'Plan mode' : 'Spec mode';
  const lasted = stretch.ended
    ? `for ${length(ms(stretch.ended) - ms(stretch.started))}`
    : `and goes on, ${length(context.now - ms(stretch.started))} so far`;
  return h(
    'div',
    { class: ['mode-band', `mode-band--${stretch.mode}`], parts: true },
    h(
      'p',
      { class: 'mode-head' },
      h('strong', {}, mode),
      item.label ? [' · ', h('span', { class: 'mode-agent' }, actor({ agent: stretch.subagent, launcher: stretch.launcher }, item.label))] : null,
      item.continued ? ', continued' : [` from ${when(stretch.started)} `, lasted],
    ),
    item.guards?.length ? h('p', { class: 'guard-marks' }, item.guards.map(guardChip)) : null,
    item.blocks.map(draw),
  );
}

/**
 * A guard's mark: what it did and the rule broken, with its time on hover.
 * @param {import('./yard-log.js').GuardMark} mark
 */
function guardChip(mark) {
  const did = guardDid(mark);
  return h(
    'span',
    { class: ['guard-mark', `guard-mark--${mark.response}`], title: `${did} at ${when(mark.at)}: the rule ${mark.rule}` },
    h('span', { class: 'guard-did' }, did),
    ' ',
    h('code', {}, mark.rule),
  );
}

/**
 * A guard's mark made outside its agent's stretches, on a line of its own that names its agent.
 * @param {{ guard: import('./yard-log.js').GuardMark }} item
 */
function guardLine(item) {
  return h('p', { class: 'guard-line' }, guardChip(item.guard), h('span', { class: 'mode-agent' }, actor({ agent: item.guard.subagent, launcher: item.guard.launcher }, agentLabel(item.guard))));
}
