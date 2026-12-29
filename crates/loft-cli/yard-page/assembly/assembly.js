// An Assembly as the page shows it: its line, each station with where it stands, its cycles and
// the returns to it, and each gate where it stands on the line. The page server gives the Assembly
// with its Yard Log; the page derives no state of its own beyond what each station's cycles say.

import { ms } from '../format.js';

/**
 * @typedef {{ key: string, station: string, started: { at: string, by?: any },
 *   end?: { how: string, act: { at: string, by?: any }, commits?: any[] } }} Cycle
 * @typedef {{ key: string, from: string, to: string, reason: string,
 *   returned: { act: { at: string, by?: any }, channel?: string } }} Return
 * @typedef {{ id: string, station: string, state: string,
 *   passed?: { act: { at: string, by?: any }, channel?: string } }} Gate
 * @typedef {{ id: string, title: string, ends?: string, opens?: string }} LineStation
 * @typedef {{ id: string, title: string, state: string, current: boolean, took?: number,
 *   cycles: Cycle[], returns: Return[], opens?: Gate, ends?: Gate }} Station
 * @typedef {{ turn: boolean, subagent: boolean }} Working
 */

/**
 * The Assembly a Yard Log holds, or null for a plain one.
 * @param {any} log
 */
export function assemblyOf(log) {
  return log?.yardLog?.assembly ?? null;
}

/**
 * The gates of `assembly` by their ids.
 * @param {any} assembly
 * @returns {Map<string, Gate>}
 */
function gatesById(assembly) {
  return new Map((assembly.gates ?? []).map((gate) => [gate.id, gate]));
}

/**
 * The title of each station of the line `assembly` carries, by the station's id.
 * @param {any} assembly
 * @returns {Map<string, string>}
 */
export function stationTitles(assembly) {
  return new Map((assembly.line?.stations ?? []).map((/** @type {LineStation} */ station) => [station.id, station.title]));
}

/**
 * When `assembly` was merged, where its merge is recorded: as the merge records it, else at the
 * act that recorded it.
 * @param {any} assembly
 * @returns {string | undefined}
 */
export function mergedAt(assembly) {
  return assembly.merged?.mergedAt ?? assembly.merged?.act?.at;
}

/**
 * When `cycle` of `assembly` ended: a cycle the merge ended, when the Assembly was merged, as its
 * figures count it; any other, at the act that ended it.
 * @param {Cycle} cycle
 * @param {any} assembly
 */
export function endedAt(cycle, assembly) {
  const merged = cycle.end?.how === 'merged' ? mergedAt(assembly) : undefined;
  return merged ?? cycle.end?.act.at;
}

/**
 * How long the cycles of a station of `assembly` took, from each start to its end, where every one
 * ended. A cycle the merge ended takes no time where the merge is dated before it started, as its
 * figures count it.
 * @param {Cycle[]} cycles
 * @param {any} assembly
 */
function took(cycles, assembly) {
  if (!cycles.length || cycles.some((cycle) => !cycle.end)) return undefined;
  return cycles.reduce((sum, cycle) => sum + Math.max(0, ms(endedAt(cycle, assembly)) - ms(cycle.started.at)), 0);
}

/**
 * The stations of the line `assembly` carries, in order: each with where it stands, `at work`,
 * `waits on you` or `paused` for the Assembly's own, `done` with how long its cycles took for
 * one it went past, or `not reached`; its cycles, the returns to it and its gates.
 * @param {any} assembly
 * @returns {Station[]}
 */
export function stationsOf(assembly) {
  const line = /** @type {LineStation[]} */ (assembly.line?.stations ?? []);
  const gates = gatesById(assembly);
  const at = line.findIndex((station) => station.id === assembly.station);
  const shipped = assembly.state === 'shipped';
  return line.map((station, index) => {
    const cycles = (assembly.cycles ?? []).filter((/** @type {Cycle} */ cycle) => cycle.station === station.id);
    const returns = (assembly.returns ?? []).filter((/** @type {Return} */ back) => back.to === station.id);
    const current = index === at;
    const passed = shipped || (at >= 0 && index < at);
    const state = current ? assembly.state : passed && cycles.length ? 'done' : stoppedAt(assembly, cycles) ? 'dropped' : 'not reached';
    return {
      id: station.id,
      title: station.title,
      state,
      current,
      took: state === 'done' ? took(cycles, assembly) : undefined,
      cycles,
      returns,
      opens: station.opens ? gates.get(station.opens) : undefined,
      ends: station.ends ? gates.get(station.ends) : undefined,
    };
  });
}

/**
 * Whether a dropped Assembly stopped at the station whose cycles are `cycles`: its last cycle
 * is theirs.
 * @param {any} assembly
 * @param {Cycle[]} cycles
 */
function stoppedAt(assembly, cycles) {
  if (assembly.state !== 'dropped') return false;
  const last = (assembly.cycles ?? []).at(-1);
  return Boolean(last) && cycles.includes(last);
}

