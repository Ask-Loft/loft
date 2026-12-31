import { expect, test } from 'claude-code/testing'

import { flush, MOST } from '../../hooks/adapter/outbox'
import { beat, serverOf } from '../../hooks/adapter/server'
import { reasonOf } from '../../hooks/adapter/unposted'
import { GUARDED, relaying } from './relay'
import { deferred, eventPosts, SESSION, start, world, type Engine } from '../yard-world'

// What the mod tells of the events it could not post, once its tries have failed for 60 seconds:
// a notice in the session and its beat to the page server; and what a session that goes on in a
// new process counts of what the last one lost (the Feature "Learn of events that were not
// recorded").

const MINUTE = 60_000

/** A new process that goes on with what the mod keeps across sessions. */
const goingOn = (stored: Map<string, unknown>) => relaying([], new Set(), stored)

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
  const second = goingOn(last.stored)
  await flush(second.$, second.box)
  second.world.isRunnable = false
  second.good('t2', 'request')
  await flush(second.$, second.box)
  const third = goingOn(last.stored)
  third.good('t3')
  third.good('t4')
  await flush(third.$, third.box)
  expect(third.taken.map(({ dropped, droppedRequests }) => [dropped, droppedRequests])).toEqual([[3, 2], [undefined, undefined]])
  // Told once, it is counted no more.
  const fourth = goingOn(last.stored)
  fourth.good('t5')
  await flush(fourth.$, fourth.box)
  expect(fourth.taken[0]).not.toHaveProperty('dropped')
  expect(last.stored.size).toBe(0)
})

