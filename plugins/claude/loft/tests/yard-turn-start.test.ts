// Yard Client turned on at the main agent's turn, where no session start turned it on: Claude Code
// Desktop may attach a session to a Claude Code it started earlier, and the mod's `session.start`
// then never reaches it, or reaches it before the session is attached, in another directory.

import { expect, test } from 'claude-code/testing'

import { SESSION, start, TREE, world, yardRuns } from './yard-world'

const TOOLS = ['yard_read', 'yard_write', 'yard_wait', 'yard_withdraw', 'yard_close', 'yard_published']
/** What `loft yard protocol` reports of a working tree that does not use Loft. */
const OUTSIDE = { usesLoft: false }
/** A directory of a repository that does not use Loft. */
const PLAIN = '/work/plain'

test("a session whose start never reached the mod has Yard's tools from the main agent's first turn, registered before the turn goes on", async ($, on) => {
  const w = world(on)
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.tools.map(tool => tool.name)).toEqual(TOOLS)
  expect(w.state.toolsAtTurn.t1).toEqual(TOOLS)
  expect(w.state.commands.map(command => command.name)).toEqual(['yard-pane'])
  expect(yardRuns(w)[0]).toBe('protocol --format json')
  expect(w.state.runs[0]!.cwd).toBe(TREE)
  expect(w.state.toasts).toEqual([])
})

test('a session whose start never reached the mod keeps its page server running from its first turn', async ($, on) => {
  const w = world(on, { serve: 'serving' })
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.advance(1)
  const serves = w.state.runs.filter(run => run.argv.includes('serve'))
  expect(serves).toHaveLength(1)
  expect(serves[0]!.argv).toEqual(['loft', 'yard', 'serve', '--session', SESSION, '--tree', TREE, '--port', '7411', '--format', 'json'])
  w.state.serverStops.resolve()
})

test("a session whose start the mod checked in a directory that does not use Loft has Yard's tools from the main agent's first turn in a directory that uses Loft", async ($, on) => {
  const w = world(on, { workingTree: OUTSIDE })
  w.state.cwd = PLAIN
  await start($, PLAIN)
  expect(w.state.tools).toEqual([])
  // The session is attached in a repository that uses Loft.
  w.state.cwd = TREE
  w.state.workingTree = { usesLoft: true, by: 'spec' }
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.toolsAtTurn.t1).toEqual(TOOLS)
  expect(w.state.runs.filter(run => run.argv.includes('protocol')).map(run => run.cwd)).toEqual([PLAIN, PLAIN, TREE])
  expect(w.state.toasts).toEqual([])
})

test('a turn in a session and directory that the mod has checked runs no loft command to check them again', async ($, on) => {
  const w = world(on, { workingTree: OUTSIDE })
  await start($)
  const checks = yardRuns(w)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  await w.clock.advance(15000)
  expect(yardRuns(w)).toEqual(checks)
  expect(w.state.tools).toEqual([])
})

test('a turn once Yard Client is on runs no loft command to check again', async ($, on) => {
  const w = world(on)
  await start($)
  const checks = yardRuns(w).filter(run => run.startsWith('protocol'))
  w.state.cwd = `${TREE}/src`
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  expect(yardRuns(w).filter(run => run.startsWith('protocol'))).toEqual(checks)
  expect(w.state.tools.map(tool => tool.name)).toEqual(TOOLS)
})

test("a subagent's turn checks nothing", async ($, on) => {
  const w = world(on)
  await $.turn.start({ text: 'look', turnId: 'a9-turn', agentId: 'a9' } as never)
  await w.clock.advance(5000)
  expect(w.state.runs).toEqual([])
  expect(w.state.tools).toEqual([])
})

test('the first turn after /clear checks again, since /clear starts another session, and shows no notice', async ($, on) => {
  const w = world(on, { workingTree: OUTSIDE })
  await start($)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.session.end({ reason: 'clear', sessionId: SESSION } as never)
  w.state.session = 'session-2'
  await $.turn.start({ text: 'again', turnId: 't2' })
  await $.turn.start({ text: 'more', turnId: 't3' })
  expect(yardRuns(w)).toEqual([
    'protocol --format json',
    `protocol --session ${SESSION} --format json`,
    'protocol --format json',
    'protocol --session session-2 --format json',
  ])
  expect(w.state.tools).toEqual([])
  expect(w.state.toasts).toEqual([])
})

test("a session whose start never reached the mod is told at its first turn why Yard Client is off, where its loft has no yard commands", async ($, on) => {
  const w = world(on, { protocol: 'none' })
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.tools).toEqual([])
  expect(w.state.toasts).toHaveLength(1)
  expect(w.state.toasts[0]).toMatch(/^Yard Client is off: the loft plugin .* which has no yard commands/)
})

test('the notice that Yard Client is off is shown once in a session, though a turn in another directory checks again', async ($, on) => {
  const w = world(on, { protocol: 'none' })
  await start($)
  expect(w.state.toasts).toHaveLength(1)
  w.state.cwd = '/work/other'
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  expect(w.state.runs.filter(run => run.argv.includes('protocol')).map(run => run.cwd)).toEqual([TREE, '/work/other'])
  expect(w.state.toasts).toHaveLength(1)
  expect(w.state.tools).toEqual([])
})
