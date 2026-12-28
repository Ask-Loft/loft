// What the page works out from a branch's Yard Log as the page server gives it: the blocks by
// key, the decisions each question is settled by, the open submissions, what waits on the
// person, what changed since the last visit, each agent's stretches of plan and spec mode, and
// the guards' refusals and warnings.

import { agentKey, hostName, ms } from '../format.js';

/**
 * @typedef {import('../format.js').Act} Act
 * @typedef {import('../format.js').Actor} Actor
 * @typedef {{ key: string, id: string, kind: string, stage?: string, number?: number,
 *   version: { key: string, number: number, act: Act, arrived?: any, cycle?: string, body: any },
 *   versions?: any[], versionCount: number, answer?: any, outcome?: any, responses?: any[],
 *   comments?: { key: string, act: Act, channel: string, text: string }[],
 *   closure?: any, times?: { listed?: string, started?: string, ended?: string }, owner?: Actor,
 *   executions?: { started: string, ended?: string, assignee?: Actor, by?: Actor }[],
 *   reached: number, blocks?: Block[] }} Block
 * @typedef {{ key: string, state: string, blocks: string[], sent: Act, sentReached?: number, agent?: Actor }} Submission
 * @typedef {{ agent: string, host?: string, subagent?: string, type?: string, launcher?: import('../delegates.js').Launcher }} StretchAgent
 * @typedef {StretchAgent & { mode: 'plan' | 'spec', started: string, ended?: string }} Stretch
 * @typedef {StretchAgent & { at: string, rule: string, response: 'refused' | 'told' | 'recorded', stage?: string, commit?: string }} GuardMark
 * @typedef {{ block: Block } | { guard: GuardMark }
 *   | { stretch: Stretch, blocks: Block[], label?: string, continued?: boolean, guards?: GuardMark[] }} Item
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
 * A decision that settled a question until it was written again to settle another, with the last
 * of its versions that settled the first.
 * @typedef {{ decision: Block, was: any }} Replaced
 */

/**
 * The questions whose decision was replaced, by the question's key: each that no decision settles
 * now, and that an earlier version of a decision settled before that decision settled another.
 * @param {any} log
 * @returns {Map<string, Replaced>}
 */
