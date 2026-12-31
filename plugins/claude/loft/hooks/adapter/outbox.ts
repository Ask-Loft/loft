// The events not yet posted to the page server: kept in order, at most MOST, and posted with the
// page server's control token once it answers (the Feature "Record a session's events"); or, where
// `loft` translates them, the observations Yard's events are made of, each batch relayed once it is
// whole, and sent again, never as events, where the relay does not report it posted. It is sent
// again whole but for the observations no retry would mend: those the relay names as invalid, and
// those Claude Code's guard refuses to run it with. What each try leaves, and why it failed, goes to
// `unposted`, which tells of it.

import type { EngineInterface } from 'claude-code'

import { loftArgv, runLoft, withoutSettings, type Ran, type Settings } from '../loft'
import { isObject, numberOf, records } from '../model'
import { failureOf } from './run'
import { note, reasonOf, takeUp, unpostedOf, type Tally, type Unposted } from './unposted'

/** The most events kept while the page server does not answer; past it the oldest is dropped. */
export const MOST = 1000

/** How long the relay of a batch of events may take before Claude Code stops it, in milliseconds. */
const RELAY_MS = 32000

export type Event = Record<string, unknown> & { kind: string }

/**
 * The events not yet posted, and how many were dropped, and of those how many were model requests,
 * since an event last took the numbers to post them.
 */
export type Outbox = {
  port: number
  queue: Event[]
  dropped: number
  droppedRequests: number
  /** The flush under way, where one is. */
  posting?: Promise<void>
  /** The events that the post under way took out of the queue, and has neither posted nor dropped yet. */
  underWay: Event[]
  /** What is told of the events not recorded. */
  unposted: Unposted
  relay?: Settings
  /**
   * The version of the observation format the relay translates, where it does: the queue then
   * holds observations, which `loft yard claude hook --observations` makes Yard's events of.
   */
  observations?: number
  denials?: boolean
  token?: string
  /** Where `~/.yard/token` is, once the home directory is known. */
  tokenPath?: string
}

export function outboxOf(port: number): Outbox {
  return { port, queue: [], dropped: 0, droppedRequests: 0, underWay: [], unposted: unpostedOf() }
}

/** An Act's time: UTC, to the second. */
export function timeOf(ms: number): string {
  return new Date(ms).toISOString().replace(/\.\d+Z$/, 'Z')
}

/** Keeps an event, dropping the oldest past MOST. */
export function keep(box: Outbox, event: Event) {
  box.queue.push(event)
  trim(box)
}

/** Drops the oldest past MOST, counting them and the model requests among them. */
function trim(box: Outbox) {
  const over = box.queue.length - MOST
  if (over > 0) lose(box, tallyOf(box.queue.splice(0, over)))
}

/** The number of `events` and of the model requests among them; one that holds numbers dropped before it passes them on. */
function tallyOf(events: Event[]): Tally {
  const tally = { events: 0, requests: 0 }
  for (const event of events) {
    tally.events += 1 + numberOf(event.dropped)
    tally.requests += (event.kind === 'request' ? 1 : 0) + numberOf(event.droppedRequests)
  }
  return tally
}

/** The events not recorded: those that wait or that the post under way took, and those dropped that no post has told of. */
export function unrecorded(box: Outbox): Tally {
  const { events, requests } = tallyOf([...box.underWay, ...box.queue])
  return { events: events + box.dropped, requests: requests + box.droppedRequests }
}

/** Counts events, and the model requests among them, as dropped. */
function lose(box: Outbox, { events, requests }: Tally) {
  box.dropped += events
  box.droppedRequests += requests
}

/** Counts the events an earlier process of the session left unposted as dropped. */
export async function resume($: EngineInterface, box: Outbox): Promise<void> {
  lose(box, await takeUp($, box.unposted))
}

/**
 * Gives the numbers dropped to the first of `sent` that holds none and that no post through `loft`
 * has carried yet, which then holds them each time it is posted, so that every post of an event, and
 * its event id, carries the same fields.
 */
function carry(box: Outbox, sent: Event[]) {
  if (box.dropped === 0) return
  const carrier = sent.find(event => !('dropped' in event) && !relayed.has(event))
  if (carrier === undefined) return
  carrier.dropped = box.dropped
  carrier.droppedRequests = box.droppedRequests
  box.dropped = 0
  box.droppedRequests = 0
}

export async function tokenOf($: EngineInterface, box: Outbox): Promise<string | undefined> {
  if (box.token !== undefined || box.tokenPath === undefined) return box.token
  try {
    const token = (await $.fs.read(box.tokenPath)).trim()
    if (token !== '') box.token = token
  } catch {
    // No page server has made the token yet.
  }
  return box.token
}

