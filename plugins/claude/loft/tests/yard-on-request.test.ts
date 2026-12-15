import { expect, test } from 'claude-code/testing'

import { SESSION, spawn, start, TREE, world, yardRuns, type Engine, type World } from './yard-world'

/** What `loft yard protocol` reports where `loft.yard` is `request` and the session has not asked. */
const WAITING = { usesLoft: true, by: 'spec', onRequest: true } as const
/** What it reports for a session that asked. */
const ASKED = { usesLoft: true, by: 'spec' }

const TOOLS = ['yard_read', 'yard_write', 'yard_wait', 'yard_withdraw', 'yard_close', 'yard_published']
/** The check that names the session, as `yardRuns` gives it. */
const CHECK = `protocol --session ${SESSION} --format json`
/** The checks of a session's start: the directory's, then the session's. */
const AT_START = ['protocol --format json', CHECK]

const toolsOf = (w: World) => w.state.tools.map(tool => tool.name)

/** One model request of the turn `turnId`, whose tool calls `toolUses` the engine then runs. */
async function step($: Engine, turnId: string) {
  for await (const _ of $.turn.step({ turnId, index: 0, model: 'claude-test-1', messageCount: 1 } as never)) void _
}

test('while Yard Client waits, a session is as it would be without Yard: no tool, no command, no page server, no event and no notice', { options: { yardListen: 'machine.example.ts.net' } }, async ($, on) => {
  const w = world(on, { workingTree: WAITING, serve: 'serving', protocol: 5 })
  w.state.answersBeat = true
  w.state.terminal.TaskCreate = () => ({ result: { task: { id: '3' } }, text: 'ok' })
  on('turn.step', async function* ($, e) {
    return { turnId: e.turnId, index: e.index, answer: 'done', toolUses: [], stopReason: 'end_turn', usage: { input_tokens: 10, output_tokens: 5, cache_read_input_tokens: 100, cache_creation_input_tokens: 20, model: 'claude-test-1' } } as never
  })
  await start($)
  await $.turn.start({ text: 'Fix the shelf.', turnId: 't1' })
  await step($, 't1')
  await $.tool.call({ tool: 'Edit', file_path: `${TREE}/spec/a.yaml`, old_string: 'a', new_string: 'b', tool_use_id: 'u1' } as never)
  await $.tool.call({ tool: 'TaskCreate', subject: 'Task', description: '' } as never)
  await $.tool.call({ tool: 'ExitPlanMode', plan: '# P', planFilePath: '/p/plan.md' } as never)
  await $.command.run({ command: 'yard-pane', args: '' } as never)
  await $.turn.complete({ turnId: 't1', answer: '', durationMs: 1, reason: 'answer', isAborted: false } as never)
  await w.clock.advance(60000)
  expect(toolsOf(w)).toEqual([])
  expect(w.state.commands).toEqual([])
  expect(w.state.panes).toEqual([])
  expect(w.state.posts).toEqual([])
  expect(w.state.heard).toEqual([])
  expect(w.state.toasts).toEqual([])
  expect(w.state.calls.map(call => call.tool)).toEqual(['Edit', 'TaskCreate', 'ExitPlanMode'])
  expect(yardRuns(w)).toEqual([...AT_START, CHECK])
})

test("at the start of the turn of the prompt that asked, Yard's tools are registered before the turn's first model request", async ($, on) => {
  const w = world(on, { workingTree: WAITING })
  w.state.answersBeat = true
  let offered: string[] = []
  on('turn.step', async function* ($, e) {
    offered = toolsOf(w)
    return { turnId: e.turnId, index: e.index, answer: 'done', toolUses: [], stopReason: 'end_turn' } as never
  })
  await start($)
  await $.turn.start({ text: 'Fix the shelf.', turnId: 't1' })
  expect(toolsOf(w)).toEqual([])
  // The command hook heard the next prompt open with `/loft:yard`, and recorded that it asks.
  w.state.sessionTree = ASKED
  await $.turn.start({ text: '/loft:yard', turnId: 't2' })
  await step($, 't2')
  expect(offered).toEqual(TOOLS)
  expect(w.state.commands.map(command => command.name)).toEqual(['yard-pane'])
  await w.clock.advance(5000)
  expect(w.state.posts.flatMap(post => post.events).map(event => [event.kind, event.turn])).toContainEqual(['turn.start', 't2'])
  expect(w.state.heard).toContain(SESSION)
  expect(w.state.toasts).toEqual([])
})

