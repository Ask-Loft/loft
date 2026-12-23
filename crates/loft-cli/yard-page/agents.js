// How the page names who acted, so that a person is told from an agent, and a subagent from the main
// agent that started it: each a badge of an icon and a name, a person's on a filled ground, an
// agent's in an outline, and a subagent's in the subagents' color with an arrow that says what it
// is. Where agents are listed with what each took, a subagent is named after its arrow with no
// badge, and its row stands indented beneath its main agent's.

import { h, svg } from './dom.js';
import { icon } from './drawing/icons.js';
import { hostName, who } from './format.js';

/** What the mark of a subagent says to a reader, and while the pointer rests on it. */
const SUBAGENT = 'A subagent, which the main agent started';

/** An arrow from above to the right, on a square of 16: from the main agent to its subagent. */
const ARROW = 'M4 2.5v5.75h7.5M8.75 5.25l3 3-3 3';

/** The mark of a subagent. */
const subagentMark = () =>
  svg('svg', { class: 'subagent-mark', viewBox: '0 0 16 16', width: 12, height: 12, role: 'img', 'aria-label': SUBAGENT }, svg('path', { d: ARROW }));

/**
 * `words`, which name a subagent, after the mark of one.
 * @param {...import('./dom.js').Child} words
 */
export function subagentName(...words) {
  return h('span', { class: 'subagent', title: SUBAGENT }, subagentMark(), ...words);
}

/**
 * An agent something is assigned to or listed by, as `words` name it: a subagent after its mark, a
 * main agent plain.
 * @param {import('./format.js').Actor | undefined} by
 * @param {string} words
 */
export function named(by, words) {
  return by?.agent ? subagentName(words) : words;
}

/**
 * Who acted, as a badge of an icon and `words`, which name them: the one way the page draws a
 * person, an agent or a subagent that did something.
 * @param {import('./format.js').Actor | undefined} by
 * @param {string} [words]
 */
export function actor(by, words = who(by)) {
  const name = h('span', { class: 'who' }, words);
  if (!by) return name;
  // A decision may name the subagent that took it by its type alone.
  if (by.agent || by.agentType) return h('span', { class: 'actor actor--subagent subagent', title: SUBAGENT }, subagentMark(), name);
  return by.name
    ? h('span', { class: 'actor actor--person' }, icon('person'), name)
    : h('span', { class: 'actor actor--agent' }, icon('agent'), name);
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
