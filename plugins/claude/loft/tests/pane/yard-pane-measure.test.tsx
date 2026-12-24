// The size of an Assembly's spec diff in the pane (the Feature "Keep the Yard page beside the
// session"): the approval of a spec diff shows what its nodes measure beside the size the intent
// holds, and what its flag calls for, a split or a change of the split, as `loft yard read` gives
// them; the pane measures nothing itself.

import { expect, test } from 'claude-code/testing'

import { followed } from '../../hooks/adapter/pane/model'
import { block, openPane, OWNER, paneMount, readDoc, staged, SURFACES, world, type Engine, type World } from '../yard-world'

const INTENT = { title: 'A shelf', markdown: 'Books fall.', gate: 'intent-agreed', aims: [{ number: 1, aim: 'A shelf holds them.' }] }

const ANSWER = { title: 'The shelf', markdown: 'Read it whole.', gate: 'spec-approved', answers: [{ to: 1, metBy: ['n-1'] }] }

/** The points of the intent answered, which follow the measure and the flag. */
const ANSWERED = '**The intent, answered**\n\n1. A shelf holds them.\n   - It holds them.'

/** A read whose spec diff, of the Assembly at Specify, waits on the person with `specDiff` as the read gives it, beside a plain approval. */
function specifying(specDiff: Record<string, unknown>) {
  const agreed = { ...block('intent', 'approval', INTENT), outcome: { verdict: 'approved' } }
  return readDoc({
    yardLog: { key: 'yard-log-1', title: 'feat/shelf', assembly: { nodes: [{ key: 'n-1', name: 'It holds them.' }], specDiff } },
    stages: [staged('order', 'done', agreed), staged('specify', 'active', block('spec', 'approval', ANSWER), block('go', 'approval', { title: 'Go on', markdown: 'All of it.' }))],
    submissions: [{ agent: OWNER, open: [{ key: 's-1', state: 'open', blocks: ['k-spec', 'k-go'] }] }],
  })
}

/** Holds the spec diff's approval, on every surface, to `points` after its Markdown, and every other approval to no size. */
async function showsOnEverySurface($: Engine, w: World, specDiff: Record<string, unknown>, points: string) {
  w.state.read = specifying(specDiff)
  await openPane($)
  for (const surface of SURFACES) {
    const ui = await $.ui.mount(paneMount(surface))
    expect(await ui.find({ type: 'Markdown', text: 'Read it whole.' })).toBeDefined()
    expect(await ui.find({ type: 'Markdown', text: points })).toBeDefined()
    expect(await ui.findAll({ type: 'Markdown', text: /measures/i })).toHaveLength(1)
    await ui.unmount()
  }
}

const MEASURED = { size: 'M', features: 1, requirements: 10, criteria: 46 }

test('the approval of a spec diff shows the size it measures, with the figures it came from, beside the size the intent holds', async ($, on) => {
  const points = 'Measures **M**, from 1 Feature, 10 Requirements and 46 criteria; the intent holds XL.'
  await showsOnEverySurface($, world(on), { measure: { ...MEASURED, intentSize: 'XL' } }, `${points}\n\n${ANSWERED}`)
})

test('the approval of a spec diff whose intent holds no size shows the size it measures alone', async ($, on) => {
  const measure = { size: 'S', features: 1, requirements: 1, criteria: 1 }
  await showsOnEverySurface($, world(on), { measure }, `Measures **S**, from 1 Feature, 1 Requirement and 1 criterion.\n\n${ANSWERED}`)
})

test('the approval of a flagged spec diff with no split says first that its measure calls for a split, with the size it measures', async ($, on) => {
  const measure = { size: 'L', features: 4, requirements: 20, criteria: 60, intentSize: 'M' }
  const points = '**Measures L, which calls for a split.**\n\nMeasures **L**, from 4 Features, 20 Requirements and 60 criteria; the intent holds M.'
  await showsOnEverySurface($, world(on), { measure, flag: { calls: 'split', size: 'L' } }, `${points}\n\n${ANSWERED}`)
})

test("the approval of a flagged main Assembly's spec diff says first that its split calls for a change, naming each part that measures L or XL with its size", async ($, on) => {
  const parts = [
    { subAssembly: 1, name: 'The store', size: 'XL', features: 3, requirements: 31, criteria: 90, splitSize: 'M' },
    { subAssembly: 2, dropped: true },
    { subAssembly: 3, size: 'L', features: 2, requirements: 14, criteria: 40 },
    { main: true, size: 'L', features: 1, requirements: 13, criteria: 20 },
  ]
  const measure = { size: 'XL', features: 6, requirements: 58, criteria: 150, intentSize: 'L', parts }
  const flag = { calls: 'change of split', parts: [{ subAssembly: 1, name: 'The store', size: 'XL' }, { subAssembly: 3, size: 'L' }, { main: true, size: 'L' }] }
  const called = "**Its split calls for a change: 1. The store measures XL, sub-assembly 3 measures L, the main's own part measures L.**"
  const points = `${called}\n\nMeasures **XL**, from 6 Features, 58 Requirements and 150 criteria; the intent holds L.`
  await showsOnEverySurface($, world(on), { measure, flag }, `${points}\n\n${ANSWERED}`)
})

test("a read since the revision shown carries the spec diff's measure and flag into the view", () => {
  const view = followed(undefined, specifying({ measure: MEASURED }))!
  expect(view.specDiff).toEqual({ measure: MEASURED, flag: null })
  const flagged = { measure: { ...MEASURED, size: 'L', intentSize: 'M' }, flag: { calls: 'split', size: 'L' } }
  const since = followed(view, { ...specifying(flagged), revision: 5, since: 4, stages: [] })!
  expect(since.specDiff).toEqual({ measure: { ...MEASURED, size: 'L', intentSize: 'M' }, flag: { calls: 'split', size: 'L' } })
  expect(followed(since, { ...specifying({}), revision: 6, since: 5, stages: [] })!.specDiff).toBe(null)
})
