// How the page names who acted, so that a subagent is never taken for the main agent that started
// it: a main agent and a person by their names alone, and a subagent in the subagents' color after
// an arrow that says what it is, a T3 delegate's naming its launcher. Where agents or sessions are
// listed with what each took, a subagent's row stands indented beneath its main agent's, and a T3
// delegate's beneath its launcher's.

import { h, svg } from './dom.js';
import { hostName, who } from './format.js';
import { kindOf, launchedWords, launcherWords, launches, sessionKey, workedOn } from './delegates.js';

/** @typedef {import('./delegates.js').Launcher} Launcher */

/** The counts of an agent whose host reports no tokens. @type {import('./activity/token-counts.js').Counts} */
export const NOT_REPORTED = Object.freeze({});

/** What the mark of a subagent says to a reader, and while the pointer rests on it. */
const SUBAGENT = 'A subagent, which the main agent started';

/** An arrow from above to the right, on a square of 16: from the main agent to its subagent. */
const ARROW = 'M4 2.5v5.75h7.5M8.75 5.25l3 3-3 3';

/**
 * `words`, which name a subagent, after a mark that says `told`.
 * @param {string} told
 * @param {import('./dom.js').Child[]} words
 */
function marked(told, words) {
  return h(
    'span',
    { class: 'subagent', title: told },
    svg('svg', { class: 'subagent-mark', viewBox: '0 0 16 16', width: 12, height: 12, role: 'img', 'aria-label': told }, svg('path', { d: ARROW })),
    ...words,
  );
}

/**
 * `words`, which name a subagent, after the mark of one.
 * @param {...import('./dom.js').Child} words
 */
export function subagentName(...words) {
  return marked(SUBAGENT, words);
}

/**
 * `words`, which name a subagent, after its mark, which names the launcher of a T3 delegate: a
 * subagent without a `launcher` is its host's own.
 * @param {Launcher | undefined} launcher
 * @param {...import('./dom.js').Child} words
 */
export function launchedName(launcher, ...words) {
  if (!launcher) return subagentName(...words);
  return marked(`A subagent, ${launchedWords(launcher)}`, words);
}

/**
 * Who acted, as `words` name them: a subagent after its mark, anyone else plain.
 * @param {(import('./format.js').Actor & { launcher?: Launcher }) | undefined} by
 * @param {string} [words]
 */
export function actor(by, words = who(by)) {
  return by?.agent ? launchedName(by.launcher, words) : words;
}

/**
 * An agent whose tokens are counted apart, by who it is, its host, the provider where it is known,
 * and its model, where it reports one.
 * @param {Partial<import('./activity/token-counts.js').AgentApart>} agent
 */
function agentName(agent) {
  const name = agent.agent === 'main' ? 'Main agent' : launchedName(agent.delegate?.launcher, `${agent.type ?? 'Subagent'} `, h('code', {}, agent.agent));
  const provider = agent.provider && agent.provider !== 'unknown' ? ` · ${agent.provider}` : '';
  const model = agent.model ? ` · ${agent.model}` : '';
  return [name, h('span', { class: 'model' }, ` ${hostName(agent.host)}${provider}${model}`)];
}

/**
 * What the rows of a breakdown are nested by: each agent or session once, with its rows, whether it
 * is a subagent, and the id of what it stands beneath.
 * @typedef {{ rows: [any, import('./activity/token-counts.js').Counts | null][], subagent: boolean, parent: string | null, after: number }} Entry
 */

/** The ways an entry stands after the others: beneath a launcher that did not work on the Yard Log, and beneath none known. */
const [LISTED, AWAY, UNKNOWN] = [0, 1, 2];

/**
 * Where the launchers of a Yard Log's delegates stand in a breakdown: the id of each, which
 * `entries` holds from then on where it has no row of its own.
 * @param {any} log
 * @param {Map<string, Entry>} entries
 * @param {(launcher: import('./delegates.js').Agent) => { id: string, entry: () => Entry }} itself
 * @returns {(launcher: Launcher) => string}
 */
function launchersOf(log, entries, itself) {
  const worked = workedOn(log);
  /** @param {string} id @param {number} after @param {any} words */
  const heading = (id, after, words) => {
    if (!entries.has(id)) entries.set(id, { rows: [[words, null]], subagent: false, parent: null, after });
    return id;
  };
  return (launcher) => {
    if (launcher === 'unknown') return heading('launcher not known', UNKNOWN, h('span', { class: 'no-stage' }, launcherWords(launcher)));
    if (!worked.has(sessionKey(launcher))) {
      const words = launcherWords(launcher);
      return heading(`away ${words}`, AWAY, h('span', { class: 'no-stage', title: launcher.session }, `Launched by ${words}, which did not work on this Yard Log`));
    }
    const { id, entry } = itself(launcher);
    // Held before it is made: two delegates that name each other as launcher come to an end.
    if (!entries.has(id)) {
      entries.set(id, { rows: [], subagent: false, parent: null, after: LISTED });
      entries.set(id, entry());
    }
    return id;
  };
}

/**
 * The rows of `entries`, each beneath the one it names, a step further in, and those that stand
 * beneath none in their order, with the launchers that did not work on the Yard Log last.
 * @param {Map<string, Entry>} entries
 * @returns {import('./activity/tokens.js').Row[]}
 */
