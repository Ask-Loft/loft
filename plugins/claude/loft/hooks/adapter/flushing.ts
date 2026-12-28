// The flush of the outbox in the background (the Feature "Flush in the background"): where the
// `loft` the mod runs speaks the yard protocol that brings `loft yard flush`, the mod runs it
// without waiting for it at the session's first beat and after each write of Yard Log it makes
// (`startFlush`), and at each later beat while the last flush left work, once the `notBefore` that
// flush gave has passed (`flushAtBeat`), so that a Yard Server that is down costs the session no
// process at each beat. Where it left only versions put off until later, the first beat an hour
// after it ended flushes them. A write starts one even then, and after one that ended `off`: it may
// be for another Yard Server, or the first since the person turned connected mode on in the middle
// of the session, and the run itself keeps away from an address that is paused. One flush runs at a
// time: a write made while one runs is followed by one more once it ends, and one that still runs
// 6 minutes after it started is stopped.

import type { EngineInterface } from 'claude-code'

import type { Settings } from '../loft'
import { FLUSHES } from './contract'
import { yard } from './run'

/** How long a flush may run before the mod stops it: a minute past the 5 after which it ends by itself. */
export const MOST_MS = 6 * 60_000

/** How long a version put off until later is not sent again: an hour, as `loft yard flush` keeps to. */
const LATER_MS = 60 * 60_000

/** The `loft yard` commands that write Yard Log, after which the mod flushes. */
export const WRITES: ReadonlySet<string> = new Set(['write', 'task', 'published', 'answer', 'withdraw', 'close'])

export type Flushing = {
  /** Whether a flush the mod started still runs. */
  running: boolean
  /** Whether a write came while it ran, so that one more follows it. */
  again: boolean
  /** Whether the last flush left work: it ended `failed`, `busy` or `paused`, or counted entries `remaining` or `later`, and did not end `off`. */
  leftWork: boolean
  /** The time, in milliseconds since the epoch, before which no beat flushes: the one before which the last flush said no run makes a request, or an hour after its end where it left only versions put off; 0 where there is none. */
  notBefore: number
}

export function flushingOf(): Flushing {
  return { running: false, again: false, leftWork: false, notBefore: 0 }
}

/** The time `notBefore` names, in milliseconds since the epoch, or 0 where it names none. */
function msOf(notBefore: unknown): number {
  const time = typeof notBefore === 'string' ? Date.parse(notBefore) : Number.NaN
  return Number.isNaN(time) ? 0 : time
}

/** Whether `count`, a count of the flush's result, is one of any entry. */
function counts(count: unknown): boolean {
  return typeof count === 'number' && count > 0
}

/** Starts `loft yard flush` in `cwd` without waiting for it, or has the one that runs followed by one more. */
export function startFlush($: EngineInterface, settings: Settings, flushing: Flushing, cwd: string): void {
  if ((settings.protocol ?? 0) < FLUSHES) return
  if (flushing.running) {
    flushing.again = true
    return
  }
  flushing.running = true
  void (async () => {
    const ran = await yard($, settings, cwd, ['flush'], { beyond: false, timeoutMs: MOST_MS })
    const outcome = ran.doc?.outcome
    const unsent = !['sent', 'empty'].includes(String(outcome)) || counts(ran.doc?.remaining)
    const later = counts(ran.doc?.later)
    const ended = await $.clock.now()
    flushing.notBefore = Math.max(msOf(ran.doc?.notBefore), !unsent && later ? ended + LATER_MS : 0)
    flushing.leftWork = outcome !== 'off' && (unsent || later)
    flushing.running = false
    if (flushing.again) {
      flushing.again = false
      startFlush($, settings, flushing, cwd)
    }
  })()
}

/** At a beat after the session's first: flushes while the last flush left work, once `notBefore` has passed and none runs. */
export function flushAtBeat($: EngineInterface, settings: Settings, flushing: Flushing, cwd: string): void {
  if (!flushing.leftWork) return
  void (async () => {
    const now = await $.clock.now()
    // Read after the wait for the clock, during which a write may have started a flush.
    if (flushing.leftWork && !flushing.running && now >= flushing.notBefore) startFlush($, settings, flushing, cwd)
  })()
}
