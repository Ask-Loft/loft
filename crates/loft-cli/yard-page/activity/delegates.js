// The T3 delegates of a Yard Log: sessions that T3 Code started for an agent's `delegate_task`
// call. A host reports a delegate as the main agent of its session, but to the work it is a
// subagent of the agent that launched it, so the page takes it for one from the moment it reads a
// Yard Log: a subagent whose id is its session's, whose type is the role it was launched in, and
// which names its launcher.

import { agentKey, hostName } from '../format.js';

/**
 * @typedef {{ host: string, session: string, agent?: string, agentType?: string }} Agent
 * @typedef {Agent | 'unknown'} Launcher
 * @typedef {{ launcher: Launcher, role?: string }} Delegate
 */

/** The parts of a Yard Log that name no actor as an Act does: each is read, or renamed, apart. */
const APART = new Set(['activity', 'tokenSums', 'consultationSums', 'taskSteps']);

/** The fields of an actor that is a session's main agent. */
const MAIN = new Set(['host', 'session', 'agentType', 'model']);

/** The session of an agent, as one key. @param {{ host?: string, session?: string }} by */
export function sessionKey(by) {
  return agentKey({ host: by.host ?? 'claude-code', session: by.session });
}

/** The type of subagent a delegate is: the role it was launched in, where one is known. @param {Delegate} delegate */
export function kindOf(delegate) {
  return delegate.role ?? 'delegate';
}

/** A launcher in words, by its host and the start of its session's id. @param {Launcher} launcher */
export function launcherWords(launcher) {
  if (launcher === 'unknown') return 'launcher not known';
  const session = `${hostName(launcher.host)} session ${launcher.session.slice(0, 8)}`;
  return launcher.agent ? `${launcher.agentType ?? 'subagent'} ${launcher.agent.slice(0, 8)} in ${session}` : session;
}

/** What says who launched a delegate. @param {Launcher} launcher */
export function launchedWords(launcher) {
  return `${launcher === 'unknown' ? '' : 'launched by '}${launcherWords(launcher)}`;
}

/**
 * The launch of each T3 delegate that worked on `log`, by its session.
 * @param {any} log
 * @returns {Map<string, Delegate>}
 */
export function launches(log) {
  const files = [...(log?.activity ?? []), ...(log?.tokenSums?.sessions ?? [])];
  return new Map(files.filter((file) => file.delegate).map((file) => [sessionKey(file), file.delegate]));
}

/** Every session that worked on `log`, whether or not its host reports tokens. @param {any} log */
export function workedOn(log) {
  return new Set([...(log?.activity ?? []), ...(log?.tokenSums?.sessions ?? [])].map(sessionKey));
}

/**
 * The main agent `by` of a delegate's session as the subagent it is to the work.
 * @param {any} by
 * @param {Delegate | undefined} delegate
 */
export function asSubagent(by, delegate) {
  if (!delegate || !by || by.agent) return by;
  return { ...by, agent: by.session, agentType: kindOf(delegate), launcher: delegate.launcher };
}

/** Whether `value` names a session's main agent. @param {any} value */
function isMain(value) {
  return typeof value.host === 'string' && typeof value.session === 'string' && Object.keys(value).every((key) => MAIN.has(key));
}

/**
 * `value` with each delegate it names as a main agent as a subagent.
 * @param {any} value
 * @param {Map<string, Delegate>} delegates
 * @returns {any}
 */
function renamed(value, delegates) {
  if (Array.isArray(value)) return value.map((each) => renamed(each, delegates));
  if (!value || typeof value !== 'object') return value;
  if (isMain(value)) return asSubagent(value, delegates.get(sessionKey(value)));
  return Object.fromEntries(Object.entries(value).map(([key, each]) => [key, renamed(each, delegates)]));
}

/**
 * A delegate's activity as a subagent's: what its main agent did names it, and each turn it worked
 * for a stage it does not own is a run of it, marked as a turn.
 * @param {any} activity
 * @param {Delegate} delegate
 * @param {Set<string>} owned the stages it owns
 */
function activityOf(activity, delegate, owned) {
  const by = { agent: activity.session, type: kindOf(delegate), launcher: delegate.launcher };
  const own = (/** @type {any} */ item) => (item.agent && item.agent !== 'main' ? item : { ...item, ...by });
  const lent = (/** @type {any} */ turn) => Boolean(turn.stage) && !owned.has(turn.stage);
  const turns = activity.turns ?? [];
  const named = ['plan', 'spec', 'guards', 'loft'].filter((kind) => activity[kind]).map((kind) => [kind, activity[kind].map(own)]);
  return {
    ...activity,
    ...Object.fromEntries(named),
    turns: turns.filter((/** @type {any} */ turn) => !lent(turn)),
    subagents: [...(activity.subagents ?? []), ...turns.filter(lent).map((/** @type {any} */ turn) => ({ ...turn, ...by, turn: true }))],
  };
}

/** The stages of `log` that the main agent of the session `key` owns. @param {any} log @param {string} key */
function ownedBy(log, key) {
  const owned = (log.stages ?? []).filter((/** @type {any} */ stage) => stage.owner && !stage.owner.agent && sessionKey(stage.owner) === key);
  return new Set(owned.map((/** @type {any} */ stage) => stage.key));
}

/**
 * The Yard Log `log`, as the page server gives it, with each T3 delegate as a subagent wherever it
 * names who acted; `log` itself where no delegate worked on it.
 * @param {any} log
 * @returns {any}
 */
export function withDelegates(log) {
  const delegates = launches(log);
  if (!delegates.size) return log;
  const read = Object.fromEntries(Object.entries(log).map(([key, value]) => [key, APART.has(key) ? value : renamed(value, delegates)]));
  read.activity = (log.activity ?? []).map((/** @type {any} */ activity) => {
    const key = sessionKey(activity);
    const delegate = delegates.get(key);
    return delegate ? activityOf(activity, delegate, ownedBy(log, key)) : activity;
  });
  if (log.taskSteps) {
    read.taskSteps = log.taskSteps.map((/** @type {any} */ task) => ({ ...task, steps: (task.steps ?? []).map((/** @type {any} */ step) => stepOf(step, delegates.get(sessionKey(step)))) }));
  }
  return read;
}

/** A task's step, a delegate's named as a subagent's is. @param {any} step @param {Delegate | undefined} delegate */
function stepOf(step, delegate) {
  if (!delegate || step.agent) return step;
  return { ...step, agent: { id: step.session, type: kindOf(delegate), launcher: delegate.launcher } };
}