export function replacedDecisions(log) {
  /** @type {Map<string, Replaced>} */
  const found = new Map();
  const settled = decisionsByQuestion(log);
  for (const decision of blocksByKey(log).values()) {
    const now = decision.kind === 'decision' ? decision.version.body.question : undefined;
    if (!now) continue;
    for (const was of decision.versions ?? []) {
      const question = was.body?.question;
      if (question && question !== now && !settled.has(question)) found.set(question, { decision, was });
    }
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
 * Each version of `block`, the latest first, with the verdict that decided it: the person's
 * response given after it was written and before the next version was. A verdict that names no
 * revision decides the latest version.
 * @param {Block} block
 * @returns {{ version: any, decided?: any }[]}
 */
export function decidedVersions(block) {
  const versions = [...(block.versions?.length ? block.versions : [block.version])].sort((a, b) => a.number - b.number);
  const verdicts = (block.responses ?? []).filter((response) => response.verdict);
  if (!verdicts.length && block.outcome) verdicts.push(block.outcome);
  return versions
    .map((version, index) => {
      const from = version.act?.revision ?? 0;
      const to = versions[index + 1]?.act?.revision ?? Infinity;
      const decided = verdicts.find((response) => {
        const at = response.act?.revision ?? (to === Infinity ? Infinity : -1);
        return at === Infinity || (at > from && at < to);
      });
      return { version, decided };
    })
    .reverse();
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
    (activity[mode] ?? []).map((span) => ({
      mode,
      started: span.started,
      ended: span.ended,
      ...stretchAgent({ host, session: activity.session, agent: span.agent, agentType: span.type, launcher: span.launcher }),
    })),
  );
}

/**
 * Every guard's mark across every session's activity, in the order they were made: each a
 * refusal, a warning or a breach only kept, with its rule, its agent as a stretch names one and
 * the stage its agent was working in. A commit that shell calls running at once each found once
 * it was made is marked once, by the first breach that names it.
 * @param {any} log
 * @returns {GuardMark[]}
 */
export function guardMarks(log) {
  const found = (log?.activity ?? []).flatMap(sessionGuards);
  const seen = new Set();
  return found
    .sort((a, b) => ms(a.at) - ms(b.at))
    .filter((mark) => {
      if (!mark.commit) return true;
      if (seen.has(mark.commit)) return false;
      seen.add(mark.commit);
      return true;
    });
}

/**
 * One session's activity's guard marks, each naming its agent as `sessionStretches` does.
 * @param {any} activity
 * @returns {GuardMark[]}
 */
function sessionGuards(activity) {
  const host = activityHost(activity);
  return (activity.guards ?? []).map((/** @type {any} */ guard) => ({
    at: guard.at,
    rule: guard.rule,
    response: guard.response,
    ...(guard.stage ? { stage: guard.stage } : {}),
    ...(guard.commit ? { commit: guard.commit } : {}),
    ...stretchAgent({ host, session: activity.session, agent: guard.agent, agentType: guard.type, launcher: guard.launcher }),
  }));
}

const DID = { refused: 'Refused', told: 'Warned', recorded: 'Kept' };

/**
 * What a guard did, in a word: refused the act, warned of it, or only kept it.
 * @param {GuardMark} mark
 */
export function guardDid(mark) {
  return DID[mark.response] ?? mark.response;
}

/**
 * The items `grouped` gives for the stage whose key is `stage`, with the stage's guard marks
 * among them. A mark its agent earned during one of its stretches goes on that stretch's band,
 * on the part of it under way at the time; any other mark is a line of its own before the first
 * item that came after it.
 * @param {Item[]} items
 * @param {GuardMark[]} marks every mark, in the order they were made
 * @param {string} stage
 * @param {number} now
 * @returns {Item[]}
 */
export function withGuards(items, marks, stage, now) {
  /** @type {Item[]} */
  const placed = items.map((item) => ('stretch' in item ? { ...item, guards: [] } : item));
  for (const mark of marks.filter((each) => each.stage === stage)) {
    const at = ms(mark.at);
    /** @type {{ guards: GuardMark[] }[]} */
    const parts = [];
    for (const item of placed) {
      if ('stretch' in item && covers(item.stretch, mark.agent, at, now)) parts.push(/** @type {any} */ (item));
    }
    const part = parts.filter((item) => itemAt(/** @type {Item} */ (item)) <= at).at(-1) ?? parts[0];
    if (part) {
      part.guards.push(mark);
      continue;
    }
    const after = placed.findIndex((item) => itemAt(item) > at);
    placed.splice(after < 0 ? placed.length : after, 0, { guard: mark });
  }
  return placed;
}

/**
 * Whether `stretch` is the agent `by`'s and goes on at `at`, an open one until `now`.
 * @param {Stretch} stretch
 * @param {string} by
 * @param {number} at
 * @param {number} now
 */
function covers(stretch, by, at, now) {
  return Boolean(by) && stretch.agent === by && at >= ms(stretch.started) && at <= (stretch.ended ? ms(stretch.ended) : now);
}

/**
 * The time an item counts from: its block's, its first block's, or its mark's.
 * @param {Item} item
 */
function itemAt(item) {
  if ('guard' in item) return ms(item.guard.at);
  return ms(writtenAt('block' in item ? item.block : item.blocks[0]));
}

/**
 * The agent of a stretch, from the agent an act or an activity names: its page identity, its
 * host and, for a subagent, its id, its type where one is given and a T3 delegate's launcher.
 * @param {{ host?: string, session?: string, agent?: string, agentType?: string, launcher?: import('../delegates.js').Launcher }} by
 * @returns {StretchAgent}
 */
function stretchAgent(by) {
  const subagent = by.agent ? { subagent: by.agent, ...(by.agentType ? { type: by.agentType } : {}), ...(by.launcher ? { launcher: by.launcher } : {}) } : {};
  return { agent: by.session ? agentKey(by) : '', host: by.host, ...subagent };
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
 * The agent that wrote a block as it counts for a stretch, by its page identity: a listed task's
 * lister, else the writer of its current version; empty where no agent wrote it.
 * @param {Block} block
 */
function writer(block) {
  const listed = block.kind === 'task' && block.times?.listed;
  const by = (listed ? block.versions?.[0]?.act?.by : undefined) ?? block.version.act.by;
  return by?.session ? agentKey(by) : '';
}

/**
 * The words that name a stretch's or a mark's agent: its host and, for a subagent, its type.
 * @param {StretchAgent} stretch
 */
export function agentLabel(stretch) {
  const host = hostName(stretch.host);
  if (!stretch.subagent) return host;
  return stretch.type ? `${host} · ${stretch.type} subagent` : `${host} · subagent`;
}

/**
 * The blocks of a stage in order, those one agent wrote during one of its own stretches of plan
 * or spec mode drawn together under it; a block another agent wrote meanwhile is drawn outside.
 * Every plan has a Plan mode band of its writer, using its presentation and decision when no
 * native plan stretch of its writer covers it. These per-plan bands add no native activity.
 * Where the stage's blocks were written by more than one agent, each band names its agent. A
 * stretch that another agent's block divides goes on in a band marked `continued`.
 * @param {Block[]} blocks
 * @param {Stretch[]} modes
 * @param {number} now
 * @returns {({ block: Block } | { stretch: Stretch, blocks: Block[], label?: string, continued?: boolean })[]}
 */
export function grouped(blocks, modes, now) {
  /** @type {({ block: Block } | { stretch: Stretch, blocks: Block[], label?: string, continued?: boolean })[]} */
  const items = [];
  /** @type {Set<Stretch>} */
  const begun = new Set();
  const writers = blocks.map(writer);
  const named = new Set(writers.filter(Boolean)).size > 1;
  for (const [index, block] of blocks.entries()) {
    const at = ms(writtenAt(block));
    const by = writers[index];
    /** @param {Stretch} mode */
    const covering = (mode) => covers(mode, by, at, now);
    /** @type {Stretch | undefined} */
    const stretch = block.kind === 'plan'
      ? modes.find((mode) => mode.mode === 'plan' && covering(mode)) ?? planBand(block)
      : modes.find(covering);
    const last = items[items.length - 1];
    if (stretch && last && 'stretch' in last && last.stretch === stretch) {
      last.blocks.push(block);
    } else if (stretch) {
      const continued = begun.has(stretch) ? { continued: true } : {};
      begun.add(stretch);
      items.push({ stretch, blocks: [block], ...(named ? { label: agentLabel(stretch) } : {}), ...continued });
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
 * @returns {Stretch}
 */
function planBand(block) {
  return { mode: 'plan', started: writtenAt(block), ended: block.outcome?.act?.at, ...stretchAgent(block.version.act.by ?? {}) };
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
