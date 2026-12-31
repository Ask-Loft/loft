import { expect, test } from 'claude-code/testing'

import { closesLog } from '../../hooks/adapter/events/closing'
import { deferred, start, subOf, world, type Engine, type World } from '../yard-world'

type Call = Record<string, unknown> & { tool: string }

const MERGED = { action: 'pr', url: 'https://forge.example/pull/7', number: 7, state: 'merged', mergeCommit: 'abc1234' }

/** A model's response, whose request counts once it ends. */
const RESPONSE = {
  turnId: 't1',
  index: 0,
  answer: 'done',
  toolUses: [],
  stopReason: 'tool_use',
  usage: { model: 'claude-test-1', input_tokens: 10, output_tokens: 5, cache_read_input_tokens: 0, cache_creation_input_tokens: 0 },
}

/** The calls that close the Yard Log of the agent that makes them, by each way there is. */
const CLOSING: Call[] = [
  { tool: 'mcp__loft__yard_close' },
  { tool: 'mcp__loft__yard_close', drop: 'No longer wanted.' },
  { tool: 'mcp__loft__yard_assembly', action: 'ship' },
  { tool: 'mcp__loft__yard_assembly', ...MERGED },
  { tool: 'mcp__loft__yard_assembly', ...MERGED, state: 'MERGED' },
  { tool: 'Bash', command: 'loft yard close --session s1' },
  { tool: 'Bash', command: 'cd ../shelf && LOFT_TELEMETRY=off target/release/loft yard close --drop "No longer wanted."' },
  { tool: 'Bash', command: 'L=/opt/loft/bin/loft; $L yard assembly ship --session s1' },
  { tool: 'Bash', command: 'loft yard assembly pr --url https://forge.example/pull/7 --number 7 --state merged --merge-commit abc1234' },
  { tool: 'Bash', command: 'loft yard assembly pr --number 7 --state=MERGED --merge-commit abc1234' },
]

/** The calls that leave it open, the merge a main records for a sub-assembly's task among them. */
const OTHER: Call[] = [
  { tool: 'mcp__loft__yard_read' },
  { tool: 'mcp__loft__yard_assembly', ...MERGED, task: 'accounts' },
  { tool: 'mcp__loft__yard_assembly', action: 'pr', url: MERGED.url, number: 7, state: 'open', commit: 'abc1234' },
  { tool: 'mcp__loft__yard_assembly', action: 'pause' },
  { tool: 'Bash', command: 'loft yard read --session s1 && loft check' },
  { tool: 'Bash', command: 'loft yard assembly pr --number 7 --state open --commit abc1234' },
  { tool: 'Bash', command: 'loft yard assembly pr --number 7 --state merged --merge-commit abc1234 --task accounts' },
  { tool: 'Bash', command: 'loft yard assembly pr --number 7 --state merged --merge-commit abc1234 --task=accounts' },
  { tool: 'Bash', command: 'echo "loft yard close"; git commit -m "loft yard close"' },
  { tool: 'Bash', command: "cat <<'EOF'\nloft yard close\nEOF" },
  { tool: 'Bash' },
  { tool: 'Edit', file_path: '/work/shelf/a.rs', old_string: 'yard close', new_string: 'loft yard close' },
]

test('a call closes a Yard Log by Yard’s tools or by the same commands of loft yard in the shell, and no other call does', () => {
  for (const call of CLOSING) expect([call, closesLog(call)]).toEqual([call, true])
  for (const call of OTHER) expect([call, closesLog(call)]).toEqual([call, false])
})

/** Starts a session whose mod sends observations through `loft`. */
async function observing($: Engine, on: Parameters<typeof world>[0]) {
  const w = world(on, { protocol: 7, observations: 1 })
  await start($)
  return w
}

/** The kinds of what each relay of observations that `loft` ran with carried, in order. */
const relayed = (w: World) => w.state.relayed.map(batch => (batch.observations as { kind: string }[]).map(each => each.kind))

/** What the world had taken when each closing command ran, `loft` run by the mod or the agent's shell. */
function taken(w: World) {
  const runs: { kinds: string[] }[] = []
  const note = () => void runs.push({ kinds: relayed(w).flat() })
  w.state.terminal.Bash = () => {
    note()
    return { result: { stdout: '' } }
  }
  w.state.onRun = run => {
    if (['close', 'assembly'].includes(subOf(run.argv) ?? '')) note()
  }
  return runs
}

test('what waits when a call closes a Yard Log is posted before its command runs, the start of the call itself with it', async ($, on) => {
  const w = await observing($, on)
  const runs = taken(w)
  for (const [n, call] of CLOSING.entries()) {
    // No page server takes the turn's start, which then waits for the next try.
    w.state.relaying = 'refused'
    await $.turn.start({ text: 'go', turnId: `t${n}` })
    await w.clock.settle()
    w.state.relaying = 'posted'
    w.state.relayed.length = 0
    runs.length = 0
    const ran = await $.tool.call({ ...call, tool_use_id: `u${n}` } as never)
    expect([call, ran.deny]).toEqual([call, undefined])
    expect([call, runs.map(run => run.kinds)]).toEqual([call, [['turn.start', 'tool.start']]])
    await w.clock.settle()
  }
  expect(w.state.toasts).toEqual([])
})