/**
 * The station whose record is shown: the one the person picked, else the Assembly's own, else
 * the last one it reached.
 * @param {Station[]} stations
 * @param {string | undefined} picked
 */
export function shownStation(stations, picked) {
  return (
    stations.find((station) => station.id === picked) ??
    stations.find((station) => station.current) ??
    [...stations].reverse().find((station) => station.cycles.length) ??
    stations[0]
  );
}

/**
 * The cycle of `station` whose record is shown: the one the person picked, else its latest.
 * @param {Station} station
 * @param {string | undefined} picked
 */
export function shownCycle(station, picked) {
  return station.cycles.find((cycle) => cycle.key === picked) ?? station.cycles.at(-1);
}

/**
 * The stages of `log` that belong to `station`.
 * @param {any} log
 * @param {string} station
 */
export function stagesAt(log, station) {
  return (log?.stages ?? []).filter((stage) => stage.version?.body?.station === station);
}

/**
 * Whether an agent works on the Assembly now: `turn` while a session not stopped is in a turn, and
 * `subagent` while a subagent of one runs.
 * @param {any} log
 * @returns {Working}
 */
export function workingOn(log) {
  const heard = (log?.activity ?? []).filter((/** @type {any} */ each) => !each.stopped);
  const open = (/** @type {'turns' | 'subagents'} */ part) =>
    heard.some((/** @type {any} */ each) => (each[part] ?? []).some((/** @type {{ ended?: string }} */ run) => !run.ended));
  return { turn: open('turns'), subagent: open('subagents') };
}

/** What the head says of the pause the person made, which they resume. */
export const RESUMES_ON_PROMPT = 'Once resumed, an agent carries on when a session prompts it.';

/** What the head says of a pause by an interruption, which no control lifts. */
export const RESUMES_ON_SESSION = 'Every agent went unheard: it resumes once a session carries on with it.';

/** The prompt a resumed session starts with. */
const CARRY_ON = 'Read Yard Log and carry on with the Assembly.';

/**
 * The command of each host that resumes one of its sessions with a prompt, by the host's name in
 * the activity.
 * @type {Record<string, (session: string, prompt: string) => string>}
 */
const RESUMES = {
  'claude-code': (session, prompt) => `claude --resume ${session} ${prompt}`,
  codex: (session, prompt) => `codex resume ${session} ${prompt}`,
};

/**
 * `word` as one word of a POSIX shell: as it is where it holds nothing the shell reads, else
 * within single quotes.
 * @param {string} word
 */
function shellWord(word) {
  return /^[\w./,:@%+=-]+$/.test(word) ? word : `'${word.replaceAll("'", "'\\''")}'`;
}

/**
 * The command that resumes the session last active on the Yard Log `log`, in that session's host,
 * from the tree `tree`, with a prompt to carry on. None where no session of a known host is
 * named, or where its name is not a plain one, so that what is copied runs nothing but the resume.
 * @param {any} log
 * @param {string} tree
 * @returns {string | null}
 */
export function resumeCommand(log, tree) {
  const sessions = (log?.activity ?? []).filter(
    (/** @type {any} */ each) => Object.hasOwn(RESUMES, each.host) && /^[\w.-]+$/.test(each.session ?? ''),
  );
  const last = sessions.reduce(
    (/** @type {any} */ latest, /** @type {any} */ each) => (!latest || ms(each.lastEnded) > ms(latest.lastEnded) ? each : latest),
    null,
  );
  return last ? `cd ${shellWord(tree)} && ${RESUMES[last.host](last.session, shellWord(CARRY_ON))}` : null;
}

/**
 * @typedef {{ pause: boolean, resume: boolean, back: LineStation[], note: string | null }} Controls
 */

/**
 * What the person may do with the Assembly from its head: pause one at work or waiting on them;
 * resume the pause they made; send it back to any station before its own; and what the head says
 * of a pause. A pause by an interruption offers no resume, since it lifts once a session carries
 * on. A shipped or dropped Assembly, and one read from a branch the tree is not on, offer nothing.
 * No control starts an agent.
 * @param {any} assembly
 * @param {boolean} inherited
 * @returns {Controls}
 */
export function controlsOf(assembly, inherited) {
  if (inherited || assembly.state === 'shipped' || assembly.state === 'dropped') {
    return { pause: false, resume: false, back: [], note: null };
  }
  const line = /** @type {LineStation[]} */ (assembly.line?.stations ?? []);
  const at = line.findIndex((station) => station.id === assembly.station);
  const back = at > 0 ? line.slice(0, at) : [];
  if (assembly.state !== 'paused') return { pause: true, resume: false, back, note: null };
  const open = (assembly.pauses ?? []).find((/** @type {any} */ pause) => !pause.resumed);
  return open?.cause === 'person'
    ? { pause: false, resume: true, back, note: RESUMES_ON_PROMPT }
    : { pause: false, resume: false, back, note: RESUMES_ON_SESSION };
}
