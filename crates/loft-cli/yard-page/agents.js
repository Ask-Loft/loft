// How the page names who acted, so that a person is told from an agent, and a subagent from the main
// agent that started it: each a badge of an icon and a name, a person's on a filled ground, an
// agent's in an outline, and a subagent's in the subagents' color with an arrow that says what it
// is, a T3 delegate's naming its launcher. Where agents or sessions are listed with what each took,
// a subagent is named after its arrow with no badge, and its row stands indented beneath its main
// agent's, a T3 delegate's beneath its launcher's.

import { h, svg } from './dom.js';
import { icon } from './drawing/icons.js';
import { agentKey, hostName, sessionKey, who } from './format.js';
import { kindOf, launchedWords, launcherWords, launches, workedOn } from './delegates.js';

/** @typedef {import('./delegates.js').Launcher} Launcher */
/** @typedef {import('./format.js').Actor & { launcher?: Launcher }} Actor who acted, a T3 delegate with its launcher */

/** The counts of an agent whose host reports no tokens. @type {import('./activity/token-counts.js').Counts} */
export const NOT_REPORTED = Object.freeze({});

/** What the mark of a subagent says to a reader, and while the pointer rests on it. */
const SUBAGENT = 'A subagent, which the main agent started';

/** An arrow from above to the right, on a square of 16: from the main agent to its subagent. */
const ARROW = 'M4 2.5v5.75h7.5M8.75 5.25l3 3-3 3';

/** What the mark of a subagent that `launcher` started says; one without a launcher is its host's own. @param {Launcher | undefined} launcher */
const toldOf = (launcher) => (launcher ? `A subagent, ${launchedWords(launcher)}` : SUBAGENT);

/** The mark of a subagent, which says `told`. @param {string} told */
const subagentMark = (told) =>
  svg('svg', { class: 'subagent-mark', viewBox: '0 0 16 16', width: 12, height: 12, role: 'img', 'aria-label': told }, svg('path', { d: ARROW }));

/**
 * `words`, which name a subagent, after its mark, which names the launcher of a T3 delegate: a
 * subagent without a `launcher` is its host's own.
 * @param {Launcher | undefined} launcher
 * @param {...import('./dom.js').Child} words
 */
export function launchedName(launcher, ...words) {
  const told = toldOf(launcher);
  return h('span', { class: 'subagent', title: told }, subagentMark(told), ...words);
}

/**
 * `words`, which name a subagent, after the mark of one.
 * @param {...import('./dom.js').Child} words
 */
export function subagentName(...words) {
  return launchedName(undefined, ...words);
}

/**
 * An agent something is assigned to or listed by, as `words` name it: a subagent after its mark, a
 * main agent plain.
 * @param {Actor | undefined} by
 * @param {string} words
 */
export function named(by, words) {
  return by?.agent ? launchedName(by.launcher, words) : words;
}

/**
 * Who acted, as a badge of an icon and `words`, which name them: the one way the page draws a
 * person, an agent or a subagent that did something.
 * @param {Actor | undefined} by
 * @param {string} [words]
 */