/**
 * Runs `loft yard claude hook` with `args`, given `body`; it cannot be run once the session has ended.
 * The path of a Claude Code settings file is left out of `body`, whatever part of it holds one:
 * Claude Code would run nothing with it.
 */
async function runHook($: EngineInterface, box: Outbox, relay: Settings, args: string[], body: unknown, timeoutMs: number): Promise<Ran> {
  const argv = loftArgv(relay, ['yard', 'claude', 'hook', ...args, '--port', String(box.port)])
  try {
    return await runLoft($, await $.session.cwd(), argv, { stdin: withoutSettings(JSON.stringify(body)), timeoutMs })
  } catch (error) {
    return { exitCode: -1, stderr: '', unrun: String(error) }
  }
}

/** Why nothing is posted before a page server has run once. */
const NO_TOKEN = 'no page server has made its control token'

/** What the page server answered a post that it took; or why it was not taken. */
type Answered = { answer: Record<string, unknown> } | { reason: string }

/**
 * Posts `body` to the page server's `path` with the control token; its answer where it took it, an
 * empty one where the answer is no JSON object, and none where it did not take it.
 */
export async function answerOf($: EngineInterface, box: Outbox, path: string, body: unknown): Promise<Record<string, unknown> | undefined> {
  const answered = await post($, box, path, body)
  return 'answer' in answered ? answered.answer : undefined
}

