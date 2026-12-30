// Yard Client turned on at the main agent's turn, where no session start turned it on: Claude Code
// Desktop may attach a session to a Claude Code it started earlier, and the mod's `session.start`
// then never reaches it, or reaches it before the session is attached, in another directory. Where
// it is on, the session's first turn registers again the tools Claude Code no longer lists.

import { expect, test } from 'claude-code/testing'

import { OUTSIDE, PLAIN, SESSION, start, subOf, TOOLS, TREE, world, yardRuns, type World } from '../yard-world'

/** The directories `loft yard protocol` ran in, in order. */
const checkedIn = (w: World) => w.state.runs.filter(run => subOf(run.argv) === 'protocol').map(run => run.cwd)

test("a session whose start never reached the mod has Yard's tools registered before the main agent's first turn goes on", async ($, on) => {
  const w = world(on)
  await $.turn.start({ text: 'go', turnId: 't1' })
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

test("a session whose start the mod checked in a project directory that does not use Loft has Yard's tools registered at the main agent's first turn in a project directory that uses Loft", async ($, on) => {
  const w = world(on, { workingTree: OUTSIDE })
  w.state.cwd = PLAIN
  await start($, PLAIN)
  expect(w.state.tools).toEqual([])
  // The session is attached in a repository that uses Loft.
  w.state.cwd = TREE
  w.state.workingTree = { usesLoft: true, by: 'spec' }
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.toolsAtTurn.t1).toEqual(TOOLS)
  expect(checkedIn(w)).toEqual([PLAIN, PLAIN, TREE])
  expect(w.state.toasts).toEqual([])
})

test('a turn in a session and project directory that the mod has checked runs no loft command to check them again', async ($, on) => {
  const w = world(on, { workingTree: OUTSIDE })
  await start($)
  const checks = yardRuns(w)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  await w.clock.advance(15000)
  expect(yardRuns(w)).toEqual(checks)
  expect(w.state.tools).toEqual([])
})

test('a turn after a shell cd into another directory runs no loft command to check it', async ($, on) => {
  const w = world(on, { workingTree: OUTSIDE })
  w.state.cwd = PLAIN
  await start($, PLAIN)
  // A shell `cd` moves the session's directory and leaves its project directory where it was.
  w.state.root = PLAIN
  w.state.cwd = `${PLAIN}/src`
  await $.turn.start({ text: 'go', turnId: 't1' })
  w.state.cwd = '/work/elsewhere'
  await $.turn.start({ text: 'again', turnId: 't2' })
  expect(checkedIn(w)).toEqual([PLAIN, PLAIN])
  expect(w.state.tools).toEqual([])
})

test('a turn that starts while a check of another session or project directory is under way checks its own once that check leaves Yard Client off', async ($, on) => {
  const w = world(on, { workingTree: OUTSIDE })
  // The session's start is checked in a directory of its own while the turn starts in the tree.
  const started = $.session.start({ cwd: PLAIN, surface: 'terminal', isInteractive: true })
  const turned = $.turn.start({ text: 'go', turnId: 't1' })
  await started
  await turned
  expect(checkedIn(w)).toEqual([PLAIN, PLAIN, TREE, TREE])
})

test("a check that fails partway runs again whole at the main agent's next turn", async ($, on) => {
  const w = world(on)
  w.state.refused.add('yard_read')
  await start($)
  expect(w.state.commands).toEqual([])
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect([...w.state.toolsAtTurn.t1!].sort()).toEqual([...TOOLS].sort())
  expect(w.state.commands.map(command => command.name)).toEqual(['yard-pane'])
  const beats = w.state.beats.length
  await w.clock.advance(15000)
  expect(w.state.beats.length).toBeGreaterThan(beats)
  expect(checkedIn(w)).toEqual([TREE, TREE])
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

test("a session whose tools Claude Code no longer lists at the main agent's first turn has them registered again", async ($, on) => {
  const w = world(on)
  await start($)
  // An attach that dropped one of the tools the mod registered at the session's start.
  w.state.tools = w.state.tools.filter(tool => tool.name !== 'yard_wait')
  const registered = w.state.registrations.length
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.registrations.slice(registered)).toEqual(['yard_wait'])
  expect([...w.state.toolsAtTurn.t1!].sort()).toEqual([...TOOLS].sort())
})

/** The registered tools that take `field`, by their names. */
const taking = (w: World, field: string) =>
  w.state.tools.filter(tool => field in (tool.inputSchema as { properties: object }).properties).map(tool => tool.name)

test('under protocol 6 the tools are registered, and registered again where Claude Code dropped them, without the optional branch and parent', async ($, on) => {
  const w = world(on, { protocol: 6 })
  await start($)
  const registered = w.state.tools
  expect(taking(w, 'tree')).toEqual([...TOOLS, 'yard_assembly'])
  expect(taking(w, 'branch')).toEqual(['yard_published'])
  expect(taking(w, 'parent')).toEqual([])
  // An attach that dropped every tool the mod registered at the session's start.
  w.state.tools = []
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.tools).toEqual(registered)
  const answered = await $.tool.call({ tool: 'mcp__loft__yard_close', branch: 'feat/shelf' } as never)
  expect((answered as { deny?: string }).deny).toBe('`yard_close` takes no field `branch`.')
  expect(yardRuns(w).filter(run => run.startsWith('close'))).toEqual([])
})

test('under protocol 7 the tools are registered, and registered again where Claude Code dropped them, with the optional branch and parent', async ($, on) => {
  const w = world(on, { protocol: 7 })
  await start($)
  const registered = w.state.tools
  expect(taking(w, 'branch')).toEqual([...TOOLS, 'yard_assembly'])
  expect(taking(w, 'parent')).toEqual(['yard_write'])
  w.state.tools = []
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.tools).toEqual(registered)
})

