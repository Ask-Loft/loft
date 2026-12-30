// The events not yet posted to the page server: kept in order, at most MOST, and posted with the
// page server's control token once it answers (the Feature "Record a session's events"); or, where
// `loft` translates them, the observations Yard's events are made of, each batch relayed once it is
// whole, and sent again, never as events, where the relay does not report it posted. It is sent
// again whole but for the observations the relay names as invalid, which no retry would mend.

import type { EngineInterface } from 'claude-code'

import { loftArgv, runLoft, type Settings } from '../loft'
import { isObject, records } from '../model'

/** The most events kept while the page server does not answer; past it the oldest is dropped. */
export const MOST = 1000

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
  isPosting: boolean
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
  return { port, queue: [], dropped: 0, droppedRequests: 0, isPosting: false }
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

/** A number an event holds under `name`, or none. */
function numberAt(event: Event, name: 'dropped' | 'droppedRequests'): number {
  const value = event[name]
  return typeof value === 'number' ? value : 0
}

/** Drops the oldest past MOST, counting them and the model requests among them. */
function trim(box: Outbox) {
  const over = box.queue.length - MOST
  if (over > 0) drop(box, box.queue.splice(0, over))
}

/** Counts `gone` as dropped, and the model requests among them; one that held numbers dropped before it passes them on. */
function drop(box: Outbox, gone: Event[]) {
  for (const event of gone) {
    box.dropped += 1 + numberAt(event, 'dropped')
    box.droppedRequests += (event.kind === 'request' ? 1 : 0) + numberAt(event, 'droppedRequests')
  }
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
 * The document of one run of `loft yard claude hook` with `args`, given `body`; none where it gave
 * none, or cannot be run, as once the session has ended.
 */
async function runHook($: EngineInterface, box: Outbox, relay: Settings, args: string[], body: unknown, timeoutMs: number) {
  const argv = loftArgv(relay, ['yard', 'claude', 'hook', ...args, '--port', String(box.port)])
  try {
    const { doc } = await runLoft($, await $.session.cwd(), argv, { stdin: JSON.stringify(body), timeoutMs })
    return doc
  } catch {
    return undefined
  }
}

/**
 * Posts `body` to the page server's `path` with the control token; its answer where it took it, an
 * empty one where the answer is no JSON object, and none where it did not take it. A token it
 * refuses is forgotten, so that the next post reads the one a newer page server made.
 */
export async function answerOf($: EngineInterface, box: Outbox, path: string, body: unknown): Promise<Record<string, unknown> | undefined> {
  if (box.relay) {
    const doc = await runHook($, box, box.relay, ['--post', path], body, path === '/api/events' ? 32000 : 2000)
    return doc?.outcome === 'posted' && isObject(doc.answer) ? doc.answer : undefined
  }
  const token = await tokenOf($, box)
  if (token === undefined) return undefined
  try {
    const posted = await $.http.fetch(`http://127.0.0.1:${box.port}${path}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
      body: JSON.stringify(body),
    })
    if (posted.status === 401 || posted.status === 403) box.token = undefined
    if (!posted.ok) return undefined
    return objectOf(posted.text)
  } catch {
    return undefined
  }
}

/**
 * Relays the batch `sent` of observations in one run of the relay, which reads it whole and posts
 * the events it comes to: whether it did, and the places in the batch of the observations it
 * refused it for. A batch refused with no such place may be taken when it is sent again.
 */
async function observed($: EngineInterface, box: Outbox, relay: Settings, sent: Event[]): Promise<{ posted: boolean; invalid: Set<number> }> {
  const batch = { version: box.observations, observations: sent }
  const doc = await runHook($, box, relay, ['--observations'], batch, 32000)
  const sites = records(doc?.errors).flatMap(error => records(error.sites))
  const places = sites.map(site => /^\/observations\/(\d+)$/.exec(String(site.path))?.[1])
  const invalid = places.filter(place => place !== undefined).map(Number)
  return { posted: doc?.outcome === 'posted', invalid: new Set(invalid.filter(place => place < sent.length)) }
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

/** Posts `body` to the page server's `path` with the control token; whether it took it. */
export async function postToServer($: EngineInterface, box: Outbox, path: string, body: unknown): Promise<boolean> {
  return (await answerOf($, box, path, body)) !== undefined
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
 * Posts every kept event in order; those the page server does not take stay kept. A post takes its
 * events out of the queue while it is under way, so an event kept meanwhile waits behind them. An
 * observation the relay names as invalid is dropped, and the rest sent again at once.
 */
export async function flush($: EngineInterface, box: Outbox): Promise<void> {
  if (box.isPosting) return
  box.isPosting = true
  try {
    while (box.queue.length > 0) {
      if (!box.relay && (await tokenOf($, box)) === undefined) return
      const sent = box.queue.splice(0)
      // The first event posted after a drop says how many were dropped, and keeps the numbers on every
      // retry; one a post through `loft` carried already keeps the payload it had.
      carry(box, sent)
      identify(box, sent)
      if (box.relay) for (const event of sent) relayed.add(event)
      if (box.relay && box.observations !== undefined) {
        const { posted, invalid } = await observed($, box, box.relay, sent)
        if (posted) continue
        drop(box, sent.filter((_, place) => invalid.has(place)))
        box.queue.unshift(...sent.filter((_, place) => !invalid.has(place)))
        trim(box)
        if (invalid.size === 0) return
        continue
      }
      if (!(await postToServer($, box, '/api/events', sent))) {
        box.queue.unshift(...sent)
        trim(box)
        return
      }
    }
  } finally {
    box.isPosting = false
  }
}
