import { expect, test } from 'claude-code/testing'

import { timeOf } from '../hooks/adapter/outbox'
import { deferred, readDoc, SESSION, stage, start, world, yardRuns, type Engine, type World } from './yard-world'

const FLUSH = 'flush --format json'
const flushes = (w: World) => yardRuns(w).filter(run => run === FLUSH).length
const questions = [{ question: 'Proceed?', header: 'Next', multiSelect: false, options: [{ label: 'Yes', description: '' }, { label: 'No', description: '' }] }]
const note = { batch: [{ id: 'n1', kind: 'note', stage: 'shape', markdown: 'x' }] }

/** A world whose `loft` speaks protocol 7, where Yard Log has the main agent's active stage. */
function flushing(on: Parameters<typeof world>[0]) {
  const w = world(on, { protocol: 7 })
  w.state.read = readDoc({ stages: [stage('shape', 'active', { session: SESSION })] })
  return w
}

/** The flush answers as `loft yard flush` does with `outcome`, counting `remaining` entries and `later` put off, and keeps away until `notBefore`. */
function answering(w: World, outcome: string, remaining = 0, notBefore: string | null = null, later = 0) {
  w.state.answers.flush = { doc: { schema: 'loft-yard-flush/1', outcome, sent: 0, remaining, later, skipped: 0, dead: 0, notBefore, errors: [] }, exitCode: outcome === 'failed' ? 1 : 0 }
}

test("the session's first beat runs loft yard flush", async ($, on) => {
  const w = flushing(on)
  await start($)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
})

test('after a write through Yard\'s tools the mod runs loft yard flush, and the call does not wait for it', async ($, on) => {
  const w = flushing(on)
  answering(w, 'empty')
  await start($)
  await w.clock.settle()
  const held = deferred<void>()
  w.state.flushing = held.promise
  const result = await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
  expect(result.result).toBeDefined()
  expect(yardRuns(w).at(-1)).toBe(FLUSH)
  expect(flushes(w)).toBe(2)
  held.resolve()
  await w.clock.settle()
})

test('after a write mirrored from a task, a question or a plan the mod runs loft yard flush, and the native call does not wait for it', async ($, on) => {
  const w = flushing(on)
  answering(w, 'empty')
  w.state.terminal.TaskCreate = () => ({ result: { task: { id: '3' } }, text: 'created' })
  w.state.terminal.AskUserQuestion = () => ({ result: { questions, answers: { 'Proceed?': 'Yes' } } })
  w.state.terminal.ExitPlanMode = () => ({ result: {} })
  await start($)
  await w.clock.settle()
  for (const call of [
    { tool: 'TaskCreate', subject: 'Task', description: '' },
    { tool: 'AskUserQuestion', questions },
    { tool: 'ExitPlanMode', plan: '# Plan' },
  ]) {
    const held = deferred<void>()
    w.state.flushing = held.promise
    const before = flushes(w)
    const ran = await $.tool.call(call as never)
    await w.clock.settle()
    expect(ran.deny).toBeUndefined()
    expect(flushes(w)).toBe(before + 1)
    held.resolve()
    await w.clock.settle()
  }
})

/** Whether a beat after a first flush that ended `outcome`, counting `remaining`, runs another. */
async function beatsAgain($: Engine, w: World, outcome: string, remaining = 0) {
  answering(w, outcome, remaining)
  await start($)
  await w.clock.settle()
  const before = flushes(w)
  await w.clock.advance(5000)
  await w.clock.settle()
  return flushes(w) > before
}

test('a beat runs loft yard flush where the last one ended failed', async ($, on) => {
  expect(await beatsAgain($, flushing(on), 'failed')).toBe(true)
})

test('a beat runs loft yard flush where the last one ended busy', async ($, on) => {
  expect(await beatsAgain($, flushing(on), 'busy')).toBe(true)
})

test('a beat runs loft yard flush where the last one ended paused', async ($, on) => {
  expect(await beatsAgain($, flushing(on), 'paused')).toBe(true)
})

test('a beat runs loft yard flush where the last one counted entries remaining', async ($, on) => {
  expect(await beatsAgain($, flushing(on), 'sent', 2)).toBe(true)
})

test('a beat runs no flush where the last one ended sent with no entry remaining and none later', async ($, on) => {
  expect(await beatsAgain($, flushing(on), 'sent')).toBe(false)
})

test('a beat runs no flush where the last one ended empty with no entry remaining and none later', async ($, on) => {
  expect(await beatsAgain($, flushing(on), 'empty')).toBe(false)
})

test('no beat runs a flush once one has ended off, until the flush of a write ends otherwise', async ($, on) => {
  const w = flushing(on)
  answering(w, 'off')
  await start($)
  await w.clock.settle()
  await w.clock.advance(15000)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
  answering(w, 'failed')
  await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
  await w.clock.settle()
  expect(flushes(w)).toBe(2)
  await w.clock.advance(5000)
  await w.clock.settle()
  expect(flushes(w)).toBe(3)
})

/** An hour after any time a test here comes to, as a flush gives a `notBefore`. */
const LATER = timeOf(Date.UTC(2026, 9, 22, 10, 30, 0))

test('a write runs loft yard flush whatever outcome and notBefore the last flush gave', async ($, on) => {
  const w = flushing(on)
  await start($)
  await w.clock.settle()
  for (const outcome of ['off', 'failed', 'busy', 'paused', 'sent', 'empty']) {
    for (const notBefore of [null, LATER]) {
      answering(w, outcome, 0, notBefore)
      const before = flushes(w)
      // The first write's flush ends so, and the second is made after it.
      for (const count of [1, 2]) {
        await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
        await w.clock.settle()
        expect(flushes(w)).toBe(before + count)
      }
    }
  }
})

