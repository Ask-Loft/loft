// What the page works out from a branch's Yard Log as the page server gives it: the blocks by
// key, the decisions each question is settled by, the open submissions, what waits on the
// person, what changed since the last visit, and each agent's stretches of plan and spec mode.

import { agentKey, hostName, ms } from '../lib/format.js';

/**
 * @typedef {import('../lib/format.js').Act} Act
 * @typedef {import('../lib/format.js').Actor} Actor
 * @typedef {{ key: string, id: string, kind: string, stage?: string, number?: number,
 *   version: { key: string, number: number, act: Act, arrived?: any, body: any },
 *   versions?: any[], versionCount: number, answer?: any, outcome?: any, responses?: any[],
 *   times?: { listed?: string, started?: string, ended?: string }, owner?: Actor,
 *   executions?: { started: string, ended?: string, assignee?: Actor }[],
 *   reached: number, blocks?: Block[] }} Block
 * @typedef {{ key: string, state: string, blocks: string[], sent: Act, sentReached?: number, agent?: Actor }} Submission
 * @typedef {{ mode: 'plan' | 'spec', started: string, ended?: string, agent: string,
 *   host?: string, type?: string }} Stretch
 */

/**
 * Every block of every stage, by its key.
 * @param {any} log
 * @returns {Map<string, Block>}
 */
export function blocksByKey(log) {
  /** @type {Map<string, Block>} */
  const found = new Map();
  for (const stage of log?.stages ?? []) {
    for (const block of stage.blocks ?? []) found.set(block.key, block);
  }
  return found;
}

/**
 * The decisions that settle each question, by the question's key, in the order of their
 * numbers.
 * @param {any} log
 * @returns {Map<string, Block[]>}
 */
export function decisionsByQuestion(log) {
  /** @type {Map<string, Block[]>} */
  const found = new Map();
  const blocks = blocksByKey(log);
  for (const block of blocks.values()) {
    const question = block.kind === 'decision' ? block.version.body.question : undefined;
    if (!question || !blocks.has(question)) continue;
    found.set(question, [...(found.get(question) ?? []), block]);
  }
  for (const decisions of found.values()) {
    decisions.sort((a, b) => (a.number ?? 0) - (b.number ?? 0));
  }
  return found;
}

/**
 * Whether a decision is drawn in its question's card rather than as a card of its own.
 * @param {Block} block
 * @param {Map<string, Block>} blocks
 */
export function drawnInQuestion(block, blocks) {
  if (block.kind !== 'decision') return false;
  const question = block.version.body.question;
  return Boolean(question && blocks.get(question)?.kind === 'question');
}

/**
 * Every open submission, each with the agent that sent it, oldest first.
 * @param {any} log
 * @returns {Submission[]}
 */
export function openSubmissions(log) {
  /** @type {Submission[]} */
  const open = [];
  for (const group of log?.submissions ?? []) {
    for (const submission of group.open ?? []) {
      if (submission.state === 'open') open.push({ ...submission, agent: group.agent });
    }
  }
  return open.sort((a, b) => ms(a.sent?.at) - ms(b.sent?.at)
    || (a.sentReached ?? a.sent?.revision ?? 0) - (b.sentReached ?? b.sent?.revision ?? 0)
    || a.key.localeCompare(b.key));
}

/**
 * The blocks of an open submission that still wait on the person.
 * @param {Submission} submission
 * @param {Map<string, Block>} blocks
 * @returns {Block[]}
 */
export function waitingBlocks(submission, blocks) {
  return submission.blocks
    .map((key) => blocks.get(key))
    .filter((block) => block && !decided(block));
}

/**
 * Whether the person answered a question or decided an approval or a plan.
 * @param {Block} block
 */
export function decided(block) {
  return Boolean(block.answer || block.outcome);
}

/**
 * Whether the person can answer or decide in the Yard Log shown: not one carried from another
 * branch, not a closed one, and not one of a newer format.
 * @param {any} log
 */
export function answerable(log) {
  return !log?.inherited && log?.yardLog?.closedBy === 'open' && typeof log?.leftOut !== 'number';
}

/**
 * The keys of the blocks written, answered or decided since the visit at revision `last`, and
 * of each question whose decision was written since. Nothing is marked on a first visit.
 * @param {any} log
 * @param {number | null | undefined} last
 * @returns {Set<string>}
 */
export function changedSince(log, last) {
  /** @type {Set<string>} */
  const marked = new Set();
  if (last === null || last === undefined) return marked;
  const blocks = blocksByKey(log);
  for (const block of blocks.values()) {
    const responded = (block.responses ?? []).some((response) => response.act?.revision > last);
    if (block.reached > last || responded) marked.add(block.key);
  }
  for (const [question, decisions] of decisionsByQuestion(log)) {
    if (decisions.some((decision) => decision.reached > last)) marked.add(question);
  }
  return marked;
}