export function actor(by, words = who(by)) {
  const name = h('span', { class: 'who' }, words);
  if (!by) return name;
  // A decision may name the subagent that took it by its type alone.
  if (by.agent || by.agentType) {
    const told = toldOf(by.launcher);
    return h('span', { class: 'actor actor--subagent subagent', title: told }, subagentMark(told), name);
  }
  return by.name
    ? h('span', { class: 'actor actor--person' }, icon('person'), name)
    : h('span', { class: 'actor actor--agent' }, icon('agent'), name);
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

/** The ways an entry stands after the others: beneath a launcher that did not work on the Yard Log, and beneath none known. */
const [LISTED, AWAY, UNKNOWN] = [0, 1, 2];

/**
 * An agent or a session of a breakdown: its rows, whether it is a subagent, and what it stands
 * beneath, by its id or as the launcher of a T3 delegate.
 * @typedef {{ rows: [any, import('./activity/token-counts.js').Counts | null][], subagent?: boolean, parent?: string, launcher?: Launcher, after?: number }} Entry
 */

/**
 * The launcher of a T3 delegate where it has no row of its own: a heading, for one that did not
 * work on the Yard Log or is not known.
 * @param {Launcher} launcher
 * @returns {[string, Entry]}
 */
function heading(launcher) {
  const words = launcherWords(launcher);
  if (launcher === 'unknown') return [words, { rows: [[h('span', { class: 'no-stage' }, words), null]], after: UNKNOWN }];
  const told = h('span', { class: 'no-stage', title: launcher.session }, `Launched by ${words}, which did not work on this Yard Log`);
  // Ids made within a minute may open alike, so the words alone would join two launchers.
  return [`away ${agentKey(launcher)}`, { rows: [[told, null]], after: AWAY }];
}

/**
 * The rows of `entries`, each beneath what it stands beneath, a step further in, and those that
 * stand beneath none in their order. A launcher that `entries` does not hold joins them: as
 * `missing` gives it, by its id, where it worked on the Yard Log `log`, and else as a heading, last.
 * @param {any} log
 * @param {Map<string, Entry>} entries
 * @param {(launcher: import('./delegates.js').Agent) => [string, Entry]} missing
 * @returns {import('./activity/tokens.js').Row[]}
 */
function nested(log, entries, missing) {
  const worked = workedOn(log);
  // A launcher that joins the entries is met in turn, so its own launcher joins them too.
  for (const entry of entries.values()) {
    const { launcher } = entry;
    if (!launcher) continue;
    const [id, itself] = launcher !== 'unknown' && worked.has(sessionKey(launcher)) ? missing(launcher) : heading(launcher);
    entry.parent = id;
    if (!entries.has(id)) entries.set(id, itself);
  }
  /** @type {Set<string>} */
  const drawn = new Set();
  /** @param {[string, Entry]} entry @param {number} [depth] @returns {import('./activity/tokens.js').Row[]} */
  const draw = ([id, { rows, subagent }], depth = 0) => {
    if (drawn.has(id)) return [];
    drawn.add(id);
    const kind = [depth ? 'within' : '', subagent ? 'is-subagent' : ''].filter(Boolean).join(' ');
    const beneath = [...entries].filter(([, each]) => each.parent === id);
    return [
      ...rows.map(([name, counts]) => /** @type {import('./activity/tokens.js').Row} */ ([name, counts, kind, depth])),
      ...beneath.flatMap((each) => draw(each, depth + 1)),
    ];
  };
  const tops = [...entries].filter(([, { parent }]) => !parent || !entries.has(parent));
  tops.sort(([, a], [, b]) => (a.after ?? LISTED) - (b.after ?? LISTED));
  // Delegates that name each other as launcher stand beneath no top: the first is drawn as one.
  return [...tops, ...entries].flatMap((each) => draw(each));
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
  /** @typedef {{ host?: string, session?: string, agent: string }} By */
  /** The id of an agent's entry. @param {By} by */
  const idOf = (by) => (by.agent === 'main' ? `main ${by.host}` : `${by.host} ${by.session} ${by.agent}`);
  /** @param {By} by @param {Entry['rows']} rows @returns {Entry} */
  const entryOf = (by, rows) => {
    if (by.agent === 'main') return { rows };
    const delegate = delegates.get(sessionKey(by));
    if (delegate && by.agent === by.session) return { rows, subagent: true, launcher: delegate.launcher };
    return { rows, subagent: true, parent: idOf({ ...by, agent: delegate && by.session ? by.session : 'main' }) };
  };
  /** @type {Map<string, Entry>} */
  const entries = new Map();
  const hosts = [...new Set(agents.map((agent) => agent.host))];
  for (const host of hosts) {
    const its = agents.filter((agent) => agent.host === host);
    for (const agent of [...its.filter((agent) => agent.agent === 'main'), ...its.filter((agent) => agent.agent !== 'main')]) {
      const entry = entries.get(idOf(agent)) ?? entryOf(agent, []);
      entry.rows.push([name(agent), agent.tokens]);
      entries.set(idOf(agent), entry);
    }
  }
  const reporting = new Set((log?.tokenSums?.sessions ?? []).map(sessionKey));
  return nested(log, entries, (launcher) => {
    // One whose session reports tokens spent none of these, and has no counts to give.
    const counts = reporting.has(sessionKey(launcher)) ? null : NOT_REPORTED;
    const delegate = launcher.agent ? undefined : delegates.get(sessionKey(launcher));
    const by = delegate
      ? { ...launcher, agent: launcher.session, type: kindOf(delegate), delegate }
      : { ...launcher, agent: launcher.agent ?? 'main', type: launcher.agentType };
    return [idOf(by), entryOf(by, [[agentName(by), counts]])];
  });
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
  /** @param {any} session @param {import('./activity/token-counts.js').Counts} counts @returns {[string, Entry]} */
  const entryOf = (session, counts) => {
    const delegate = delegates.get(sessionKey(session));
    const named = delegate ? launchedName(delegate.launcher, `${kindOf(delegate)} `, name(session)) : name(session);
    return [sessionKey(session), { rows: [[named, counts]], subagent: Boolean(delegate), launcher: delegate?.launcher }];
  };
  const entries = new Map(sessions.map((session) => entryOf(session, session.tokens)));
  return nested(log, entries, ({ host, session }) => entryOf({ host, session }, NOT_REPORTED));
}