test('the mod starts no flush while one it started runs, and one write made meanwhile is followed by one more flush', async ($, on) => {
  const w = flushing(on)
  answering(w, 'empty')
  const held = deferred<void>()
  w.state.flushing = held.promise
  await start($)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
  await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
  await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
  await w.clock.advance(5000)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
  w.state.flushing = Promise.resolve()
  held.resolve()
  await w.clock.settle()
  expect(flushes(w)).toBe(2)
})

test('a write made while a flush runs is followed by one more even where that flush ends off or gives a notBefore', async ($, on) => {
  const w = flushing(on)
  await start($)
  await w.clock.settle()
  for (const [outcome, notBefore] of [['off', null], ['paused', LATER]] as const) {
    answering(w, outcome, 0, notBefore)
    const held = deferred<void>()
    w.state.flushing = held.promise
    const before = flushes(w)
    await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
    await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
    expect(flushes(w)).toBe(before + 1)
    w.state.flushing = Promise.resolve()
    held.resolve()
    await w.clock.settle()
    expect(flushes(w)).toBe(before + 2)
  }
})

test('a beat that finds a flush still running is followed by no more of them', async ($, on) => {
  const w = flushing(on)
  answering(w, 'failed')
  await start($)
  await w.clock.settle()
  answering(w, 'sent')
  const held = deferred<void>()
  w.state.flushing = held.promise
  await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
  await w.clock.advance(5000)
  await w.clock.settle()
  w.state.flushing = Promise.resolve()
  held.resolve()
  await w.clock.settle()
  expect(flushes(w)).toBe(2)
})

test('the mod has Claude Code stop a flush it started that still runs 6 minutes later', async ($, on) => {
  const w = flushing(on)
  await start($)
  await w.clock.settle()
  const run = w.state.runs.find(each => each.argv.includes('flush'))!
  expect(run.timeoutMs).toBe(6 * 60_000)
})

test('the mod runs loft yard flush only where the loft it runs speaks protocol 7 or a later one', async ($, on) => {
  const w = world(on, { protocol: 6 })
  w.state.read = readDoc({ stages: [stage('shape', 'active', { session: SESSION })] })
  await start($)
  await $.tool.call({ tool: 'mcp__loft__yard_write', ...note } as never)
  await w.clock.advance(15000)
  await w.clock.settle()
  expect(flushes(w)).toBe(0)
})

test('a flush the mod starts runs as every loft command does, adding only the quiet variables to the session\'s environment', async ($, on) => {
  const w = flushing(on)
  await start($)
  await w.clock.settle()
  const run = w.state.runs.find(each => each.argv.includes('flush'))!
  expect(run.env).toEqual({ LOFT_TELEMETRY: 'off', LOFT_UPDATE_CHECK: 'off' })
  expect(run.argv).not.toContain('--port')
})

test('no beat runs loft yard flush before the notBefore the last flush gave, and the first beat after it runs one', async ($, on) => {
  const w = flushing(on)
  answering(w, 'failed', 0, timeOf(Date.UTC(2026, 9, 22, 9, 31, 0)))
  await start($)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
  await w.clock.advance(5000)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
  answering(w, 'sent')
  await w.clock.advance(60_000)
  await w.clock.settle()
  expect(flushes(w)).toBe(2)
})

const HOUR = 60 * 60_000

/** Checks that after a flush that ended `outcome` with only versions put off, the first beat an hour later runs one, and none before. */
async function flushesAnHourLater($: Engine, w: World, outcome: string) {
  answering(w, outcome, 0, null, 2)
  await start($)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
  await w.clock.advance(HOUR - 5000)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
  await w.clock.advance(10_000)
  await w.clock.settle()
  expect(flushes(w)).toBe(2)
  // That flush put them off again, for another hour.
  await w.clock.advance(HOUR - 15_000)
  await w.clock.settle()
  expect(flushes(w)).toBe(2)
}

test('the first beat an hour after a flush that ended sent with only versions put off runs one, and no beat before that does', async ($, on) => {
  await flushesAnHourLater($, flushing(on), 'sent')
})

test('the first beat an hour after a flush that ended empty with only versions put off runs one, and no beat before that does', async ($, on) => {
  await flushesAnHourLater($, flushing(on), 'empty')
})

test('a beat runs loft yard flush at once where the last one counted entries remaining beside those put off', async ($, on) => {
  const w = flushing(on)
  answering(w, 'sent', 1, null, 2)
  await start($)
  await w.clock.settle()
  await w.clock.advance(5000)
  await w.clock.settle()
  expect(flushes(w)).toBe(2)
})

test('the hour counts from the end of the flush that left versions put off, not from its start', async ($, on) => {
  const w = flushing(on)
  answering(w, 'sent', 0, null, 1)
  const held = deferred<void>()
  w.state.flushing = held.promise
  await start($)
  await w.clock.advance(60_000)
  w.state.flushing = Promise.resolve()
  held.resolve()
  await w.clock.settle()
  await w.clock.advance(HOUR - 5000)
  await w.clock.settle()
  expect(flushes(w)).toBe(1)
  await w.clock.advance(10_000)
  await w.clock.settle()
  expect(flushes(w)).toBe(2)
})
