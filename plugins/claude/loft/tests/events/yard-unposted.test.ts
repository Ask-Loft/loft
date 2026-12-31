import { expect, test } from 'claude-code/testing'

import { flush, MOST } from '../../hooks/adapter/outbox'
import { reasonOf } from '../../hooks/adapter/unposted'
import { GUARDED, relaying } from './relay'
import { SESSION, start, world } from '../yard-world'

// What the mod tells of the events it could not post, once its tries have failed for 60 seconds:
// a notice in the session and its beat to the page server; and what a session that goes on in a
// new process counts of what the last one lost (the Feature "Learn of events that were not
// recorded").

const MINUTE = 60_000

/** Tries again each 5 seconds for `ms`, as the beat does. */
async function trying({ $, box, world }: ReturnType<typeof relaying>, ms: number) {
  for (const end = world.now + ms; world.now < end; ) {
    world.now += 5000
    await flush($, box)
  }
}

test('once tries have failed for 60 seconds the session is told once of the events, the requests among them and why', async () => {
  const session = relaying()
  const { $, box, good, world } = session
  world.isRunnable = false
  good('t1')
  good('t1', 'request')
  good('t1', 'request')
  await flush($, box)
  await trying(session, MINUTE - 5000)
  expect(world.toasts).toEqual([])
  await trying(session, 5000)
  expect(world.toasts).toHaveLength(1)
  const [told] = world.toasts
  expect(told).toContain('3 events of this session')
  expect(told).toContain('model requests: 2')
  expect(told).toContain("failed to start: ENOENT: no such file or directory, posix_spawn 'loft'")
  expect(told).toContain('goes on trying')
  expect(told).toContain('lost')
  expect(told).toContain('loft yard doctor')
  // However long it goes on, and whatever comes meanwhile.
  good('t2')
  await trying(session, 10 * MINUTE)
  expect(world.toasts).toHaveLength(1)
})

test('the notice gives the reason loft gives where loft ran and did not post the events', async () => {
  const session = relaying(Array.from({ length: 20 }, () => 'undelivered' as const))
  session.good('t1')
  await flush(session.$, session.box)
  await trying(session, MINUTE)
  expect(session.world.toasts).toHaveLength(1)
  expect(session.world.toasts[0]).toContain('The verified Yard server did not accept the post')
})

test('events posted within 60 seconds of the first failed try are told of by no notice, however often that happens', async () => {
  const session = relaying()
  const { $, box, good, taken, world } = session
  for (let spell = 1; spell <= 3; spell++) {
    world.isRunnable = false
    good(`t${spell}`)
    await flush($, box)
    await trying(session, MINUTE - 5000)
    world.isRunnable = true
    await trying(session, 5000)
    expect(taken).toHaveLength(spell)
  }
  expect(world.toasts).toEqual([])
})

test('once every event was posted, tries that fail for another 60 seconds are told of again', async () => {
  const session = relaying()
  const { good, world } = session
  for (const turn of ['t1', 't2']) {
    world.isRunnable = false
    good(turn)
    await trying(session, 2 * MINUTE)
    world.isRunnable = true
    await trying(session, 5000)
  }
  expect(world.toasts).toHaveLength(2)
})

test('the number of events told counts those dropped that no post has told of yet', async () => {
  const session = relaying()
  const { $, box, good, world } = session
  world.isRunnable = false
  good('first', 'request')
  for (let n = 0; n < MOST; n++) good(`t${n}`)
  await flush($, box)
  await trying(session, MINUTE)
  expect(world.toasts[0]).toContain(`${MOST + 1} events of this session`)
  expect(world.toasts[0]).toContain('model requests: 1')
})

test('a session that goes on in a new process counts on its first event what the last process left unposted', async () => {
  const last = relaying()
  last.world.isRunnable = false
  last.good('t1')
  last.good('t1', 'request')
  await flush(last.$, last.box)
  // The first process ends here. The second, which posts nothing before it ends, leaves the
  // numbers to the third.
  const second = relaying([], new Set(), last.stored)
  await flush(second.$, second.box)
  second.world.isRunnable = false
  second.good('t2', 'request')
  await flush(second.$, second.box)
  const third = relaying([], new Set(), last.stored)
  third.good('t3')
  third.good('t4')
  await flush(third.$, third.box)
  expect(third.taken.map(({ dropped, droppedRequests }) => [dropped, droppedRequests])).toEqual([[3, 2], [undefined, undefined]])
  // Told once, it is counted no more.
  const fourth = relaying([], new Set(), last.stored)
  fourth.good('t5')
  await flush(fourth.$, fourth.box)
  expect(fourth.taken[0]).not.toHaveProperty('dropped')
  expect(last.stored.size).toBe(0)
})