function nested(entries) {
  /** The top of `id`, or `id` itself where what it stands beneath leads back to it. @param {string} id */
  const top = (id) => {
    const seen = new Set([id]);
    for (let at = id; ; ) {
      const parent = entries.get(at)?.parent;
      if (!parent || !entries.has(parent) || seen.has(parent)) return at;
      seen.add(parent);
      at = parent;
    }
  };
  /** @type {Set<string>} */
  const drawn = new Set();
  /** @param {string} id @param {number} depth @returns {import('./activity/tokens.js').Row[]} */
  const draw = (id, depth) => {
    const entry = entries.get(id);
    if (!entry || drawn.has(id)) return [];
    drawn.add(id);
    const kind = [depth ? 'within' : '', entry.subagent ? 'is-subagent' : ''].filter(Boolean).join(' ');
    const beneath = [...entries].filter(([, each]) => each.parent === id).map(([key]) => key);
    return [
      ...entry.rows.map(([name, counts]) => /** @type {import('./activity/tokens.js').Row} */ ([name, counts, kind, depth])),
      ...beneath.flatMap((key) => draw(key, depth + 1)),
    ];
  };
  const tops = [...new Set([...entries.keys()].map(top))];
  const after = (/** @type {string} */ id) => entries.get(id)?.after ?? LISTED;
  return tops.sort((a, b) => after(a) - after(b)).flatMap((id) => draw(id, 0));
}

/**
 * The rows of a breakdown by agent: for each host its main agent's, one for each model it ran on,
 * then its subagents' beneath them, indented where the main agent has a row to stand beneath, and
 * the T3 delegates that `log` names beneath their launchers, whatever their hosts.
 * @template {{ host?: string, agent: string, session?: string, type?: string, tokens: import('./activity/token-counts.js').Counts }} Agent
 * @param {Agent[]} agents
 * @param {any} [log]
 * @param {(agent: Agent) => any} [name]
 * @returns {import('./activity/tokens.js').Row[]}
 */
export function agentRows(agents, log = null, name = /** @type {(agent: any) => any} */ (agentName)) {
  const delegates = launches(log);
  /** @type {Map<string, Entry>} */
  const entries = new Map();
  /** The id of an agent's entry. @param {{ host?: string, session?: string, agent?: string }} by */
  const idOf = (by) => (!by.agent || by.agent === 'main' ? `main ${by.host}` : `${by.host} ${by.session} ${by.agent}`);
  /** The id of what a subagent stands beneath. @param {{ host?: string, session?: string, agent?: string }} by */
  const above = (by) => {
    const delegate = delegates.get(sessionKey(by));
    if (!delegate) return idOf({ host: by.host });
    return by.agent === by.session ? launcherId(delegate.launcher) : idOf({ ...by, agent: by.session });
  };
  const launcherId = launchersOf(log, entries, (launcher) => {
    const delegate = launcher.agent ? undefined : delegates.get(sessionKey(launcher));
    const by = delegate ? { ...launcher, agent: launcher.session, type: kindOf(delegate), delegate } : { ...launcher, type: launcher.agentType };
    const main = !by.agent;
    return {
      id: idOf(by),
      entry: () => ({ rows: [[agentName(main ? { ...by, agent: 'main' } : by), NOT_REPORTED]], subagent: !main, parent: main ? null : above(by), after: LISTED }),
    };
  });
  const hosts = [...new Set(agents.map((agent) => agent.host))];
  const own = hosts.flatMap((host) => {
    const its = agents.filter((agent) => agent.host === host);
    return [...its.filter((agent) => agent.agent === 'main'), ...its.filter((agent) => agent.agent !== 'main')];
  });
  // Every agent that has rows is held before a launcher is looked for among them.
  for (const agent of own) {
    const entry = entries.get(idOf(agent)) ?? { rows: [], subagent: agent.agent !== 'main', parent: null, after: LISTED };
    entry.rows.push([name(agent), agent.tokens]);
    entries.set(idOf(agent), entry);
  }
  for (const agent of own) {
    const entry = entries.get(idOf(agent));
    if (entry?.subagent) entry.parent = above(agent);
  }
  return nested(entries);
}

/**
 * The rows of a breakdown by session, each named by `name`: a T3 delegate's beneath its launcher's,
 * with the mark of a subagent.
 * @param {any[]} sessions
 * @param {any} log
 * @param {(session: any) => any} name
 * @returns {import('./activity/tokens.js').Row[]}
 */
export function sessionRows(sessions, log, name) {
  const delegates = launches(log);
  /** @type {Map<string, Entry>} */
  const entries = new Map();
  /** @param {any} session @param {import('./activity/token-counts.js').Counts} counts @returns {Entry} */
  const entryOf = (session, counts) => {
    const delegate = delegates.get(sessionKey(session));
    const named = delegate ? launchedName(delegate.launcher, `${kindOf(delegate)} `, name(session)) : name(session);
    return { rows: [[named, counts]], subagent: Boolean(delegate), parent: null, after: LISTED };
  };
  const above = (/** @type {any} */ session) => {
    const delegate = delegates.get(sessionKey(session));
    return delegate ? launcherId(delegate.launcher) : null;
  };
  const launcherId = launchersOf(log, entries, ({ host, session }) => ({
    id: sessionKey({ host, session }),
    entry: () => ({ ...entryOf({ host, session }, NOT_REPORTED), parent: above({ host, session }) }),
  }));
  for (const session of sessions) entries.set(sessionKey(session), entryOf(session, session.tokens));
  for (const session of sessions) {
    const entry = entries.get(sessionKey(session));
    if (entry) entry.parent = above(session);
  }
  return nested(entries);
}
