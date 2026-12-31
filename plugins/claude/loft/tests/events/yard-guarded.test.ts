import { expect, test } from 'claude-code/testing'

import { classOf, shellReads } from '../../hooks/adapter/events/consult'
import { answerOf, flush, MOST } from '../../hooks/adapter/outbox'
import { withoutSettings } from '../../hooks/loft'
import { observed, start, TREE, world } from '../yard-world'
import { relaying, turns } from './relay'

// Claude Code's built-in guard judges each command a mod runs, its arguments and its standard
// input, and runs none that names one of its settings files. The mod leaves such a path out of
// what it observes; and an observation refused all the same is dropped alone, while a relay that
// cannot be run, or takes too long, loses nothing.

const guarding = (...guarded: string[]) => relaying([], new Set(guarded))

test('an observation Claude Code refuses is dropped alone, and those kept with it are posted in order', async () => {
  for (const guarded of ['t0', 't3', 't6']) {
    const { $, box, taken, good } = guarding(guarded)
    const all = Array.from({ length: 7 }, (_, n) => `t${n}`)
    for (const turn of all) good(turn)
    await flush($, box)
    expect(turns(taken)).toEqual(all.filter(turn => turn !== guarded))
    expect(box.queue).toEqual([])
    good('after')
    await flush($, box)
    expect(taken.at(-1)).toMatchObject({ turn: 'after', dropped: 1, droppedRequests: 0 })
  }
})

test('several refused among as many as are kept hold up none of the others, in few runs', async () => {
  const guarded = ['t100', 't101', 't900']
  const { $, box, runs, taken, good } = guarding(...guarded)
  const all = Array.from({ length: MOST }, (_, n) => `t${n}`)
  for (const turn of all) good(turn)
  await flush($, box)
  expect(turns(taken)).toEqual(all.filter(turn => !guarded.includes(turn)))
  expect(box.dropped).toBe(3)
  // A run costs a process: they are found by halves, not one by one.
  expect(runs.length).toBeLessThan(100)
})

test('a refused model request counts among the model requests dropped', async () => {
  const { $, box, taken, good } = guarding('secret')
  good('t1')
  good('secret', 'request')
  await flush($, box)
  good('t2')
  await flush($, box)
  expect(taken.at(-1)).toMatchObject({ turn: 't2', dropped: 1, droppedRequests: 1 })
})

test('an observation is dropped only once it was refused twice by itself with a run without it in between', async () => {
  const { $, box, runs, good } = guarding('t1')
  good('t1')
  await flush($, box)
  expect(runs.map(turns)).toEqual([['t1'], [], ['t1']])
  expect(box.dropped).toBe(1)
})

test('an observation Claude Code could not run the relay with once is posted, and nothing is dropped', async () => {
  const { $, box, taken, good } = relaying(['unrunnable'])
  good('t1')
  await flush($, box)
  expect(turns(taken)).toEqual(['t1'])
  expect(box.dropped).toBe(0)
})

test('where Claude Code cannot run the relay at all, every event is kept in order, however often it is tried', async () => {
  const { $, box, runs, taken, good, world: beneath } = guarding('t1')
  beneath.isRunnable = false
  const all = ['t0', 't1', 't2', 't3']
  for (const turn of all) good(turn)
  for (let attempt = 0; attempt < 3; attempt++) await flush($, box)
  expect(turns(box.queue)).toEqual(all)
  expect(box.dropped).toBe(0)
  expect(taken).toEqual([])
  // Each attempt sends the batch, then asks once whether the relay runs at all.
  expect(runs.length).toBe(6)
  beneath.isRunnable = true
  await flush($, box)
  expect(turns(taken)).toEqual(['t0', 't2', 't3'])
})

test('where the relay can no longer be run once the refused one is sought, what is left is kept in order', async () => {
  const { $, box, runs, taken, good, world: beneath } = guarding('t3')
  for (const turn of ['t0', 't1', 't2', 't3', 't4']) good(turn)
  const run = $.process.run
  $.process.run = (async (...given: Parameters<typeof run>) => {
    if (runs.length === 4) beneath.isRunnable = false
    return run(...given)
  }) as typeof run
  await flush($, box)
  expect([...turns(taken), ...turns(box.queue)]).toEqual(['t0', 't1', 't2', 't3', 't4'])
  expect(taken.length).toBeGreaterThan(0)
  expect(box.dropped).toBe(0)
})

