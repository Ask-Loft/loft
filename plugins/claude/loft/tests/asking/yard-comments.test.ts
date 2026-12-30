import { expect, test } from 'claude-code/testing'

import { askedId, block, readDoc, SESSION, stage, start, world, yardRuns } from '../yard-world'

/** Yard Log whose submission `sub-7`, sent by the session's main agent, waits on `blocks`. */
const sentDoc = (blocks: ReturnType<typeof block>[]) =>
  readDoc({
    stages: [{ ...stage('shape', 'active', { session: SESSION }), blocks }],
    submissions: [{ agent: { session: SESSION }, open: [{ key: 'sub-7', blocks: blocks.map(each => each.key), state: 'open' }] }],
  })

const asked = (id: string) =>
  block(id, 'question', {
    prompt: `Pick ${id}?`,
    header: 'Pick',
    multiple: false,
    options: [
      { label: 'O1', recommended: false },
      { label: 'O2', recommended: false },
    ],
  })

/** What `loft yard wait` gives once the person commented `text` on the block `id` on the page. */
const commented = (id: string, text: string) => ({
  outcome: 'commented',
  errors: [],
  blocks: [],
  comments: [{ key: 'c-1', block: `${id}-key`, id, text, channel: 'page', act: { at: '2026-01-01T10:02:00Z', revision: 3, by: { name: 'Ada Reader', email: 'ada@example.com' } } }],
  takenUp: false,
  waited: 2,
})

test("yard_wait gives the person's comment as its result, and runs no further wait", async ($, on) => {
  const w = world(on)
  w.state.read = sentDoc([asked('q1')])
  w.state.terminal.AskUserQuestion = () => new Promise(() => {})
  await start($)
  w.state.waits.push({ outcome: 'pending', errors: [] }, commented('q1', 'Why not both?'))
  const ran = await $.tool.call({ tool: 'mcp__loft__yard_wait', submission: 'sub-7' })
  const result = JSON.parse(String(ran.result))
  expect(result.outcome).toBe('commented')
  expect(result.comments[0].text).toBe('Why not both?')
  await w.clock.settle()
  expect(w.state.runs.filter(run => run.argv.includes('wait'))).toHaveLength(2)
})

test('a comment closes the dialog that asks the blocks in the terminal, and records nothing from it', async ($, on) => {
  const w = world(on)
  w.state.read = sentDoc([asked('q1')])
  let isAsked = false
  w.state.terminal.AskUserQuestion = () => {
    isAsked = true
    w.state.page.resolve(commented('q1', 'Why?'))
    return new Promise(() => {})
  }
  await start($)
  const ran = await $.tool.call({ tool: 'mcp__loft__yard_wait', submission: 'sub-7' })
  expect(isAsked).toBe(true)
  await w.clock.settle()
  expect(w.state.calls).toHaveLength(1)
  expect(JSON.parse(String(ran.result)).outcome).toBe('commented')
  expect(yardRuns(w).some(run => run.startsWith('answer') || run.startsWith('withdraw'))).toBe(false)
})

test("a comment on the agent's own questions ends its question call with the comment, and leaves them waiting on the page", async ($, on) => {
  const w = world(on)
  w.state.read = readDoc({ stages: [stage('shape', 'active', { session: SESSION })] })
  w.state.terminal.AskUserQuestion = () => new Promise(() => {})
  await start($)
  w.state.waits.push(() => commented(askedId(w), 'Which members?'))
  const QUESTIONS = [{ question: 'Which readers?', header: 'Readers', multiSelect: false, options: [{ label: 'Members', description: 'With a card' }, { label: 'Visitors', description: 'Without' }] }]
  const ran = await $.tool.call({ tool: 'AskUserQuestion', questions: QUESTIONS } as never)
  expect(ran.deny).toContain('Which members?')
  expect(ran.deny).toContain('yard_wait')
  expect(yardRuns(w).some(run => run.startsWith('answer') || run.startsWith('withdraw'))).toBe(false)
})
