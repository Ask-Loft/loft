// The subagents that worked for an Assembly's stages, as they stood at a time: running while one
// of their runs went on in a session still heard, stopped where the session stopped before the run
// ended, else finished; and how often and how long each ran.

import { agentKey, count, length, ms } from '../../format.js';
import { caps } from '../../activity/until.js';

/**
 * @typedef {'finished' | 'stopped' | 'running'} CrewState
 * @typedef {{ agent: string, id: string, type: string, stage?: string, from: number, to: number, state: CrewState }} Run
 * @typedef {{ agent: string, id: string, type: string, runs: number, took: number, state: CrewState }} Member
 */

/** Where a subagent may stand, each before those that outweigh it when its runs or its fellows differ. */
export const CREW_STATES = /** @type {const} */ (['finished', 'stopped', 'running']);

/**
 * The subagent runs of `log` that had started by `at`, each with its length and state then; an
 * infinite `at` is now.
 * @param {any} log
 * @param {number} at
 * @returns {Run[]}
 */
export function runsAt(log, at) {
  const now = Math.min(at, Date.now());
  const cap = caps(log, now);
  return (log?.activity ?? []).flatMap((/** @type {any} */ activity) => {
    const heard = cap(activity);
    return (activity.subagents ?? []).flatMap((/** @type {any} */ run) => {
      const from = ms(run.started);
      if (!(from <= at)) return [];
      const ended = Boolean(run.ended) && ms(run.ended) <= at;
      return [
        {
          agent: agentKey({ host: activity.host ?? 'claude-code', session: activity.session, agent: run.agent }),
          id: run.agent,
          type: run.type ?? 'subagent',
          stage: run.stage,
          from,
          to: ended ? ms(run.ended) : Math.max(from, heard),
          state: ended ? 'finished' : heard < now ? 'stopped' : 'running',
        },
      ];
    });
  });
}

/**
 * The state that outweighs the others of `states`: running, then stopped, then finished.
 * @param {CrewState[]} states
 * @returns {CrewState}
 */
export function foremost(states) {
  return CREW_STATES[Math.max(0, ...states.map((state) => CREW_STATES.indexOf(state)))];
}

/**
 * Each subagent of `runs` with how often and how long it ran and where it stands.
 * @param {Run[]} runs
 * @returns {Member[]}
 */
export function crewOf(runs) {
  /** @type {Map<string, Member>} */
  const crew = new Map();
  for (const run of runs) {
    const member = crew.get(run.agent) ?? { agent: run.agent, id: run.id, type: run.type, runs: 0, took: 0, state: run.state };
    member.runs += 1;
    member.took += run.to - run.from;
    member.state = foremost([member.state, run.state]);
    crew.set(run.agent, member);
  }
  return [...crew.values()];
}

/**
 * A subagent's state in words, with how often and how long it ran.
 * @param {Member} member
 */
export function memberWords(member) {
  return `${member.id.slice(0, 8)}: ${member.state}, ${count(member.runs, 'run')}, ${length(member.took)}`;
}
