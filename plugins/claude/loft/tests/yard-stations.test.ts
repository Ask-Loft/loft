import { expect, test } from 'claude-code/testing'

import { RETRY_MS } from '../hooks/adapter/stations'
import { start, TREE, world, yardRuns, type Engine, type World } from './yard-world'

/**
 * What `loft yard assembly brief` prints for the Assembly `assembly` standing at `station` in
 * `cycle`, to a session that recorded work in Yard Log before the cycle began where `workedEarlier`.
 */
function briefed(cycle: string, station = 'Specify', number = 1, assembly = 'asm-1', workedEarlier = false) {
  return {
    schema: 'loft-yard-assembly-brief/1',
    outcome: 'briefed',
    errors: [],
    tree: TREE,
    branch: 'feat/shelf',
    assembly: { key: assembly, short: 'abc123', name: 'Shelf sharing' },
    station: { id: station.toLowerCase(), title: station },
    cycle: { key: cycle, number },
    workedEarlier,
    text: `# ${station}, cycle ${number}, of the Assembly Shelf sharing (abc123)\n\nThe inputs of ${cycle}.`,
  }
}

/** The Assembly the session works on stands in `cycle`, at `station`. */
function standsIn(w: World, cycle: string, station = 'Specify', assembly = 'asm-1', workedEarlier = false) {
  w.state.answers.assembly = { doc: briefed(cycle, station, 1, assembly, workedEarlier) }
}

/** Ends a turn of the session, the main agent's answer unless `fields` say otherwise, and lets what it scheduled run. */
async function endTurn($: Engine, w: World, fields: Record<string, unknown> = {}) {
  await $.turn.complete({ turnId: 't1', answer: '', durationMs: 1, reason: 'answer', isAborted: false, ...fields } as never)
  await w.clock.advance(RETRY_MS * 40)
}

/** A session at work on the Assembly, its conversation at Intent in the cycle `c1`. */
async function atOrder($: Engine, on: Parameters<typeof world>[0]) {
  const w = world(on, { protocol: 6 })
  await start($)
  standsIn(w, 'c1', 'Intent')
  await endTurn($, w)
  return w
}

test("a main turn that leaves the Assembly in a new cycle compacts the conversation, then submits the station's brief", async ($, on) => {
  const w = await atOrder($, on)
  expect(w.state.compactions).toEqual([])
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toEqual([briefed('c2').text])
  expect(yardRuns(w).filter(run => run.startsWith('assembly brief'))[0]).toMatch(/^assembly brief --session session-1 /)
  // The brief's own turn ends in the cycle it started: nothing more happens.
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toHaveLength(1)
})

test('the mod compacts and never clears the conversation or loads another, so the terminal keeps it whole', async ($, on) => {
  const w = await atOrder($, on)
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.loads).toEqual([])
})

test("the compaction's instructions keep nothing of the work at earlier stations, since Yard Log keeps it", async ($, on) => {
  const w = await atOrder($, on)
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.compactions[0]).toMatch(/moves on to Specify, cycle 1/)
  expect(w.state.compactions[0]).toMatch(/Keep nothing of the work done at earlier stations: Yard Log keeps it/)
})

test('a gate that passes within a cycle starts no compaction', async ($, on) => {
  const w = await atOrder($, on)
  standsIn(w, 'c3', 'Build')
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  // The plan approved, the Assembly stays in the cycle Build started.
  await endTurn($, w)
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toHaveLength(1)
})

test("a subagent's turn, an interrupted turn and a turn that ended on an error start no compaction", async ($, on) => {
  const w = await atOrder($, on)
  standsIn(w, 'c2')
  await endTurn($, w, { agentId: 'a9' })
  await endTurn($, w, { reason: 'aborted', isAborted: true })
  await endTurn($, w, { reason: 'error' })
  expect(w.state.compactions).toEqual([])
  expect(w.state.prompts).toEqual([])
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
})

test('a conversation that has worked in no cycle of the Assembly takes the one it stands in, and starts no compaction', async ($, on) => {
  const w = world(on, { protocol: 6 })
  await start($)
  standsIn(w, 'c4', 'Build')
  await endTurn($, w)
  expect(w.state.compactions).toEqual([])
  // Another Assembly is taken as it stands too.
  standsIn(w, 'c9', 'QA', 'asm-2')
  await endTurn($, w)
  expect(w.state.compactions).toEqual([])
  standsIn(w, 'c10', 'Ship', 'asm-2')
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
})

