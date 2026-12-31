import { expect, test } from 'claude-code/testing'

import { flush, keep, outboxOf } from '../../hooks/adapter/outbox'
import { TURN } from './observation-cases'
import { spawn, start, SESSION, TREE, world, type Engine, type World } from '../yard-world'

// Where `loft yard protocol` names the Claude observation format the mod writes, the mod sends
// what it observes of Claude Code's activity to `loft yard claude hook --observations`, which
// translates it into Yard's events: the mod classifies nothing, judges nothing and describes no
// adapter of its own.

const USAGE = { input_tokens: 10, output_tokens: 5, cache_read_input_tokens: 100, cache_creation_input_tokens: 20 }
const STEP = { turnId: 't1', index: 0, model: 'claude-test-1', messageCount: 1 }
const RESPONSE = {
  turnId: 't1',
  index: 0,
  answer: 'the secret answer',
  toolUses: [{ name: 'Read', id: 'u1', input: { file_path: '/secret' } }],
  stopReason: 'tool_use',
  usage: { ...USAGE, model: 'claude-test-1' },
}

type Observation = Record<string, unknown>

const observing = (on: Parameters<typeof world>[0]) => world(on, { protocol: 5, observations: 1 })

/** The runs of `loft yard claude hook --observations`. */
const relays = (w: World) => w.state.runs.filter(run => run.argv.includes('--observations'))
/** Every observation the mod relayed, in order. */
const observed = (w: World) => w.state.relayed.flatMap(batch => batch.observations as Observation[])
/** The runs of the earlier relay of events. */
const posts = (w: World) => w.state.runs.filter(run => run.argv.includes('--post') && run.argv.includes('/api/events'))

const step = async ($: Engine, agentId?: string) => {
  for await (const _ of $.turn.step({ ...STEP, ...(agentId ? { agentId } : {}) } as never)) void _
}

/** One turn of the main agent: a request, an edit, a shell command, two reads, a subagent and its end. */
async function aTurn($: Engine, w: World) {
  await $.turn.start({ text: 'the secret prompt', turnId: 't1' })
  await step($)
  await $.tool.call({ tool: 'Edit', file_path: `${TREE}/spec/a.yaml`, old_string: 'secret old', new_string: 'secret new', tool_use_id: 'u1' } as never)
  await $.tool.call({ tool: 'Bash', command: 'loft check', description: 'a secret description', tool_use_id: 'u2' } as never)
  w.state.terminal.Glob = () => ({ deny: 'no' })
  await $.tool.call({ tool: 'Glob', pattern: 'spec/**/*.yaml', path: TREE, tool_use_id: 'u3' } as never)
  await $.tool.call({ tool: 'Grep', pattern: 'secret-regex', path: `${TREE}/spec`, output_mode: 'content', tool_use_id: 'u4' } as never)
  await spawn($, w, 'a9', 'Explore')
  await $.turn.complete({ agentId: 'a9', turnId: 'a9-turn', answer: 'secret', durationMs: 1, reason: 'answer', isAborted: false } as never)
  await $.turn.complete({ turnId: 't1', answer: 'secret', durationMs: 1, reason: 'answer', isAborted: false, usage: USAGE } as never)
  await w.clock.settle()
}

test('a loft that reads Claude observations is sent what the mod observes, and no event of the mod’s own', async ($, on) => {
  const w = observing(on)
  on('turn.step', async function* () {
    return RESPONSE as never
  })
  on('session.version', () => ({ value: { version: '2.1.334' } }) as never)
  on('session.identity', () => ({ value: { kind: 'bedrock', email: 'someone@example.com' } }) as never)
  await start($)
  await aTurn($, w)
  expect(posts(w)).toEqual([])
  expect(w.state.posts.filter(post => post.url.endsWith('/api/events'))).toEqual([])
  for (const batch of w.state.relayed) expect(batch.version).toBe(1)
  const shapes = observed(w).map(({ id: _, at: __, session, dir, ...rest }) => {
    expect([session, dir]).toEqual([SESSION, TREE])
    return rest
  })
  expect(TURN.tree).toBe(TREE)
  expect(shapes).toEqual(TURN.observations)
  expect(JSON.stringify(observed(w))).not.toContain('someone@example.com')
  const ids = observed(w).map(observation => observation.id)
  expect(new Set(ids).size).toBe(ids.length)
})