test('a run stopped because it took too long drops nothing, for a batch and for one observation alone', async () => {
  for (const all of [['t0', 't1', 't2'], ['t0']]) {
    const { $, box, runs, good } = relaying(['lost', 'lost', 'lost'])
    for (const turn of all) good(turn)
    for (let attempt = 0; attempt < 3; attempt++) await flush($, box)
    expect(turns(box.queue)).toEqual(all)
    expect(box.dropped).toBe(0)
    expect(runs.map(turns)).toEqual([all, all, all])
  }
})

test('where the page server takes no more once the refused one is sought, the rest waits in order', async () => {
  const { $, box, taken, good } = relaying(['taken', 'undelivered'], new Set(['t1']))
  for (const turn of ['t0', 't1', 't2', 't3']) good(turn)
  await flush($, box)
  expect(turns(taken)).toEqual(['t0'])
  expect(turns(box.queue)).toEqual(['t2', 't3'])
  await flush($, box)
  expect(turns(taken)).toEqual(['t0', 't2', 't3'])
})

// Each command or path that names a settings file, and what the mod observes of it.
const NAMED: [string, string][] = [
  ['cat .claude/settings.json', 'cat left-out'],
  ['cat .claude/settings.local.json | jq .hooks', 'cat left-out | jq .hooks'],
  ['jq . ~/.claude/settings.json', 'jq . ~/left-out'],
  ['jq . "$HOME/.claude/settings.json" README.md', 'jq . "$HOME/left-out" README.md'],
  [`cat ${TREE}/.claude/settings.json ${TREE}/spec/a.yaml`, `cat ${TREE}/left-out ${TREE}/spec/a.yaml`],
  ['cp .claude/settings.json .claude/settings.json.bak && loft check', 'cp left-out left-out && loft check'],
  ['cat .claude//settings.json .CLAUDE/Settings.JSON', 'cat left-out left-out'],
  ['type C:\\work\\.claude\\settings.json', 'type C:\\work\\left-out'],
  ['cat .claude/keybindings.json .claude/cowork_settings.json', 'cat left-out left-out'],
  ["cat > notes.md <<'EOF'\nEdit `.claude/settings.json` first.\nEOF", "cat > notes.md <<'EOF'\nEdit `left-out` first.\nEOF"],
  [`${TREE}/.claude/settings.json`, `${TREE}/left-out`],
]

/** What names no settings file, and is observed as it is. */
const OTHER = [
  'cat settings.json crates/settings.local.json',
  'ls -la .claude',
  'cat .claude/agents/reviewer.md .claude/settings.md',
  'cat app/claude/settings.json',
  'cat .claude/commands/settings.json',
]

test('a settings file’s path is left out from its .claude directory on, and every other word stays', () => {
  for (const [text, observed] of NAMED) expect(withoutSettings(text)).toBe(observed)
  for (const text of OTHER) expect(withoutSettings(text)).toBe(text)
})

test('a call that names a settings file is classed as the file’s own path would class it', () => {
  const trees = [TREE, '/work/other']
  for (const [text, observed] of NAMED) {
    for (const dir of [TREE, `${TREE}/spec`, '/work/other/crates', '/tmp']) {
      expect([text, dir, shellReads(observed, dir, trees)]).toEqual([text, dir, shellReads(text, dir, trees)])
    }
  }
  for (const path of ['.claude/settings.json', '~/.claude/settings.json', `${TREE}/.claude/settings.json`, '/etc/.claude/settings.json']) {
    for (const dir of [TREE, '/tmp']) expect(classOf(withoutSettings(path), dir, trees)).toBe(classOf(path, dir, trees))
  }
})