test('a conversation that keeps no cycle yet and whose session worked before the cycle began compacts and submits the brief', async ($, on) => {
  // The whole of Intent ran in the session's first turn: the start, the answers and the gate.
  const w = world(on, { protocol: 6 })
  await start($)
  standsIn(w, 'c2', 'Specify', 'asm-1', true)
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toEqual([briefed('c2', 'Specify', 1, 'asm-1', true).text])
  // The brief's own turn ends in the cycle it started: nothing more happens.
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
})

test('the cycle the conversation last worked in is written to come back with the conversation', async ($, on) => {
  const w = world(on, { protocol: 6 })
  const kept: { key: unknown; lasts: unknown }[] = []
  on('state.set', ($$, e, next) => {
    const set = e as unknown as { key?: unknown; ref?: { key?: unknown }; lasts?: unknown }
    kept.push({ key: set.ref?.key ?? set.key, lasts: set.lasts })
    return next(e)
  })
  await start($)
  standsIn(w, 'c1', 'Intent')
  await endTurn($, w)
  expect(kept.filter(each => each.key === 'yardStation')).toEqual([{ key: 'yardStation', lasts: 'transcript' }])
})

test('a compaction refused while the turn still runs is tried again, and the brief follows it', async ($, on) => {
  const w = await atOrder($, on)
  w.state.compactRefusals = 3
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toEqual([briefed('c2').text])
})

test('in a session a person is at, a compaction refused every time submits no brief', async ($, on) => {
  const w = await atOrder($, on)
  w.state.compactRefusals = Infinity
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.compactions).toEqual([])
  expect(w.state.prompts).toEqual([])
})

test('in a session a program drives, which cannot compact, the brief is submitted without compacting', async ($, on) => {
  const w = world(on, { protocol: 6 })
  await start($, TREE, false)
  standsIn(w, 'c1', 'Intent')
  await endTurn($, w)
  w.state.compactRefusals = Infinity
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.compactions).toEqual([])
  expect(w.state.prompts).toEqual([briefed('c2').text])
  // The brief's own turn ends in the cycle it started: nothing more happens.
  await endTurn($, w)
  expect(w.state.prompts).toHaveLength(1)
})

test('in a session a program drives, a compaction a hook vetoes still submits no brief', async ($, on) => {
  const w = world(on, { protocol: 6 })
  await start($, TREE, false)
  standsIn(w, 'c1', 'Intent')
  await endTurn($, w)
  w.state.compactVetoed = true
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toEqual([])
})

test('a vetoed compaction submits no brief, and the next turn end tries again', async ($, on) => {
  const w = await atOrder($, on)
  w.state.compactVetoed = true
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toEqual([])
  w.state.compactVetoed = false
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(2)
  expect(w.state.prompts).toEqual([briefed('c2').text])
})

test("a turn that ends while the mod waits to compact for a cycle starts no second compaction for it, so the station's brief is submitted once", async ($, on) => {
  const w = await atOrder($, on)
  const turnEnds = () => $.turn.complete({ turnId: 't1', answer: '', durationMs: 1, reason: 'answer', isAborted: false } as never)
  // Two turns end before the clock moves on: the first compaction is still to come.
  w.state.compactRefusals = 3
  standsIn(w, 'c2')
  await turnEnds()
  await turnEnds()
  await w.clock.advance(RETRY_MS * 40)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toEqual([briefed('c2').text])
  // A cycle begun meanwhile takes the place of the one waited for, whose brief is never submitted.
  w.state.compactRefusals = 3
  standsIn(w, 'c3', 'Build')
  await turnEnds()
  standsIn(w, 'c4', 'QA')
  await turnEnds()
  await w.clock.advance(RETRY_MS * 40)
  expect(w.state.compactions).toHaveLength(2)
  expect(w.state.prompts).toEqual([briefed('c2').text, briefed('c4', 'QA').text])
})

test('after a compaction refused every time, the next turn end tries again', async ($, on) => {
  const w = await atOrder($, on)
  w.state.compactRefusals = Infinity
  standsIn(w, 'c2')
  await endTurn($, w)
  expect(w.state.prompts).toEqual([])
  w.state.compactRefusals = 0
  await endTurn($, w)
  expect(w.state.compactions).toHaveLength(1)
  expect(w.state.prompts).toEqual([briefed('c2').text])
})

test('a branch with no Assembly to brief leaves the conversation as it is', async ($, on) => {
  const w = world(on, { protocol: 6 })
  await start($)
  w.state.answers.assembly = { doc: { schema: 'loft-yard-assembly-brief/1', outcome: 'none', errors: [], tree: TREE, branch: 'main', note: 'The branch has no Yard Log, so no brief' } }
  await endTurn($, w)
  await endTurn($, w)
  expect(w.state.compactions).toEqual([])
  expect(w.state.prompts).toEqual([])
})
