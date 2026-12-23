// The tokens Yard Log took, as the page server sums them over every session's totals file: in
// all, by stage and within each stage by subagent, by session, by agent and model, each agent
// apart, and by submission; apart from them all, what the sessions spent before Yard Log kept
// their first event; and the number of requests not counted. The page sums no counts itself.

/**
 * @typedef {{ input?: number, cacheRead?: number, cacheWrite?: number, output?: number, partial?: string[] }} Counts
 * @typedef {{ host?: string, agent: string, type?: string, session?: string, model: string, provider?: string, delegate?: import('./delegates.js').Delegate, tokens: Counts }} AgentApart
 * @typedef {{ all: Counts, noStage: Counts,
 *   stages: { stage: string, tokens: Counts, agents: { session: string, agent: string, type: string, delegate?: import('./delegates.js').Delegate, tokens: Counts }[] }[],
 *   submissions: { submission: string, tokens: Counts }[],
 *   agents: { who: string, model: string, tokens: Counts }[],
 *   agentsApart: AgentApart[],
 *   before: AgentApart[],
 *   notCounted: number,
 *   sessions: { host: string, session: string, firstEnded?: string, lastEnded?: string, tokens: Counts }[],
 *   partial: boolean, counted: boolean }} TokenSums
 */

/** The counters, in display order. */
export const COUNTERS = ['input', 'cacheRead', 'cacheWrite', 'output'];

/** The counts of an agent whose host reports no tokens. @type {Counts} */
export const NOT_REPORTED = Object.freeze({});

/** @type {TokenSums} */
const NONE = {
  all: {},
  noStage: {},
  stages: [],
  submissions: [],
  agents: [],
  agentsApart: [],
  before: [],
  notCounted: 0,
  sessions: [],
  partial: false,
  counted: false,
};

/**
 * The page server's sums of a Yard Log, each breakdown keyed for the view to look up, and each one
 * they leave out empty.
 * @param {Partial<TokenSums> | undefined} given
 */
export function summary(given = NONE) {
  const sums = { ...NONE, ...given };
  return {
    ...sums,
    stages: new Map(sums.stages.map((stage) => [stage.stage, stage])),
    submissions: new Map(sums.submissions.map((submission) => [submission.submission, submission.tokens])),
  };
}

/** Whether any counter of `counts` is more than zero. @param {Counts} counts */
export function any(counts) {
  return COUNTERS.some((key) => (counts[key] ?? 0) > 0);
}
