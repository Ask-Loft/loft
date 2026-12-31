import { expect, test } from 'claude-code/testing'

import { closesLog, postBeforeClosing } from '../../hooks/adapter/events/closing'
import { relaying, turns } from './relay'
import { deferred, eventPosts, observed, start, subOf, world, type Engine, type World } from '../yard-world'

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

test('a shell command that another program runs loft by, or that a control word of the shell comes before, closes a Yard Log as the bare one does', () => {
  const closing = [
    'timeout 60 loft yard close --session s1',
    'timeout -k 5 --signal=TERM 1m target/release/loft yard assembly ship --session s1',
    'env LOFT_TELEMETRY=off loft yard close --session s1',
    'LOFT_TELEMETRY=off env -u LOFT_YARD_HOME loft yard close --session s1',
    '/usr/bin/time -p nice -n 5 loft yard close --session s1',
    'timeout --signal TERM --kill-after 5 60 loft yard close --session s1',
    'env --unset LOFT_YARD_HOME --chdir ../shelf loft yard close --session s1',
    'nice --adjustment 5 loft yard close --session s1',
    'time -f %e --output times.txt loft yard close --session s1',
    // Short options written as one word: the last takes the next word, or one takes the rest of its own.
    'timeout -vk 5 60 loft yard close --session s1',
    'env -iu LOFT_YARD_HOME loft yard close --session s1',
    'timeout -vk5 -sKILL 60 loft yard close --session s1',
    'nice -n5 loft yard close --session s1',
    'command -p loft yard close --session s1',
    'L=/opt/loft/bin/loft; command $L yard close --session s1',
    'if git diff --quiet; then loft yard close --session s1; fi',
    'for tree in a b; do LOFT_TELEMETRY=off timeout 60 loft yard close --session s1 --tree $tree; done',
    '! loft yard close --session s1',
  ]
  const other = [
    'timeout 60 loft yard read --session s1',
    'if loft check; then loft yard assembly pause --session s1; fi',
    'command -v loft',
    'command -v loft yard close',
    'command -pV loft yard close',
    'env LOFT_TELEMETRY=off',
    'echo then loft yard close',
    'timeout 60 echo loft yard close',
    "timeout 60 'loft yard close'",
  ]
  for (const command of closing) expect([command, closesLog({ tool: 'Bash', command })]).toEqual([command, true])
  for (const command of other) expect([command, closesLog({ tool: 'Bash', command })]).toEqual([command, false])
})

/** Starts a session whose mod sends observations through `loft`. */
async function observing($: Engine, on: Parameters<typeof world>[0]) {
  const w = world(on, { protocol: 7, observations: 1 })
  await start($)
  return w
}

/** The kinds of what the world had taken when each closing command ran, `loft` run by the mod or the agent's shell. */
function taken(w: World) {
  const runs: unknown[][] = []
  const note = () => void runs.push(observed(w).map(each => each.kind))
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
    expect([call, runs]).toEqual([call, [['turn.start', 'tool.start']]])
    await w.clock.settle()
  }
  expect(w.state.toasts).toEqual([])
})

test('where nothing waits, the start of the call that closes a Yard Log is posted before its command runs all the same', async ($, on) => {
  const w = await observing($, on)
  const runs = taken(w)
  await $.tool.call({ tool: 'mcp__loft__yard_close', tool_use_id: 'u1' } as never)
  expect(runs).toEqual([['tool.start']])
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
  const [failed, taking] = eventPosts(w)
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
  const posted = eventPosts(w).flatMap(post => post.events)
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

test('what is left out as a post by halves goes on counts no event posted, and one dropped once', async () => {
  // The relay takes the first half, then finds the observation Claude Code refuses, and hangs after it.
  const { $, box, good, taken } = relaying([], new Set(['guarded']))
  for (const turn of ['t1', 't2', 'guarded', 't3']) good(turn, 'request')
  const run = $.process.run
  Object.assign($.process, {
    run: async (...call: Parameters<typeof run>) => (box.dropped > 0 ? new Promise<never>(() => {}) : run(...call)),
  })
  let expire!: () => void
  Object.assign($.clock, { after: (_ms: number, then: () => void) => ((expire = then), { cancel: () => {} }) })
  const left = postBeforeClosing($, box, Promise.resolve())
  while (box.dropped === 0) await Promise.resolve()
  expect(turns(taken)).toEqual(['t1', 't2'])
  expire()
  // The one dropped, and the last, whose post is under way.
  expect(await left).toMatchObject({ events: 2, requests: 2 })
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