test("a session whose tools Claude Code lists at the main agent's first turn has none registered again", async ($, on) => {
  const w = world(on)
  await start($)
  const registered = w.state.registrations.length
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.lists).toBe(1)
  expect(w.state.registrations).toHaveLength(registered)
})

test("a turn that waits for another check which turns Yard Client on registers again the tools Claude Code then does not list", async ($, on) => {
  const w = world(on)
  // The session is attached, and one of the tools dropped, while the start's check is under way.
  w.state.onCommand = () => {
    w.state.tools = w.state.tools.filter(tool => tool.name !== 'yard_wait')
  }
  const started = start($)
  const turned = $.turn.start({ text: 'go', turnId: 't1' })
  await started
  await turned
  expect([...w.state.toolsAtTurn.t1!].sort()).toEqual([...TOOLS].sort())
  expect(checkedIn(w)).toEqual([TREE])
})

test("a later turn in the session reads no list of Claude Code's tools", async ($, on) => {
  const w = world(on)
  await start($)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  await $.turn.start({ text: 'more', turnId: 't3' })
  expect(w.state.lists).toBe(1)
})

test("a later turn in a session whose first turn turned Yard Client on reads no list of Claude Code's tools", async ($, on) => {
  const w = world(on)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  expect(w.state.lists).toBe(0)
})

test('a registration that fails is tried again at the main agent\'s next turn', async ($, on) => {
  const w = world(on)
  await start($)
  // An attach that dropped one of the tools, whose first registration again Claude Code refuses.
  w.state.tools = w.state.tools.filter(tool => tool.name !== 'yard_wait')
  w.state.refused.add('yard_wait')
  await $.turn.start({ text: 'go', turnId: 't1' })
  expect(w.state.toolsAtTurn.t1).not.toContain('yard_wait')
  await $.turn.start({ text: 'again', turnId: 't2' })
  expect(w.state.toolsAtTurn.t2).toContain('yard_wait')
  await $.turn.start({ text: 'more', turnId: 't3' })
  expect(w.state.lists).toBe(2)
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

test('the notice that Yard Client is off is shown once in a session, though a turn in another project directory checks again', async ($, on) => {
  const w = world(on, { protocol: 'none' })
  await start($)
  expect(w.state.toasts).toHaveLength(1)
  w.state.cwd = '/work/other'
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  expect(checkedIn(w)).toEqual([TREE, '/work/other'])
  expect(w.state.toasts).toHaveLength(1)
  expect(w.state.tools).toEqual([])
})

test('the session that /clear starts is told again why Yard Client is off, at the main agent\'s first turn', async ($, on) => {
  const w = world(on, { protocol: 'none' })
  await start($)
  await $.session.end({ reason: 'clear', sessionId: SESSION } as never)
  w.state.session = 'session-2'
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  expect(w.state.toasts).toHaveLength(2)
})