test('where nothing waits, the start of the call that closes a Yard Log is posted before its command runs all the same', async ($, on) => {
  const w = await observing($, on)
  const runs = taken(w)
  await $.tool.call({ tool: 'mcp__loft__yard_close', tool_use_id: 'u1' } as never)
  expect(runs.map(run => run.kinds)).toEqual([['tool.start']])
})

test('where the post under way fails, what it carried is posted again before the call that closes a Yard Log runs', async ($, on) => {
  const w = world(on, { protocol: 4 })
  await start($)
  const [first, second] = [deferred<void>(), deferred<void>()]
  w.state.answering = first.promise
  w.state.postStatus = 503
  await $.turn.start({ text: 'go', turnId: 't1' })
  const runs = taken(w)
  const closing = $.tool.call({ tool: 'mcp__loft__yard_close', tool_use_id: 'u1' } as never)
  await w.clock.settle()
  w.state.answering = second.promise
  first.resolve()
  await w.clock.settle()
  expect(runs).toHaveLength(0)
  w.state.postStatus = 200
  second.resolve()
  await closing
  expect(runs).toHaveLength(1)
  const [failed, taking] = w.state.posts.filter(post => post.url.endsWith('/api/events'))
  expect(failed!.events.map(event => event.kind)).toEqual(['turn.start'])
  expect(taking!.events.map(event => event.kind)).toEqual(['turn.start', 'tool.start'])
  expect(w.state.toasts).toEqual([])
})

test('a call that closes a Yard Log waits for the post under way, and any other call waits for none', async ($, on) => {
  const w = world(on, { protocol: 4 })
  await start($)
  const answer = deferred<void>()
  w.state.answering = answer.promise
  await $.turn.start({ text: 'go', turnId: 't1' })
  const runs = taken(w)
  await $.tool.call({ tool: 'Bash', command: 'loft yard read', tool_use_id: 'u1' } as never)
  await $.tool.call({ tool: 'mcp__loft__yard_assembly', action: 'pause', tool_use_id: 'u2' } as never)
  expect(runs).toHaveLength(2)
  const closing = $.tool.call({ tool: 'mcp__loft__yard_close', tool_use_id: 'u3' } as never)
  await w.clock.settle()
  expect(runs).toHaveLength(2)
  answer.resolve()
  await closing
  expect(runs).toHaveLength(3)
  const posted = w.state.posts.filter(post => post.url.endsWith('/api/events')).flatMap(post => post.events)
  expect(posted.filter(event => event.kind === 'tool.start').map(event => event.call)).toEqual(['u1', 'u2', 'u3'])
})

test('a call that closes a Yard Log runs after 5 seconds where no post is answered, and says what the Yard Log leaves out', async ($, on) => {
  const w = await observing($, on)
  const runs = taken(w)
  w.state.relaying = 'hangs'
  await $.turn.start({ text: 'go', turnId: 't1' })
  const closing = $.tool.call({ tool: 'mcp__loft__yard_close', tool_use_id: 'u1' } as never)
  await w.clock.settle()
  await w.clock.advance(4999)
  expect(runs).toHaveLength(0)
  await w.clock.advance(1)
  expect((await closing).deny).toBeUndefined()
  expect(runs).toHaveLength(1)
  // The turn's start, whose post is under way, and the call's own, which waits behind it.
  expect(w.state.toasts).toHaveLength(1)
  expect(w.state.toasts[0]).toContain('2 events')
  expect(w.state.toasts[0]).toContain('no page server answered within 5 seconds')
})

test('where the page server takes nothing the call runs at once, and a notice gives the events and requests left out and why', async ($, on) => {
  const w = world(on, { protocol: 7, observations: 1 })
  on('turn.step', async function* () {
    return RESPONSE as never
  })
  await start($)
  w.state.relaying = 'refused'
  await $.turn.start({ text: 'go', turnId: 't1' })
  for await (const _ of $.turn.step({ turnId: 't1', index: 0, model: 'claude-test-1', messageCount: 1 } as never)) void _
  await w.clock.settle()
  const runs = taken(w)
  await $.tool.call({ tool: 'mcp__loft__yard_assembly', ...MERGED, tool_use_id: 'u1' } as never)
  expect(runs).toHaveLength(1)
  expect(w.state.toasts).toEqual([
    'The Yard Log closed before Yard recorded 3 events of this session (model requests: 1), and leaves them out: The verified Yard server did not accept the post.',
  ])
})

test('no notice is given where the call closed nothing', async ($, on) => {
  const w = world(on, { protocol: 4 })
  await start($)
  w.state.postStatus = 503
  w.state.answers.close = { doc: { outcome: 'refused', errors: [{ message: 'Yard Log is closed' }] }, exitCode: 1 }
  const ran = await $.tool.call({ tool: 'mcp__loft__yard_close', tool_use_id: 'u1' } as never)
  expect(ran.deny).toContain('Yard Log is closed')
  expect(w.state.toasts).toEqual([])
})