/**
 * Every agent's stretches of plan mode and of spec mode across every session's activity, in the
 * order they started. Each names its agent by its page identity, its host and, for a subagent,
 * its type; an activity that names no host is Claude Code's.
 * @param {any} log
 * @returns {Stretch[]}
 */
export function stretches(log) {
  const found = (log?.activity ?? []).flatMap(sessionStretches);
  return found.sort((a, b) => ms(a.started) - ms(b.started));
}

/**
 * The host of a session's activity: the one it names, else Claude Code, whose older files name
 * none.
 * @param {any} activity
 * @returns {string}
 */
export function activityHost(activity) {
  return activity.host ?? 'claude-code';
}

/**
 * One session's activity's stretches of plan mode and of spec mode, the one reader of them: each
 * names its agent by its page identity, its host and, for a subagent, its type. An activity that
 * names no host is Claude Code's.
 * @param {any} activity
 * @returns {Stretch[]}
 */
export function sessionStretches(activity) {
  const host = activityHost(activity);
  return /** @type {const} */ (['plan', 'spec']).flatMap((mode) =>
    (activity[mode] ?? []).map((span) => {
      const agent = agentKey({ host, session: activity.session, agent: span.agent });
      const type = span.agent ? { type: span.type ?? 'subagent' } : {};
      return { mode, started: span.started, ended: span.ended, agent, host, ...type };
    }),
  );
}

/**
 * The time a block counts as written for a stretch: a task's listing, else its current
 * version's.
 * @param {Block} block
 */
export function writtenAt(block) {
  if (block.kind === 'task' && block.times?.listed) return block.times.listed;
  return block.version.act.at;
}

/**
 * The agent that wrote a block's current version, by its page identity; empty where no agent
 * wrote it.
 * @param {Block} block
 */
function writer(block) {
  const by = block.version.act.by;
  return by?.session ? agentKey(by) : '';
}

/**
 * The words that name a stretch's agent: its host and, for a subagent, its type.
 * @param {Stretch} stretch
 */
function agentLabel(stretch) {
  const host = hostName(stretch.host);
  return stretch.type ? `${host} · ${stretch.type} subagent` : host;
}

/**
 * The blocks of a stage in order, those one agent wrote during one of its own stretches of plan
 * or spec mode drawn together under it; a block another agent wrote meanwhile is drawn outside.
 * Every plan has a Plan mode band of its writer, using its presentation and decision when no
 * native plan stretch of its writer covers it. These per-plan bands add no native activity.
 * Where the stage's blocks were written by more than one agent, each band names its agent.
 * @param {Block[]} blocks
 * @param {Stretch[]} modes
 * @param {number} now
 * @returns {({ block: Block } | { stretch: Stretch, blocks: Block[], label?: string })[]}
 */
export function grouped(blocks, modes, now) {
  /** @type {({ block: Block } | { stretch: Stretch, blocks: Block[], label?: string })[]} */
  const items = [];
  const writers = blocks.map(writer);
  const named = new Set(writers.filter(Boolean)).size > 1;
  for (const [index, block] of blocks.entries()) {
    const at = ms(writtenAt(block));
    const by = writers[index];
    /** @param {Stretch} mode */
    const covers = (mode) => Boolean(by) && mode.agent === by && at >= ms(mode.started) && at <= (mode.ended ? ms(mode.ended) : now);
    /** @type {Stretch | undefined} */
    const stretch = block.kind === 'plan'
      ? modes.find((mode) => mode.mode === 'plan' && covers(mode)) ?? planBand(block, by)
      : modes.find(covers);
    const last = items[items.length - 1];
    if (stretch && last && 'stretch' in last && last.stretch === stretch) {
      last.blocks.push(block);
    } else if (stretch) {
      items.push({ stretch, blocks: [block], ...(named ? { label: agentLabel(stretch) } : {}) });
    } else {
      items.push({ block });
    }
  }
  return items;
}

/**
 * The Plan mode band a plan that no native stretch covers has of its own: from its presentation
 * to its decision, its writer's.
 * @param {Block} block
 * @param {string} agent its writer's page identity
 * @returns {Stretch}
 */
function planBand(block, agent) {
  const by = block.version.act.by ?? {};
  const type = by.agent ? { type: by.agentType ?? 'subagent' } : {};
  return { mode: 'plan', started: writtenAt(block), ended: block.outcome?.act?.at, agent, host: by.host, ...type };
}

/**
 * The stages in the order chosen, and the index before which the line between the stages done
 * or dropped and the stages planned is drawn, or -1 where no such line is drawn.
 * @param {any[]} stages
 * @param {'newest' | 'oldest'} order
 */
export function ordered(stages, order) {
  const list = order === 'newest' ? [...stages].reverse() : [...stages];
  const planned = (stage) => stage.version.body.status === 'planned';
  let line = -1;
  for (let index = 1; index < list.length; index += 1) {
    const [before, after] = [list[index - 1], list[index]];
    const crossing =
      order === 'oldest' ? !planned(before) && planned(after) : planned(before) && !planned(after);
    if (crossing) {
      line = index;
      break;
    }
  }
  return { list, line };
}
