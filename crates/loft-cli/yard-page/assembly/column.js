// The blocks of a station's stages in one column across its record, the stages in the order
// chosen, each headed by its title, its status and its owner where the record holds more than one
// stage, its notes left to the study and Build's tasks to its list. Each open question that waits
// on the person is drawn as the form that answers it, where every block its submission waits on
// stands in the column or is one the record decides apart from it, and the last of its questions
// is followed by the control that sends their answers. A block sent for approval that waits is
// decided by the bar beneath it, unless it serves a gate: the intent, the spec diff, the plan and
// the ship request are drawn and decided where the record shows them apart, as is the view the spec
// diff was sent with. No band marks what was written in plan or spec mode: the station says as much.
// What the column answers in place is drawn apart, above the station's own part, as the person is
// asked it first.

import { h } from '../dom.js';
import { card } from '../activity/blocks.js';
import { answerable, blocksByKey, openSubmissions, ordered, waitingBlocks } from '../activity/yard-log.js';
import { stageBlocks, stageKicker } from '../activity/timeline.js';
import { sendRow } from '../answers/answering.js';
import { decisionBar } from '../activity/decision-bar.js';
import { begin, questionForm } from '../answers/question-form.js';
import { commentField } from '../answers/comment.js';
import { assemblyOf } from './assembly.js';
import { specDiffShown } from './records.js';

/**
 * @typedef {import('../activity/timeline.js').TimelineContext & import('../answers/answering.js').Where} ColumnContext
 * @typedef {{ submission: import('../activity/yard-log.js').Submission, questions: any[] }} Asked
 */

/**
 * Whether the record decides `block` apart from the station's blocks: a block that serves a gate,
 * which the intent, the spec diff, Build's plan or Ship's request shows.
 * @param {any} block
 */
function decidedApart(block) {
  return (block.kind === 'approval' || block.kind === 'plan') && Boolean(block.version?.body?.gate);
}

/**
 * The submissions the column answers, by the key of each block they wait on: each open submission
 * whose every waiting block the column holds or the record decides apart, with its questions.
 * @param {any} log the whole Yard Log
 * @param {Set<string>} held the keys of the blocks the column holds
 * @returns {Map<string, Asked>}
 */
function answeredHere(log, held) {
  /** @type {Map<string, Asked>} */
  const here = new Map();
  if (!answerable(log)) return here;
  const blocks = blocksByKey(log);
  for (const submission of openSubmissions(log)) {
    const waiting = waitingBlocks(submission, blocks);
    if (!waiting.length || !waiting.every((block) => held.has(block.key) || decidedApart(block))) continue;
    const questions = waiting.filter((block) => block.kind === 'question');
    for (const block of waiting) here.set(block.key, { submission, questions });
  }
  return here;
}

/**
 * Whether the column draws `block` of `stage`: a note lies in the study, Build's tasks in its list,
 * a block that serves a gate where the record decides it, and a view of the specification's change
 * in the spec diff, once that is shown. A sub-assembly's spec diff is its main's, so the view it
 * recorded of its part stays in its record.
 * @param {any} stage
 * @param {any} block
 * @param {boolean} diffShown
 */
function inColumn(stage, block, diffShown) {
  if (block.kind === 'note' || decidedApart(block)) return false;
  if (diffShown && block.kind === 'loft' && block.version.body.view === 'spec-change') return false;
  return !(block.kind === 'task' && stage.version?.body?.station === 'build');
}

/**
 * The blocks of `stages`, the stages of one station in one cycle of `log`: what the person is
 * asked there, each block the column answers in place, apart above the station's own part; and
 * the column of the rest.
 * @param {any} log the whole Yard Log
 * @param {any[]} stages
 * @param {ColumnContext} context
 * @returns {{ asks: HTMLElement | null, column: HTMLElement }}
 */
export function stationColumn(log, stages, context) {
  begin('here');
  const assembly = assemblyOf(log);
  const diffShown = Boolean(assembly && !log.yardLog?.parent?.task && specDiffShown(log, assembly));
  const shown = stages.map((stage) => ({ ...stage, blocks: (stage.blocks ?? []).filter((/** @type {any} */ block) => inColumn(stage, block, diffShown)) }));
  const here = answeredHere(log, new Set(shown.flatMap((stage) => stage.blocks.map((/** @type {any} */ block) => block.key))));
  /** The questions of each submission still to be drawn, by the submission's key. @type {Map<string, number>} */
  const left = new Map();
  const blockContext = {
    ...context,
    folded: true,
    answerHere: (/** @type {any} */ block) => {
      const asked = here.get(block.key);
      if (!asked) return null;
      if (block.kind === 'question') return questionForm(block, asked.submission.key, 'here', commentField(block, context, 'here-'));
      return decidedApart(block) ? null : decisionBar(log, block, context);
    },
  };
  const draw = (/** @type {any} */ block) => {
    const drawn = card(block, blockContext);
    const asked = here.get(block.key);
    if (!asked || block.kind !== 'question') return drawn;
    const remaining = (left.get(asked.submission.key) ?? asked.questions.length) - 1;
    left.set(asked.submission.key, remaining);
    return remaining ? drawn : [drawn, sendRow(asked.submission, asked.questions, context, 'here')];
  };
  const { list } = ordered(shown, context.order);
  const asked = list.flatMap((stage) => stage.blocks.filter((/** @type {any} */ block) => here.has(block.key)));
  const rest = list.map((stage) => ({ ...stage, blocks: stage.blocks.filter((/** @type {any} */ block) => !here.has(block.key)) }));
  const several = list.length > 1;
  const column = h(
    'section',
    { class: ['yard-log', 'view--timeline', 'station-column'], parts: true },
    rest.map((stage) => {
      const blocks = stageBlocks(stage, { ...context, unbanded: true }, draw);
      // A stage whose blocks are all drawn elsewhere, in the study, a list or a document, or
      // asked above, is drawn there alone.
      const elsewhere = (stages.find((each) => each.key === stage.key)?.blocks ?? []).length > 0;
      const drawn = elsewhere && blocks.classList.contains('empty') ? null : blocks;
      return h(
        'section',
        { class: ['column-stage', `status--${stage.version.body.status}`], id: `block-${stage.id}`, dataset: { key: stage.key }, parts: true },
        several ? h('header', { class: 'column-stage-head' }, h('h3', { class: 'column-stage-title' }, stage.version.body.title), stageKicker(stage, context)) : null,
        drawn,
      );
    }),
  );
  const asks = asked.length
    ? h('section', { class: ['yard-log', 'view--timeline', 'station-column', 'station-asks'], id: 'asks', parts: true }, h('div', { class: 'blocks', parts: true }, asked.map(draw)))
    : null;
  return { asks, column };
}
