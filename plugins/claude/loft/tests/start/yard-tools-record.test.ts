// The Yard home's record that the mod registered Yard's tools in a session, which `loft yard doctor
// --session` reads to tell whether the session sees them: the mod asks for it once a session, through
// `loft yard claude hook --registered`, and never where it registers no tool.

import { expect, test } from 'claude-code/testing'

import { SESSION, start, TOOLS, TREE, world, type World } from '../yard-world'

/** Each run that asks the Yard home to record a registration, by what it gives. */
const recorded = (w: World) =>
  w.state.runs.filter(run => run.argv.includes('--registered')).map(run => ({ argv: run.argv, cwd: run.cwd, given: JSON.parse(run.stdin ?? '{}') as unknown }))

const NAMES = TOOLS.map(name => `mcp__loft__${name}`)

test("once Yard Client is on, the mod has the Yard home record once that it registered Yard's tools in the session, naming the session and the tools", async ($, on) => {
  const w = world(on)
  await start($)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await $.turn.start({ text: 'again', turnId: 't2' })
  await w.clock.advance(1)
  const runs = recorded(w)
  expect(runs).toHaveLength(1)
  expect(runs[0]!.argv).toEqual(['loft', 'yard', 'claude', 'hook', '--registered', '--format', 'json'])
  expect(runs[0]!.cwd).toBe(TREE)
  expect(runs[0]!.given).toEqual({ session: SESSION, tools: NAMES })
})

test('a session that a /clear starts has its own registration recorded at its first turn, after the session it continues', async ($, on) => {
  const w = world(on)
  await start($)
  await $.session.end({ reason: 'clear', sessionId: SESSION } as never)
  w.state.session = 'session-2'
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.advance(1)
  expect(recorded(w).map(run => run.given)).toEqual([
    { session: SESSION, tools: NAMES },
    { session: 'session-2', tools: NAMES },
  ])
  const words = w.state.runs.map(run => run.argv.join(' '))
  const continues = words.findIndex(line => line.includes('yard continue'))
  const second = words.findLastIndex(line => line.includes('--registered'))
  expect(continues).toBeGreaterThan(-1)
  expect(continues).toBeLessThan(second)
})

test('a session in which the protocol check fails, and the mod registers no tool, records nothing', async ($, on) => {
  const w = world(on, { protocol: 'none' })
  await start($)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.advance(1)
  expect(w.state.tools).toEqual([])
  expect(recorded(w)).toEqual([])
})

test('a loft that keeps no such record refuses it, and Yard Client stays on', async ($, on) => {
  const w = world(on)
  w.state.answers.claude = { doc: { outcome: 'error', errors: [{ kind: 'usage', message: "unexpected argument '--registered'", sites: [] }] }, exitCode: 2 }
  await start($)
  await w.clock.advance(1)
  expect(recorded(w)).toHaveLength(1)
  expect(w.state.tools.map(tool => tool.name)).toEqual(TOOLS)
  expect(w.state.toasts).toEqual([])
})