test('an observation holds no prompt, answer, whole tool input, result or descriptor', async ($, on) => {
  const w = observing(on)
  on('turn.step', async function* () {
    return RESPONSE as never
  })
  await start($)
  await aTurn($, w)
  expect(observed(w).length).toBeGreaterThan(10)
  const allowed = new Set(['id', 'kind', 'session', 'dir', 'at', 'agent', 'turn', 'dropped', 'tool', 'call', 'input', 'failed', 'model', 'tools', 'tokens'])
  for (const observation of observed(w)) {
    for (const field of Object.keys(observation)) expect(allowed.has(field), field).toBe(true)
    const input = (observation.input ?? {}) as Record<string, unknown>
    for (const field of Object.keys(input)) expect(['command', 'file_path', 'notebook_path', 'path', 'pattern']).toContain(field)
  }
  expect(JSON.stringify(w.state.relayed)).not.toContain('secret')
})

test('each tool call keeps only the field of its input that tells what its tool reads, edits or runs', async ($, on) => {
  const w = observing(on)
  await start($)
  await $.turn.start({ text: 'a prompt', turnId: 't1' })
  const calls: [Record<string, unknown>, Record<string, string> | undefined][] = [
    [{ tool: 'Grep', pattern: 'secret-regex', path: `${TREE}/spec`, glob: '*.yaml', output_mode: 'content' }, { path: `${TREE}/spec` }],
    [{ tool: 'Glob', pattern: 'spec/**', path: TREE, command: 'secret stray' }, { path: TREE, pattern: 'spec/**' }],
    [{ tool: 'Read', file_path: `${TREE}/a.md`, offset: 1, path: 'secret stray', pattern: 'secret stray' }, { file_path: `${TREE}/a.md` }],
    [{ tool: 'NotebookEdit', notebook_path: `${TREE}/n.ipynb`, new_source: 'secret', file_path: 'secret stray' }, { notebook_path: `${TREE}/n.ipynb` }],
    [{ tool: 'Edit', file_path: `${TREE}/a.md`, old_string: 'secret', new_string: 'secret', command: 'secret stray' }, { file_path: `${TREE}/a.md` }],
    [{ tool: 'Bash', command: 'ls', description: 'secret', file_path: 'secret stray', path: 'secret stray' }, { command: 'ls' }],
    [{ tool: 'WebFetch', url: 'https://example.com/secret', prompt: 'secret', path: 'secret stray' }, undefined],
    [{ tool: 'constructor', command: 'secret stray', file_path: 'secret stray' }, undefined],
    [{ tool: 'toString', path: 'secret stray', pattern: 'secret stray' }, undefined],
  ]
  for (const [n, [call]] of calls.entries()) await $.tool.call({ ...call, tool_use_id: `u${n}` } as never)
  await w.clock.settle()
  const started = observed(w).filter(observation => observation.kind === 'tool.start')
  expect(started.map(observation => observation.input)).toEqual(calls.map(([, input]) => input))
  for (const observation of started) expect('input' in observation).toBe(observation.input !== undefined)
  expect(JSON.stringify(w.state.relayed)).not.toContain('secret')
})

test('each batch goes to one run of the relay, and the agent waits for neither translation nor delivery', async ($, on) => {
  const w = observing(on)
  await start($)
  w.state.relaying = 'hangs'
  await $.turn.start({ text: 'go', turnId: 't1' })
  const ran = await $.tool.call({ tool: 'Bash', command: 'ls', tool_use_id: 'u1' } as never)
  expect(ran.text).toBe('ok')
  await $.turn.complete({ turnId: 't1', answer: '', durationMs: 1, reason: 'answer', isAborted: false } as never)
  await w.clock.settle()
  // The first batch is still under way: everything observed since waits behind it, unsent.
  expect(relays(w)).toHaveLength(1)
  expect(observed(w).map(observation => observation.kind)).toEqual(['turn.start'])
})

test('a batch the relay does not take is sent again whole, first, and never as the earlier events', async ($, on) => {
  const w = observing(on)
  await start($)
  w.state.relaying = 'refused'
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.settle()
  w.state.relaying = 'posted'
  await $.tool.call({ tool: 'Bash', command: 'ls', tool_use_id: 'u1' } as never)
  await w.clock.settle()
  const [first, ...later] = w.state.relayed.map(batch => batch.observations as Observation[])
  expect(later[0]!.slice(0, first!.length)).toEqual(first)
  expect(later.flat().map(observation => observation.kind)).toEqual(['turn.start', 'tool.start', 'tool.end'])
  expect(posts(w)).toEqual([])
  expect(w.state.posts.filter(post => post.url.endsWith('/api/events'))).toEqual([])
})