/** Posts as {@link answerOf} does. A token the page server refuses is forgotten, so that the next post reads the one a newer page server made. */
async function post($: EngineInterface, box: Outbox, path: string, body: unknown): Promise<Answered> {
  if (box.relay) {
    const ran = await runHook($, box, box.relay, ['--post', path], body, path === '/api/events' ? RELAY_MS : 2000)
    const { doc } = ran
    return doc?.outcome === 'posted' && isObject(doc.answer) ? { answer: doc.answer } : { reason: reasonOf(failureOf(ran)) }
  }
  const token = await tokenOf($, box)
  if (token === undefined) return { reason: NO_TOKEN }
  try {
    const posted = await $.http.fetch(`http://127.0.0.1:${box.port}${path}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
      body: JSON.stringify(body),
    })
    if (posted.status === 401 || posted.status === 403) box.token = undefined
    return posted.ok ? { answer: objectOf(posted.text) } : { reason: `the page server answered ${posted.status}` }
  } catch (error) {
    return { reason: reasonOf(error instanceof Error ? error.message : String(error)) }
  }
}

/**
 * What became of a batch of observations: whether the relay posted the events it comes to, or the
 * places in it of the observations it refused it for; or, where Claude Code did not run the relay to
 * its end, why, and whether that was for the time it took.
 */
type Observed = { posted: boolean; invalid: Set<number>; unrun?: string; isLate: boolean }

/**
 * Relays the batch `sent` of observations in one run of the relay, which reads it whole. A batch
 * refused with no place in it may be taken when it is sent again.
 */
async function observed($: EngineInterface, box: Outbox, relay: Settings, sent: Event[]): Promise<Observed> {
  const batch = { version: box.observations, observations: sent }
  // A clock that tells nothing, as once the session has ended, tells of no lateness.
  const now = () => $.clock.now().catch(() => Number.NaN)
  const started = await now()
  const ran = await runHook($, box, relay, ['--observations'], batch, RELAY_MS)
  const { doc, unrun } = ran
  if (doc?.outcome !== 'posted') box.unposted.reason = reasonOf(failureOf(ran))
  const isLate = unrun !== undefined && (await now()) - started >= RELAY_MS
  const sites = records(doc?.errors).flatMap(error => records(error.sites))
  const places = sites.map(site => /^\/observations\/(\d+)$/.exec(String(site.path))?.[1])
  const invalid = places.filter(place => place !== undefined).map(Number)
  return { posted: doc?.outcome === 'posted', invalid: new Set(invalid.filter(place => place < sent.length)), unrun, isLate }
}

/** Takes `done`, which the post under way posted or dropped, out of the events it took, so that they no longer count as waiting. */
function settle(box: Outbox, done: Event[]) {
  const over = new Set(done)
  box.underWay = box.underWay.filter(event => !over.has(event))
}

/** Drops `gone`, which no retry would post, and counts them. */
function drop(box: Outbox, gone: Event[]) {
  lose(box, tallyOf(gone))
  settle(box, gone)
}

/**
 * Relays `sent` in its order, and gives back what of it still waits. An observation the relay names as
 * invalid is dropped, and the rest sent again at once. Where Claude Code refuses to run the relay with
 * them and runs it with none, one of them is what it refuses, as its guard does the name of a settings
 * file: it is sought by halves, so that the others go meanwhile, and dropped alone once it was refused
 * twice by itself, `again` the second time. Where the relay runs with none neither, or was stopped for
 * the time it took, nothing says that an observation is at fault, and all of them wait.
 */
async function deliver($: EngineInterface, box: Outbox, relay: Settings, sent: Event[], again = false): Promise<Event[]> {
  const { posted, invalid, unrun, isLate } = await observed($, box, relay, sent)
  if (posted) {
    settle(box, sent)
    return []
  }
  if (invalid.size > 0) {
    drop(box, sent.filter((_, place) => invalid.has(place)))
    const rest = sent.filter((_, place) => !invalid.has(place))
    return rest.length > 0 ? deliver($, box, relay, rest) : []
  }
  if (unrun === undefined || isLate) return sent
  if (again) {
    drop(box, sent)
    return []
  }
  if ((await observed($, box, relay, [])).unrun !== undefined) return sent
  if (sent.length === 1) return deliver($, box, relay, sent, true)
  const half = Math.ceil(sent.length / 2)
  const left = await deliver($, box, relay, sent.slice(0, half))
  const later = sent.slice(half)
  return left.length > 0 ? [...left, ...later] : deliver($, box, relay, later)
}

/** `text` as a JSON object, or an empty one. */
function objectOf(text: string): Record<string, unknown> {
  try {
    const doc: unknown = JSON.parse(text)
    return isObject(doc) ? doc : {}
  } catch {
    return {}
  }
}

/** The events a post through `loft` has carried: the page server may have recorded them unanswered. */
const relayed = new WeakSet<Event>()

/**
 * Gives each of `sent` an id of its own once, which every post of it repeats: a reply can be lost after
 * the page server recorded the batch, and an event it already holds is then counted once.
 */
function identify(box: Outbox, sent: Event[]) {
  const field = box.observations === undefined ? 'eventId' : 'id'
  for (const event of sent) event[field] ??= crypto.randomUUID()
}

/**
 * Tells the page server of none under each id it was last told events under: the one the session goes
 * by once none is left, and any it went by before, as before `/clear`, which has ended and is not to
 * be heard by that.
 */
export async function takeBack($: EngineInterface, box: Outbox): Promise<void> {
  const { toldAs } = box.unposted
  try {
    for (const [each, none] of [...toldAs]) {
      // Asked for each: the session can go on under another id while an answer is awaited.
      const hasEnded = each !== (await $.session.id())
      if (!hasEnded && box.unposted.left !== undefined) continue
      const answer = await answerOf($, box, '/api/heard', hasEnded ? { ...none, ended: true } : none)
      if (answer !== undefined) toldAs.delete(each)
    }
  } catch {
    // The session has ended, and what was told stands.
  }
}

/**
 * Posts every kept event in order; those the page server does not take stay kept, and are told of
 * once they have waited for long (`note`). The flush that leaves none takes back what was told, since
 * the session can end before its next beat; where the page server does not take that, the beats go on
 * trying. One flush runs at a time: asked for while one does, it is that one, which may end before an
 * event kept meanwhile is posted.
 */
export function flush($: EngineInterface, box: Outbox): Promise<void> {
  box.posting ??= (async () => {
    const { left } = box.unposted
    try {
      await resume($, box)
      await postKept($, box)
      await note($, box.unposted, unrecorded(box), box.queue.length > 0)
    } finally {
      box.posting = undefined
    }
    if (left !== undefined && box.unposted.left === undefined) void takeBack($, box)
  })()
  return box.posting
}

/** Posts every event kept until now: ends once each was posted, or was tried after this was asked. */
export async function flushKept($: EngineInterface, box: Outbox): Promise<void> {
  await box.posting
  if (box.queue.length > 0) await flush($, box)
}

/**
 * Posts what is kept until nothing is or a post is not taken. A post takes its events out of the
 * queue while it is under way, so an event kept meanwhile waits behind them. An observation that can
 * never be posted is dropped alone (`deliver`).
 */
async function postKept($: EngineInterface, box: Outbox): Promise<void> {
  while (box.queue.length > 0) {
    const sent = box.queue.splice(0)
    // The first event posted after a drop says how many were dropped, and keeps the numbers on every
    // retry; one a post through `loft` carried already keeps the payload it had.
    carry(box, sent)
    identify(box, sent)
    if (box.relay) for (const event of sent) relayed.add(event)
    box.underWay = sent
    let left: Event[] = []
    if (box.relay && box.observations !== undefined) left = await deliver($, box, box.relay, sent)
    else {
      const answered = await post($, box, '/api/events', sent)
      if ('reason' in answered) {
        box.unposted.reason = answered.reason
        left = sent
      }
    }
    box.underWay = []
    if (left.length === 0) continue
    box.queue.unshift(...left)
    trim(box)
    return
  }
}