test('a session whose events were all posted leaves none to count, and another session counts none of what one left', async () => {
  const session = relaying(['undelivered'])
  session.good('t1')
  await flush(session.$, session.box)
  const other = relaying([], new Set(), session.stored)
  other.world.session = 's2'
  other.good('t1')
  await flush(other.$, other.box)
  expect(other.taken[0]).not.toHaveProperty('dropped')
  await flush(session.$, session.box)
  expect(session.taken).toHaveLength(1)
  const next = relaying([], new Set(), session.stored)
  next.good('t2')
  await flush(next.$, next.box)
  expect(next.taken[0]).not.toHaveProperty('dropped')
})

test('what waits as the session goes on under a new id after /clear is left to that id alone', async () => {
  const session = relaying()
  const { $, box, good, stored, world } = session
  world.isRunnable = false
  good('t1')
  await flush($, box)
  world.session = 's2'
  await flush($, box)
  const next = (id: string) => {
    const process = relaying([], new Set(), new Map(stored))
    process.world.session = id
    process.good('later')
    return process
  }
  const [old, continued] = [next('s1'), next('s2')]
  await flush(old.$, old.box)
  await flush(continued.$, continued.box)
  expect(old.taken[0]).not.toHaveProperty('dropped')
  expect(continued.taken[0]!.dropped).toBe(1)
})

test('a beat tells the page server of the events once tries have failed for 60 seconds, and of none once they are posted', async ($, on) => {
  const w = world(on, { protocol: 4 })
  w.state.answersBeat = true
  await start($)
  w.state.postStatus = 503
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.settle()
  const since = '2026-10-22T09:30:00Z'
  await w.clock.advance(MINUTE - 5000)
  expect(w.state.beats.some(beat => 'unposted' in beat)).toBe(false)
  await w.clock.advance(10_000)
  expect(w.state.beats.at(-1)).toEqual({
    session: SESSION,
    host: 'claude-code',
    unposted: { events: 1, requests: 0, since, reason: 'the page server answered 503' },
  })
  w.state.postStatus = 200
  await w.clock.advance(10_000)
  expect(w.state.beats.at(-1)).toEqual({ session: SESSION, host: 'claude-code' })
})

test('events that wait as the session goes on under a new id after /clear are told under that id, and once under the old one as none', async ($, on) => {
  const w = world(on, { protocol: 4 })
  w.state.answersBeat = true
  await start($)
  w.state.postStatus = 503
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.advance(MINUTE + 10_000)
  expect(w.state.beats.at(-1)).toHaveProperty('unposted')
  await $.session.end({ reason: 'clear', sessionId: SESSION } as never)
  w.state.session = 'session-2'
  w.state.beats.length = 0
  await w.clock.advance(15_000)
  const beatsOf = (session: string) => w.state.beats.filter(beat => beat.session === session)
  expect(beatsOf(SESSION)).toEqual([{ session: SESSION, host: 'claude-code' }])
  expect(beatsOf('session-2').length).toBeGreaterThan(1)
  for (const beat of beatsOf('session-2')) expect(beat.unposted).toMatchObject({ events: 1 })
})

test('the first beat of a new process tells of what the last one lost, until a post has carried it', async ($, on) => {
  const since = Date.UTC(2026, 9, 22, 9, 0, 0)
  const left = { events: 57, requests: 40, since, reason: 'why it failed' }
  const w = world(on, { protocol: 4, stored: { [`unposted:${SESSION}`]: left } })
  w.state.answersBeat = true
  await start($)
  await w.clock.advance(10_000)
  expect(w.state.beats.length).toBeGreaterThan(1)
  for (const beat of w.state.beats) expect(beat.unposted).toEqual({ ...left, since: '2026-10-22T09:00:00Z' })
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.advance(10_000)
  const posted = w.state.posts.filter(post => post.url.endsWith('/api/events')).flatMap(post => post.events)
  expect(posted[0]).toMatchObject({ dropped: 57, droppedRequests: 40 })
  expect(w.state.beats.at(-1)).not.toHaveProperty('unposted')
})

test('a reason told is one line of at most 300 characters that names no settings file by its path', () => {
  expect(reasonOf('\n  first line \nsecond')).toBe('first line')
  expect(reasonOf('x'.repeat(400))).toHaveLength(300)
  expect(reasonOf(GUARDED)).toBe(GUARDED)
  expect(reasonOf('cannot read /home/reader/.claude/settings.json')).not.toContain('.claude/settings.json')
  expect(reasonOf('')).toBe('no reason was given')
})