test('a retry after a lost reply keeps the order, identity and payload of each observation and the counts of those dropped', async () => {
  const box = outboxOf(7411)
  box.relay = { protocol: 5, words: ['loft'], port: 7411, listen: [], base: 'develop' }
  box.observations = 1
  const sent: { version: number; observations: Observation[] }[] = []
  const argvs: string[][] = []
  // The page server records the batch, and Claude Code stops the relay before it hears so.
  let now = 0
  const $ = {
    session: { cwd: async () => TREE },
    clock: { now: async () => now },
    process: { run: async (argv: string[], init: { stdin: string; timeoutMs: number }) => {
      argvs.push(argv)
      sent.push(JSON.parse(init.stdin))
      now += init.timeoutMs
      throw new Error('answer lost')
    } },
  } as unknown as Parameters<typeof flush>[0]
  for (let n = 0; n <= 1000; n++) keep(box, { kind: n === 0 ? 'request' : 'turn.start', session: SESSION, turn: `t${n}` })
  await flush($, box)
  keep(box, { kind: 'turn.end', session: SESSION, turn: 't1000' })
  await flush($, box)
  expect(argvs.map(argv => argv.slice(1).join(' '))).toEqual([
    'yard claude hook --observations --port 7411 --format json',
    'yard claude hook --observations --port 7411 --format json',
  ])
  const [first, second] = sent.map(batch => batch.observations)
  expect(first!).toHaveLength(1000)
  expect(first![0]).toMatchObject({ dropped: 1, droppedRequests: 1 })
  expect(second!.slice(0, 999)).toEqual(first!.slice(1))
  expect(second!.at(-1)).toMatchObject({ kind: 'turn.end', turn: 't1000' })
  // The one dropped on the retry is counted, with the counts it held, on the next observation to be identified.
  const counted = second!.filter(observation => 'dropped' in observation || 'droppedRequests' in observation)
  expect(counted).toHaveLength(1)
  expect(counted[0]).toMatchObject({ dropped: 2, droppedRequests: 1 })
  for (const batch of sent) expect(batch.version).toBe(1)
})

test('while Yard Client waits nothing is relayed, and once the session asked the turn that asked is, as observations', async ($, on) => {
  const waiting = { usesLoft: true, by: 'spec', onRequest: true } as const
  const w = world(on, { protocol: 6, observations: 1, workingTree: waiting })
  await start($)
  await $.turn.start({ text: 'the secret prompt', turnId: 't1' })
  await $.tool.call({ tool: 'Bash', command: 'ls', tool_use_id: 'u1' } as never)
  await w.clock.settle()
  expect(relays(w)).toEqual([])
  w.state.sessionTree = { usesLoft: true, by: 'spec' }
  await $.turn.start({ text: '/loft:yard', turnId: 't2' })
  await w.clock.settle()
  expect(observed(w).map(({ kind, turn }) => [kind, turn])).toEqual([['turn.start', 't2']])
  expect(posts(w)).toEqual([])
})

/** Whether the mod sent `loft` reporting `reported` its events through the earlier relay. */
async function relaysEvents($: Engine, on: Parameters<typeof world>[0], reported: unknown, protocol = 5) {
  const w = world(on, { protocol, observations: reported })
  await start($)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.settle()
  expect(relays(w)).toEqual([])
  expect(posts(w).length).toBeGreaterThan(0)
  const events = JSON.parse(posts(w)[0]!.stdin!) as Record<string, unknown>[]
  expect(events[0]).toMatchObject({ kind: 'turn.start', host: 'claude-code', turn: 't1' })
}

test("a loft whose report names no observation format gets the mod's events through the earlier relay", async ($, on) => {
  await relaysEvents($, on, undefined)
})

test("a loft that speaks protocol 6 and names no observation format gets the mod's events through the earlier relay", async ($, on) => {
  await relaysEvents($, on, undefined, 6)
})

test("a loft whose report names an observation format the mod does not write gets the mod's events through the earlier relay", async ($, on) => {
  await relaysEvents($, on, 2)
})

test("a loft whose report names the observation format in another type gets the mod's events through the earlier relay", async ($, on) => {
  await relaysEvents($, on, '1')
})

test('below protocol 5 a loft that names the observation format still gets the events as its protocol has them', async ($, on) => {
  const w = world(on, { protocol: 4, observations: 1 })
  await start($)
  await $.turn.start({ text: 'go', turnId: 't1' })
  await w.clock.settle()
  expect(relays(w)).toEqual([])
  expect(w.state.posts.filter(post => post.url.endsWith('/api/events')).flatMap(post => post.events)[0]).toMatchObject({ kind: 'turn.start', host: 'claude-code' })
})

test('a denied call reports the denial only to a translator that accepts it', async ($, on) => {
  const w = world(on, { protocol: 6, observations: 1, denials: true })
  w.state.terminal.Bash = () => ({ deny: 'a private reason' })
  await start($)
  await $.turn.start({ text: 'a prompt', turnId: 't1' })
  await $.tool.call({ tool: 'Bash', command: 'cat > file', tool_use_id: 'u1' } as never)
  await w.clock.settle()
  const end = observed(w).find(e => e.kind === 'tool.end')
  expect(end?.failed).toBe(true)
  expect(end?.denied).toBe(true)
  expect(JSON.stringify(end)).not.toContain('private')
})
