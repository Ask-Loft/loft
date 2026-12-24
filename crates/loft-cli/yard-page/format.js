// Words and numbers as the page shows them: times, lengths of time, counts, and who acted.

/**
 * @typedef {{ host?: string, session?: string, agent?: string, agentType?: string,
 *   name?: string, email?: string }} Actor
 * @typedef {{ at: string, revision: number, by: Actor }} Act
 */

/**
 * Milliseconds since the epoch of an RFC 3339 time, or NaN.
 * @param {string | undefined} at
 */
export function ms(at) {
  return at ? Date.parse(at) : NaN;
}

/** The time of day of `date`. @param {Date} date */
function clock(date) {
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

/**
 * A time with its whole date, whatever day it is read on, or the time of day alone where it falls
 * on the same day as `beside`, a time shown whole beside it.
 * @param {string | undefined} at
 * @param {string} [beside]
 */
export function dated(at, beside) {
  const time = ms(at);
  if (Number.isNaN(time)) return '';
  const date = new Date(time);
  if (beside && date.toDateString() === new Date(ms(beside)).toDateString()) return clock(date);
  return `${date.toLocaleDateString([], { day: 'numeric', month: 'short', year: 'numeric' })}, ${clock(date)}`;
}

/**
 * A time as the page shows it: the time of day for today, else the date and the time.
 * @param {string | undefined} at
 * @param {Date} [now]
 */
export function when(at, now = new Date()) {
  const time = ms(at);
  if (Number.isNaN(time)) return '';
  const date = new Date(time);
  if (date.toDateString() === now.toDateString()) return clock(date);
  return `${date.toLocaleDateString([], { day: 'numeric', month: 'short' })}, ${clock(date)}`;
}

/**
 * A length of time in words: `45 s`, `12 min`, `2 h 5 min`.
 * @param {number} millis
 */
export function length(millis) {
  const seconds = Math.max(0, Math.round(millis / 1000));
  if (seconds < 60) return `${seconds} s`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest ? `${hours} h ${rest} min` : `${hours} h`;
}

/**
 * A length of time that may last days, in words: `3 d 4 h` from a day on, and as `length` has it
 * below that.
 * @param {number} millis
 */
export function span(millis) {
  const hours = Math.floor(Math.round(millis / 60_000) / 60);
  if (hours < 24) return length(millis);
  const rest = hours % 24;
  return rest ? `${Math.floor(hours / 24)} d ${rest} h` : `${hours / 24} d`;
}

/**
 * A count of tokens: `950`, `12.4k`, `3.1M`.
 * @param {number} count
 */
export function tokens(count) {
  if (!count) return '0';
  if (count < 1000) return String(count);
  if (count < 1_000_000) return `${(count / 1000).toFixed(count < 10_000 ? 1 : 0)}k`;
  return `${(count / 1_000_000).toFixed(1)}M`;
}

/**
 * Who acted, in words: the person's name, `main agent` or the subagent's type.
 * @param {Actor | undefined} by
 */
export function who(by) {
  if (!by) return 'unknown';
  if (by.name) return by.name;
  if (by.agentType) return by.agentType;
  if (by.agent) return 'subagent';
  return 'main agent';
}

/**
 * The agent a task was worked on by, as a card or a row has room to say: `main agent`, or the
 * subagent's type and the start of its id, which tells it from another of its type.
 * @param {Actor} by
 */
export function worker(by) {
  return by.agent ? `${by.agentType ?? 'subagent'} ${by.agent.slice(0, 8)}` : 'main agent';
}

/** The full execution identity, kept separate from a stage's owner and version author. A T3
 * delegate's agent id is its session's, which is given once.
 * @param {Actor} by
 */
export function assignee(by) {
  const identity = [...new Set([by.host, by.session, by.agent ?? 'main'])].join(' / ');
  return by.agentType ? `${identity} (${by.agentType})` : identity;
}

/**
 * The agent an actor names, as one key: its session, and its subagent where it is one.
 * @param {Actor | undefined} by
 */
export function agentKey(by) {
  if (!by) return '';
  const session = by.host === 'claude-code' ? String(by.session ?? '') : `${by.host}~${by.session ?? ''}`;
  return by.agent ? `${session}/${by.agent}` : session;
}

/** The session of an agent, a subagent's included, as one key. @param {{ host?: string, session?: string }} by */
export function sessionKey(by) {
  return agentKey({ host: by.host ?? 'claude-code', session: by.session });
}

/** The names of the hosts Yard knows, by the name its records give each. */
const HOSTS = new Map([
  ['claude-code', 'Claude Code'],
  ['codex', 'Codex'],
]);

/**
 * The name of the host an agent runs in, or the host as its records give it where Yard knows no
 * other name for it.
 * @param {string | undefined} host
 */
export function hostName(host) {
  return HOSTS.get(host ?? '') ?? host ?? 'an unknown host';
}

/**
 * A word with its count: `1 block`, `3 blocks`.
 * @param {number} count
 * @param {string} one
 * @param {string} [many]
 */
export function count(count, one, many = `${one}s`) {
  return `${count} ${count === 1 ? one : many}`;
}

/**
 * Where a site lies, as `path:line`, or the path alone where it names no line.
 * @param {{ path?: string, line?: number }} site
 */
export function place(site) {
  return `${site.path ?? ''}${site.line ? `:${site.line}` : ''}`;
}

/**
 * The last part of a path.
 * @param {string} path
 */
export function base(path) {
  const parts = String(path ?? '').split('/').filter(Boolean);
  return parts[parts.length - 1] ?? path;
}
