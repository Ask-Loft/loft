// How the page names who acted, so that a subagent is never taken for the main agent that started
// it: a main agent and a person by their names alone, and a subagent in the subagents' color after
// an arrow that says what it is. Where agents are listed with what each took, a subagent's row
// stands indented beneath its main agent's.

import { h, svg } from './dom.js';
import { hostName, who } from './format.js';

/** What the mark of a subagent says to a reader, and while the pointer rests on it. */
const SUBAGENT = 'A subagent, which the main agent started';

/** An arrow from above to the right, on a square of 16: from the main agent to its subagent. */
const ARROW = 'M4 2.5v5.75h7.5M8.75 5.25l3 3-3 3';

/**
 * `words`, which name a subagent, after the mark of one.
 * @param {...import('./dom.js').Child} words
 */
export function subagentName(...words) {
  return h(
    'span',
    { class: 'subagent', title: SUBAGENT },
    svg('svg', { class: 'subagent-mark', viewBox: '0 0 16 16', width: 12, height: 12, role: 'img', 'aria-label': SUBAGENT }, svg('path', { d: ARROW })),
    ...words,
  );
}

/**
 * Who acted, as `words` name them: a subagent after its mark, anyone else plain.
 * @param {import('./format.js').Actor | undefined} by
 * @param {string} [words]
 */
export function actor(by, words = who(by)) {
  return by?.agent ? subagentName(words) : words;
}

/**
 * An agent whose tokens are counted apart, by who it is, its host, the provider where it is known,
 * and its model.
 * @param {import('./activity/token-counts.js').AgentApart} agent
 */
function agentName(agent) {
  const name = agent.agent === 'main' ? 'Main agent' : subagentName(`${agent.type ?? 'Subagent'} `, h('code', {}, agent.agent));
  const provider = agent.provider && agent.provider !== 'unknown' ? ` · ${agent.provider}` : '';
  return [name, h('span', { class: 'model' }, ` ${hostName(agent.host)}${provider} · ${agent.model}`)];
}

/**
 * The rows of a breakdown by agent: for each host its main agent's, one for each model it ran on,
 * then its subagents' beneath them, indented where the main agent has a row to stand beneath.
 * @template {{ host?: string, agent: string, tokens: import('./activity/token-counts.js').Counts }} Agent
 * @param {Agent[]} agents
 * @param {(agent: Agent) => any} [name]
 * @returns {import('./activity/tokens.js').Row[]}
 */
export function agentRows(agents, name = /** @type {(agent: any) => any} */ (agentName)) {
  const hosts = [...new Set(agents.map((agent) => agent.host))];
  return hosts.flatMap((host) => {
    const own = agents.filter((agent) => agent.host === host);
    const mains = own.filter((agent) => agent.agent === 'main');
    const kind = mains.length ? 'within is-subagent' : 'is-subagent';
    return [
      ...mains.map((agent) => /** @type {import('./activity/tokens.js').Row} */ ([name(agent), agent.tokens])),
      ...own.filter((agent) => agent.agent !== 'main').map((agent) => /** @type {import('./activity/tokens.js').Row} */ ([name(agent), agent.tokens, kind])),
    ];
  });
}