test('a session whose agent names a settings file is recorded whole, with the path left out', async ($, on) => {
  const w = world(on, { protocol: 5, observations: 1 })
  await start($)
  await $.turn.start({ text: 'go', turnId: 't1' })
  const calls: [Record<string, unknown>, Record<string, string>][] = [
    [{ tool: 'Bash', command: 'cat .claude/settings.json && loft check' }, { command: 'cat left-out && loft check' }],
    [{ tool: 'Read', file_path: `${TREE}/.claude/settings.json` }, { file_path: `${TREE}/left-out` }],
    [{ tool: 'Edit', file_path: `${TREE}/.claude/settings.local.json`, old_string: 'a', new_string: 'b' }, { file_path: `${TREE}/left-out` }],
    [{ tool: 'Glob', path: TREE, pattern: '.claude/settings.json' }, { path: TREE, pattern: 'left-out' }],
    [{ tool: 'Bash', command: 'ls' }, { command: 'ls' }],
  ]
  for (const [n, [call]] of calls.entries()) await $.tool.call({ ...call, tool_use_id: `u${n}` } as never)
  await $.turn.complete({ turnId: 't1', answer: '', durationMs: 1, reason: 'answer', isAborted: false } as never)
  await w.clock.settle()
  const started = observed(w).filter(observation => observation.kind === 'tool.start')
  expect(started.map(observation => observation.input)).toEqual(calls.map(([, input]) => input))
  expect(observed(w).map(observation => observation.kind)).toEqual(['turn.start', ...calls.flatMap(() => ['tool.start', 'tool.end']), 'turn.end'])
  // Claude Code refused none of it, and no path is sent in another form.
  expect(w.state.guarded).toBe(0)
  expect(JSON.stringify(w.state.relayed)).not.toMatch(/settings/i)
})

test('a beat whose reason names a settings file is sent with the path left out', async () => {
  const { $, box } = relaying()
  const given: string[] = []
  $.process.run = (async (_argv: string[], { stdin }: { stdin: string }) => {
    given.push(stdin)
    return { exitCode: 0, stderr: '', stdout: '{"outcome":"posted","answer":{}}' }
  }) as unknown as typeof $.process.run
  const unposted = (reason: string) => ({ session: 's1', unposted: { events: 1, reason } })
  expect(await answerOf($, box, '/api/heard', unposted('cannot read "/home/reader/.claude/settings.json"'))).toEqual({})
  expect(given.map(each => JSON.parse(each))).toEqual([unposted('cannot read "/home/reader/left-out"')])
})

test('a tool call whose text names a settings file is refused with Claude Code’s reason and what to change',async ($, on) => {
  const w = world(on, { protocol: 5, observations: 1 })
  await start($)
  const batch = [{ id: 'n1', kind: 'note', stage: 'build', markdown: 'The hooks are in `.claude/settings.json`.' }]
  for (const call of [
    { tool: 'mcp__loft__yard_write', basedOn: 4, batch },
    { tool: 'mcp__loft__yard_close', drop: 'it only changed .claude/settings.json' },
  ]) {
    const ran = await $.tool.call({ ...call, tool_use_id: 'u1' } as never)
    expect(ran.deny).toContain('.claude/settings.json')
    expect(ran.deny).toContain('a Claude Code settings file is not for plugins outside policy to write')
    expect(ran.deny).toMatch(/in words that do not give its path/)
    expect(ran.deny).toMatch(/call the tool again/)
  }
  // The call is the agent's to reword: the mod sent the text as it was, once, and no other.
  const tried = w.state.runs.filter(run => run.argv.includes('write') || run.argv.includes('close'))
  expect(tried).toHaveLength(2)
  expect(tried[0]!.stdin).toBe(JSON.stringify(batch))
  expect(w.state.guarded).toBe(2)
})

test('a tool call that cannot be run for another reason gives that reason alone', async ($, on) => {
  const w = world(on, { protocol: 5, observations: 1 })
  await start($)
  w.state.runnable = []
  const ran = await $.tool.call({ tool: 'mcp__loft__yard_write', batch: [{ id: 'n1', kind: 'note', stage: 'build', markdown: 'Done.' }], tool_use_id: 'u1' } as never)
  expect(ran.deny).toContain('no such file')
  expect(ran.deny).not.toMatch(/settings/)
})