test('a session whose events were all posted leaves none to count, and another session counts none of what one left', async () => {
  const session = relaying(['undelivered'])
  session.good('t1')
  await flush(session.$, session.box)
  const other = goingOn(session.stored)
  other.world.session = 's2'
  other.good('t1')
  await flush(other.$, other.box)
  expect(other.taken[0]).not.toHaveProperty('dropped')
  await flush(session.$, session.box)
  expect(session.taken).toHaveLength(1)
  const next = goingOn(session.stored)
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
    const process = goingOn(new Map(stored))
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

/** Starts a session whose events no page server takes, each beat answered, and lets `ms` go by. */
async function unrecorded($: Engine, on: Parameters<typeof world>[0], ms: number) {
  const w = world(on, { protocol: 4 })
  w.state.answersBeat = true
  await start($)
  w.state.postStatus = 503
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.advance(ms)
  return w
}

test('once every event was posted the page server is told of none before the next beat, so that a session that ends first leaves nothing told', async ($, on) => {
  const w = await unrecorded($, on, MINUTE + 10_000)
  expect(w.state.beats.at(-1)).toHaveProperty('unposted')
  const told = w.state.beats.length
  // Events that are still not taken take nothing back.
  await $.turn.start({ text: 'go', turnId: 't2' })
  await w.clock.settle()
  expect(w.state.beats).toHaveLength(told)
  w.state.postStatus = 200
  await $.turn.start({ text: 'go', turnId: 't3' })
  await w.clock.settle()
  expect(w.state.beats.slice(told)).toEqual([{ session: SESSION, host: 'claude-code' }])
})

test('a beat that told of events while they were posted is followed at once by one that tells of none', async ($, on) => {
  const w = await unrecorded($, on, MINUTE - 5000)
  const hearing = deferred<void>()
  w.state.hearing = hearing.promise
  w.state.beats.length = 0
  await w.clock.advance(5000)
  w.state.postStatus = 200
  await $.turn.start({ text: 'go', turnId: 't2' })
  await w.clock.settle()
  hearing.resolve()
  await w.clock.settle()
  expect(w.state.beats.map(beat => 'unposted' in beat)).toEqual([true, false])
})

/** A beat of `session` to a page server that runs. */
const beatOf = ({ $, box }: ReturnType<typeof relaying>, session: string) => beat($, box.relay!, { ...serverOf(), hasServed: true }, box, session, '/work')

/** Lets what the mod does without being waited on come to its end. */
async function settled() {
  for (let n = 0; n < 100; n++) await Promise.resolve()
}

/** Ends the session of `session`, whose clock then tells nothing. */
const ended = ({ $ }: ReturnType<typeof relaying>) => Object.assign($.clock, { now: () => Promise.reject(new Error('the session has ended')) })

/** A session whose last beat told of an event no page server took. */
async function toldOf() {
  const session = relaying()
  session.world.isRunnable = false
  session.good('t1')
  await flush(session.$, session.box)
  await trying(session, MINUTE)
  await beatOf(session, 's1')
  expect(session.beats.splice(0)).toMatchObject([{ session: 's1', unposted: { events: 1 } }])
  return session
}

test("a beat that the session's end overtakes tells the page server nothing", async () => {
  const session = await toldOf()
  ended(session)
  await beatOf(session, 's1')
  expect(session.beats).toEqual([])
})

test('a last post that fails as the session ends takes nothing back', async () => {
  const session = await toldOf()
  const { $, box, beats, good, world } = session
  // The event is posted, and the page server hears nothing of it.
  Object.assign(world, { isRunnable: true, isHearing: false })
  await flush($, box)
  await settled()
  Object.assign(world, { isRunnable: false, isHearing: true })
  ended(session)
  good('t2')
  await flush($, box)
  await settled()
  expect(beats).toEqual([])
})

test('where a post outlasts /clear, what was told under the old id is taken back before the next beat, as of an id that has ended', async () => {
  const session = await toldOf()
  const { $, box, beats, world } = session
  const taking = deferred<void>()
  Object.assign(world, { isRunnable: true, taking: taking.promise })
  const posting = flush($, box)
  await settled()
  world.session = 's2'
  taking.resolve()
  await posting
  await settled()
  const host = 'claude-code'
  const takenBack = { session: 's1', host, ended: true }
  expect(beats).toEqual([takenBack])
  await beatOf(session, 's2')
  expect(beats).toEqual([takenBack, { session: 's2', host }])
})

test('a beat that outlasts /clear takes back what it told under the old id, and nothing told under the new one meanwhile', async () => {
  const session = await toldOf()
  const { $, beats, world } = session
  const answering = deferred<void>()
  const run = $.process.run
  Object.assign($.process, {
    run: async (argv: string[], init: { stdin: string }) => {
      const ran = await run(argv, init as never)
      if (init.stdin.includes('"s1"') && !init.stdin.includes('ended')) await answering.promise
      return ran
    },
  })
  const slow = beatOf(session, 's1')
  await settled()
  world.session = 's2'
  await beatOf(session, 's2')
  answering.resolve()
  await slow
  expect(beats.filter(({ session }) => session === 's2')).toMatchObject([{ unposted: { events: 1 } }])
  expect(beats.at(-1)).toEqual({ session: 's1', host: 'claude-code', ended: true })
})

test('what was told under an id that has ended is taken back by the post that leaves no event, then by each beat until the page server takes it, and by no other post', async () => {
  const session = await toldOf()
  const { $, box, beats, good, world } = session
  world.session = 's2'
  // The page server takes a beat of the session, and none of the id that has ended.
  const run = $.process.run
  const tried: string[] = []
  Object.assign($.process, {
    run: (argv: string[], init: { stdin: string }) => {
      const isOld = argv.includes('/api/heard') && init.stdin.includes('"s1"')
      if (isOld) tried.push(init.stdin)
      return isOld ? Promise.reject(new Error('refused')) : run(argv, init as never)
    },
  })
  world.isRunnable = true
  for (const turn of ['t2', 't3', 't4']) {
    good(turn)
    await flush($, box)
    await settled()
  }
  expect(tried).toHaveLength(1)
  await beatOf(session, 's2')
  await beatOf(session, 's2')
  expect(tried).toHaveLength(3)
  expect(beats).toHaveLength(2)
})

test('events that wait as the session goes on under a new id after /clear are told under that id, and once under the old one, as ended, as none', async ($, on) => {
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
  expect(beatsOf(SESSION)).toEqual([{ session: SESSION, host: 'claude-code', ended: true }])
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
  const [posted] = eventPosts(w)
  expect(posted!.events[0]).toMatchObject({ dropped: 57, droppedRequests: 40 })
  expect(w.state.beats.at(-1)).not.toHaveProperty('unposted')
})

test('a reason cut to 300 characters ends in no part of a character', () => {
  // Two units of UTF-16 each: a cut by units keeps the first half of one, which no JSON reader takes.
  const reason = reasonOf(`x${'📕'.repeat(400)}`)
  expect(reason).toBe(`x${'📕'.repeat(298)}…`)
  expect(reasonOf('📕'.repeat(300))).toBe('📕'.repeat(300))
})

test('a reason told is one line of at most 300 characters without its final period', () => {
  expect(reasonOf('\n  first line. \nsecond')).toBe('first line')
  expect(reasonOf('x'.repeat(400))).toHaveLength(300)
  expect(reasonOf(GUARDED)).toBe(GUARDED)
  expect(reasonOf('')).toBe('no reason was given')
})
