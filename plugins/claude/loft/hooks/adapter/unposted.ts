// What the mod tells of the events it could not post (the Feature "Learn of events that were not
// recorded"). Once its tries have failed for TOLD_AFTER, a notice in the session says how many are
// not recorded and why, and each beat tells the page server the same, which shows it on the page.
// The numbers are also kept across sessions under the session's id, so that the session, going on
// in a new process, counts what the last one lost.

import type { EngineInterface } from 'claude-code'

import { counted, isObject, numberOf, textOf } from '../model'

/** How long tries fail before anything is told, in milliseconds: one may take 32 seconds, and the next comes 5 later. */
const TOLD_AFTER = 60_000

/** The most characters of a reason. */
const REASON_LENGTH = 300

/** A number of events, and of the model requests among them. */
export type Tally = { events: number; requests: number }

/** Events not recorded: how many, and why the last try to post them failed. */
export type LeftOut = Tally & { reason: string }

/** The same, since the first try that failed, in milliseconds since the epoch. */
type Left = LeftOut & { since: number }

export type Unposted = {
  /** What the last try left; none once every event was posted. */
  left?: Left
  /** Why the last try that failed did. */
  reason: string
  /** Whether the session was told of these. */
  isTold: boolean
  /** The session whose numbers are kept, once those its last process left were taken up. */
  session?: string
  /** The sessions whose last beat told the page server of events, each with the beat that tells of none. */
  toldAs: Map<string, Record<string, unknown>>
}

export function unpostedOf(): Unposted {
  return { reason: reasonOf(''), isTold: false, toldAs: new Map() }
}

/** Where the numbers of `session` are kept across sessions. */
const keyOf = (session: string) => `unposted:${session}`

/** `text` as a reason is told: its first line that says anything, without its final period, cut to its most characters. */
export function reasonOf(text: string): string {
  const said = text.split('\n').map(each => each.trim()).find(each => each !== '') ?? 'no reason was given'
  const line = [...said.replace(/\.$/, '')]
  return line.length > REASON_LENGTH ? `${line.slice(0, REASON_LENGTH - 1).join('')}…` : line.join('')
}

/** The numbers of a session's events as a notice tells them. */
export const numbersOf = ({ events, requests }: Tally) =>
  `${counted(events, 'event', 'events')} of this session (model requests: ${requests})`

/**
 * The events an earlier process of the session left unposted, once for each session this one runs:
 * they are lost, and still told of until a post carries their number. What waits as the session
 * goes on under another id is left to that id alone.
 */
export async function takeUp($: EngineInterface, unposted: Unposted): Promise<Tally> {
  const none = { events: 0, requests: 0 }
  try {
    const session = await $.session.id()
    const before = unposted.session
    if (session === before) return none
    unposted.session = session
    if (before !== undefined && unposted.left !== undefined) await $.store.delete(keyOf(before))
    const kept = await $.store.get(keyOf(session))
    if (!isObject(kept) || numberOf(kept.events) <= 0) return none
    const lost = { events: numberOf(kept.events), requests: numberOf(kept.requests) }
    if (unposted.left === undefined) {
      unposted.reason = reasonOf(textOf(kept.reason))
      unposted.left = { ...lost, since: numberOf(kept.since), reason: unposted.reason }
    }
    return lost
  } catch {
    // Without what is kept across sessions, the session counts what it knows itself.
    return none
  }
}

/**
 * Notes what a try left: `tally`, the events not recorded, of which some wait where `isWaiting`.
 * The session is told of those that wait once tries have failed for TOLD_AFTER.
 */
export async function note($: EngineInterface, unposted: Unposted, tally: Tally, isWaiting: boolean): Promise<void> {
  const { left, session } = unposted
  if (tally.events === 0) {
    unposted.left = undefined
    unposted.isTold = false
    if (left !== undefined && session !== undefined) await $.store.delete(keyOf(session)).catch(() => {})
    return
  }
  try {
    const now = await $.clock.now()
    const next = { ...tally, since: left?.since ?? now, reason: unposted.reason }
    unposted.left = next
    if (isWaiting && !unposted.isTold && isDue(next, now)) {
      unposted.isTold = true
      $.ui.toast(noticeOf(next), { timeoutMs: 15000 })
    }
    if (session !== undefined) await $.store.set(keyOf(session), next)
  } catch {
    // The session has ended, or nothing is kept across sessions here.
  }
}

/** Whether tries have failed for as long as what they left waits to be told. */
const isDue = ({ since }: Left, now: number) => now - since >= TOLD_AFTER

/** What the beat at `now` tells the page server of the events not recorded, once it is due. */
export function told({ left }: Unposted, now: number): Left | undefined {
  return left !== undefined && isDue(left, now) ? left : undefined
}

function noticeOf(left: Left): string {
  return `Yard has not recorded ${numbersOf(left)}: ${left.reason}. The Loft plugin goes on trying, but what it still keeps when the session ends is lost. Run loft yard doctor.`
}
