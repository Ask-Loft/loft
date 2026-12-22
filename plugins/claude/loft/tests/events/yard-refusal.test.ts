import { expect, test } from 'claude-code/testing'
import { flush, keep, MOST, outboxOf, type Outbox } from '../../hooks/adapter/outbox'

// What the relay of observations refuses, as `loft yard claude hook --observations` prints it: an
// observation no retry would mend is named by an error's site, the JSON pointer of its place in
// the batch, and a batch that could not be delivered names none.

type Observation = Record<string, unknown> & { id: string; kind: string }
type Answer = 'taken' | 'undelivered' | 'lost'

const SCHEMA = 'loft-yard-claude-hook/3'
const refused = (errors: object[]) => ({ exitCode: 1, stderr: '', stdout: JSON.stringify({ schema: SCHEMA, outcome: 'error', errors }) })
const UNDELIVERED = { kind: 'claude-hook', message: 'The verified Yard server did not accept the post.', sites: [] }

/** A relay that refuses each observation whose agent has no type, and answers the rest in turn. */
function relaying(answers: Answer[] = []) {
  const box: Outbox = outboxOf(7411)
  box.relay = { protocol: 5, words: ['loft'], port: 7411, listen: [], base: 'develop' }
  box.observations = 1
  const runs: Observation[][] = []
  const taken: Observation[] = []
  const $ = {
    session: { cwd: async () => '/work' },
    process: {
      run: async (_argv: string[], init: { stdin: string }) => {
        const { observations } = JSON.parse(init.stdin) as { observations: Observation[] }
        runs.push(observations)
        const errors = observations.flatMap((observation, place) => {
          if ((observation.agent as { type?: string } | undefined)?.type !== '') return []
          const path = `/observations/${place}`
          return [{ kind: 'claude-hook', message: `observations[${place}]: the agent's type is empty`, path, sites: [{ path }] }]
        })
        if (errors.length > 0) return refused(errors)
        const answer = answers.shift() ?? 'taken'
        if (answer === 'undelivered') return refused([UNDELIVERED])
        if (answer === 'lost') throw new Error('timed out')
        taken.push(...observations)
        return { exitCode: 0, stderr: '', stdout: JSON.stringify({ schema: SCHEMA, outcome: 'posted', answer: {}, errors: [] }) }
      },
    },
  } as unknown as Parameters<typeof flush>[0]
  const common = { session: 's1', dir: '/work', at: '2026-01-01T10:00:07Z' }
  const good = (turn: string) => keep(box, { ...common, kind: 'turn.start', turn })
  const bad = () => keep(box, { ...common, kind: 'subagent.start', agent: { id: 'a1', type: '' } })
  return { $, box, runs, taken, good, bad }
}

const turns = (observations: Observation[]) => observations.map(observation => observation.turn)

test('one permanently invalid observation cannot prevent later turns from reaching the relay', async () => {
  const { $, box, taken, good, bad } = relaying()
  bad()
  await flush($, box)
  good('t2')
  await flush($, box)
  await flush($, box)
  expect(taken.map(observation => observation.kind)).toEqual(['turn.start'])
  expect(taken[0]!.dropped).toBe(1)
})

test('the valid observations of a refused batch go at once in their order, unchanged, and the refused are counted on the next observed', async () => {
  const { $, box, runs, taken, good, bad } = relaying()
  good('t1')
  bad()
  good('t2')
  bad()
  good('t3')
  await flush($, box)
  // However many are refused, one more run takes the rest.
  expect(runs.length).toBe(2)
  expect(turns(taken)).toEqual(['t1', 't2', 't3'])
  expect(runs[1]).toEqual([runs[0]![0]!, runs[0]![2]!, runs[0]![4]!])
  expect(taken.some(observation => 'dropped' in observation)).toBe(false)
  good('t4')
  await flush($, box)
  expect(taken.at(-1)!.dropped).toBe(2)
  expect(box.dropped).toBe(0)
})

test('a batch the relay could not deliver, or whose reply is lost, is kept whole and sent again as it was', async () => {
  for (const answer of ['undelivered', 'lost'] as const) {
    const { $, box, runs, taken, good } = relaying([answer])
    good('t1')
    good('t2')
    await flush($, box)
    // It waits for the next flush: the relay may take it later, and not now.
    expect(runs.length).toBe(1)
    expect(box.queue.length).toBe(2)
    await flush($, box)
    expect(runs[1]).toEqual(runs[0]!)
    expect(turns(taken)).toEqual(['t1', 't2'])
    expect(taken.some(observation => 'dropped' in observation)).toBe(false)
  }
})

test('what may still be taken beside an invalid observation waits its turn, and goes with what came since', async () => {
  const { $, box, runs, taken, good, bad } = relaying(['undelivered'])
  good('t1')
  bad()
  good('t2')
  await flush($, box)
  // The rest went at once, and the page server could not take it yet.
  expect(runs.length).toBe(2)
  expect(turns(box.queue as Observation[])).toEqual(['t1', 't2'])
  good('t3')
  await flush($, box)
  expect(runs.length).toBe(3)
  expect(runs[2]!.slice(0, 2)).toEqual(runs[1]!)
  expect(turns(taken)).toEqual(['t1', 't2', 't3'])
  expect(taken.at(-1)!.dropped).toBe(1)
  expect(box.queue.length).toBe(0)
})

test('an invalid observation that says how many were dropped before it hands that count on', async () => {
  const { $, box, taken, good, bad } = relaying()
  bad()
  for (let n = 0; n < MOST - 1; n++) good(`t${n}`)
  good('last')
  bad()
  // The first invalid one was dropped past the most kept, and so was the first turn.
  await flush($, box)
  expect(taken[0]!.dropped).toBe(2)
  good('after')
  await flush($, box)
  expect(taken.at(-1)!.dropped).toBe(1)
  expect(taken.reduce((sum, observation) => sum + Number(observation.dropped ?? 0), 0)).toBe(3)
})

test('a site that names no place in the batch drops nothing', async () => {
  for (const path of ['/observations/7', '/observations/x', 'observations[0]', '/version']) {
    const { $, box, good } = relaying()
    const odd = { ...$, process: { run: async () => refused([{ kind: 'claude-hook', message: 'observations[0]: odd', path, sites: [{ path }] }]) } } as unknown as typeof $
    good('t1')
    await flush(odd, box)
    expect(box.queue.length, path).toBe(1)
    expect(box.dropped, path).toBe(0)
  }
})