test("after the Skill call that asked, Yard's tools are registered before the turn's next model request", async ($, on) => {
  const w = world(on, { workingTree: WAITING, protocol: 5 })
  let during: string[] | undefined
  w.state.terminal.Skill = () => {
    during = toolsOf(w)
    // The command hook hears the call before the skill loads.
    w.state.sessionTree = ASKED
    return { result: {}, text: 'ok' }
  }
  await start($)
  await $.turn.start({ text: 'Start an Assembly for the shelf.', turnId: 't1' })
  const loaded = await $.tool.call({ tool: 'Skill', skill: 'loft:assembly' } as never)
  expect(loaded.text).toBe('ok')
  expect(during).toEqual([])
  expect(toolsOf(w)).toEqual([...TOOLS, 'yard_assembly'])
})

test('while Yard Client waits, each turn of the main agent and each Skill call is checked with one run that names the session', async ($, on) => {
  const w = world(on, { workingTree: WAITING })
  await start($)
  await $.turn.start({ text: 'one', turnId: 't1' })
  expect(yardRuns(w)).toEqual([...AT_START, CHECK])
  await $.tool.call({ tool: 'Skill', skill: 'code-review' } as never)
  expect(yardRuns(w)).toEqual([...AT_START, CHECK, CHECK])
  await $.tool.call({ tool: 'Bash', command: 'ls', tool_use_id: 'u1' } as never)
  await spawn($, w, 'a9', 'Explore')
  await $.turn.start({ text: 'look', turnId: 'a9-turn', agentId: 'a9' } as never)
  expect(yardRuns(w)).toEqual([...AT_START, CHECK, CHECK])
  expect(toolsOf(w)).toEqual([])
})

test('once the session asked, the mod turns Yard Client on once and checks no more', async ($, on) => {
  const w = world(on, { workingTree: WAITING })
  await start($)
  w.state.sessionTree = ASKED
  // Two skills loaded at once are checked at once.
  await Promise.all(['loft:assembly', 'loft:loft-spec'].map(skill => $.tool.call({ tool: 'Skill', skill } as never)))
  expect(toolsOf(w)).toEqual(TOOLS)
  expect(w.state.commands).toHaveLength(1)
  const checks = () => yardRuns(w).filter(run => run.startsWith('protocol')).length
  const before = checks()
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.tool.call({ tool: 'Skill', skill: 'code-review' } as never)
  expect(checks()).toBe(before)
})

test('a session that asked before is served from its start, whatever its directory reports', async ($, on) => {
  const w = world(on, { workingTree: WAITING, sessionTree: ASKED })
  await start($)
  expect(toolsOf(w)).toEqual(TOOLS)
  expect(yardRuns(w).slice(0, 2)).toEqual(AT_START)
})

test('a session that asks after /clear ended one that waited continues no session', async ($, on) => {
  const w = world(on, { workingTree: WAITING })
  await start($)
  await $.session.end({ reason: 'clear', sessionId: SESSION } as never)
  w.state.session = 'session-2'
  w.state.sessionTree = ASKED
  await $.turn.start({ text: '/loft:yard', turnId: 't1' })
  await $.tool.call({ tool: 'mcp__loft__yard_read' })
  expect(toolsOf(w)).toEqual(TOOLS)
  expect(yardRuns(w)).toContain('protocol --session session-2 --format json')
  expect(yardRuns(w).filter(run => run.startsWith('continue'))).toEqual([])
})

test('a check of a session that fails leaves Yard Client waiting, and the next one is asked again', async ($, on) => {
  const w = world(on, { workingTree: WAITING })
  await start($)
  w.state.answers.protocol = { exitCode: 1, doc: { outcome: 'error', errors: [] } }
  await $.turn.start({ text: '/loft:yard', turnId: 't1' })
  expect(toolsOf(w)).toEqual([])
  delete w.state.answers.protocol
  w.state.sessionTree = ASKED
  await $.turn.start({ text: 'go on', turnId: 't2' })
  expect(toolsOf(w)).toEqual(TOOLS)
})

test('in a working tree that does not use Loft, no turn and no Skill call runs loft yard protocol', async ($, on) => {
  const w = world(on, { workingTree: { usesLoft: false } })
  await start($)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.tool.call({ tool: 'Skill', skill: 'code-review' } as never)
  expect(yardRuns(w)).toEqual(AT_START)
})
