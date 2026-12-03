import { expect, test } from 'claude-code/testing'

import type { PaneView } from '../../types'
import { answerOf, followed, linkOf, waitingIn } from '../../hooks/adapter/pane/model'
import { block, OWNER, readDoc, staged, TREE } from '../yard-world'


const FIRST = readDoc({
  revision: 4,
  stages: [
    staged('shape', 'done', block('choice', 'decision', { title: 'Members only', consequence: 'Visitors wait' })),
    staged('build', 'active', block('store', 'task', { title: 'The store', state: 'active' })),
  ],
})

const first = () => followed(undefined, FIRST)!

test('a first read gives the stages in their order, each with its blocks, at its revision', () => {
  const view = first()
  expect(view.branch).toBe('feat/shelf')
  expect(view.tree).toBe(TREE)
  expect(view.revision).toBe(4)
  expect(view.log).toBe('yard-log-1')
  expect(view.stages.map(each => each.id)).toEqual(['shape', 'build'])
  expect(view.stages[1]!.blocks.map(each => each.id)).toEqual(['store'])
})

test('a read since the revision shown replaces each changed block and stage in place', () => {
  const since = readDoc({
    revision: 6,
    since: 4,
    stages: [staged('build', 'active', block('store', 'task', { title: 'The store', state: 'done' }))],
  })
  const view = followed(first(), since)!
  expect(view.revision).toBe(6)
  expect(view.stages.map(each => each.id)).toEqual(['shape', 'build'])
  expect(view.stages[0]!.blocks.map(each => each.id)).toEqual(['choice'])
  expect(view.stages[1]!.blocks.map(each => each.id)).toEqual(['store'])
  expect(view.stages[1]!.blocks[0]!.version.body.state).toBe('done')
})

test('a changed stage keeps the blocks it held before', () => {
  const since = readDoc({ revision: 5, since: 4, stages: [staged('shape', 'dropped')] })
  const view = followed(first(), since)!
  expect(view.stages[0]!.version.body.status).toBe('dropped')
  expect(view.stages[0]!.blocks.map(each => each.id)).toEqual(['choice'])
})

test('a read since that brings a stage or a block the view does not hold asks for a whole read, which places it', () => {
  const view = first()
  expect(followed(view, readDoc({ revision: 5, since: 4, stages: [staged('build', 'active', block('result', 'note', { markdown: 'Built.' }))] }))).toBe(undefined)
  expect(followed(view, readDoc({ revision: 5, since: 4, stages: [staged('opened', 'active')] }))).toBe(undefined)
  // A stage opened after the last unplanned one, before a planned one, shows there once read whole.
  const read = readDoc({ revision: 5, stages: [staged('shape', 'done'), staged('opened', 'active'), staged('build', 'planned')] })
  expect(followed(undefined, read)!.stages.map(each => each.id)).toEqual(['shape', 'opened', 'build'])
})

test('a read of another branch, tree or Yard Log asks for a whole read', () => {
  const view = first()
  expect(followed(view, readDoc({ since: 4, branch: 'feat/other' }))).toBe(undefined)
  expect(followed(view, readDoc({ since: 4, tree: '/work/other' }))).toBe(undefined)
  expect(followed(view, readDoc({ since: 4, yardLog: { key: 'yard-log-2', closedBy: 'open' } }))).toBe(undefined)
})

test('a whole read of another branch starts the view over', () => {
  const other = readDoc({ branch: 'feat/other', revision: 2, stages: [staged('only', 'active')] })
  const view = followed(first(), other)!
  expect(view.branch).toBe('feat/other')
  expect(view.stages.map(each => each.id)).toEqual(['only'])
})

test('a branch with no Yard Log gives a view that says so, with its branch', () => {
  const view = followed(undefined, readDoc({ yardLog: { title: 'feat/new', branch: 'feat/new' }, branch: 'feat/new', stages: [], revision: 0 }))!
  expect(view.log).toBe(null)
  expect(view.branch).toBe('feat/new')
})

const ASKING = readDoc({
  revision: 7,
  stages: [
    staged(
      'shape',
      'active',
      block('readers', 'question', { prompt: 'Which readers?', header: 'Readers', options: [] }),
      block('go', 'approval', { title: 'Go ahead', markdown: 'All of it.' }),
      { ...block('old', 'question', { prompt: 'Old?', header: 'Old', options: [] }), answer: { labels: ['Yes'], channel: 'page' } },
    ),
  ],
  submissions: [{ agent: OWNER, open: [{ key: 's-1', state: 'open', blocks: ['k-go', 'k-readers', 'k-old'] }] }],
})

test('what waits on the person is each unanswered block of an open submission, in the order the submission holds them', () => {
  const view = followed(undefined, ASKING)!
  expect(waitingIn(view).map(each => each.id)).toEqual(['go', 'readers'])
})

test('open submissions sent in the same second wait in the order the Yard page lists them: by the revision each reached, then by key', () => {
  const at = '2026-10-22T09:00:00Z'
  const doc = readDoc({
    stages: [staged('shape', 'active', ...['a', 'b', 'c'].map(id => block(id, 'approval', { title: id, markdown: '' })))],
    submissions: [
      {
        agent: OWNER,
        open: [
          { key: 's-b', state: 'open', blocks: ['k-b'], sent: { at, revision: 3 } },
          { key: 's-c', state: 'open', blocks: ['k-c'], sent: { at, revision: 2 } },
          { key: 's-a', state: 'open', blocks: ['k-a'], sent: { at, revision: 3 } },
        ],
      },
    ],
  })
  expect(waitingIn(followed(undefined, doc)!).map(each => each.id)).toEqual(['c', 'a', 'b'])
})

test('nothing waits where no submission is open', () => {
  expect(waitingIn(first())).toEqual([])
})

test('the view keeps of each block only what the pane draws', () => {
  const read = readDoc({ stages: [staged('s', 'active', { ...block('n', 'note', { markdown: 'x' }), reached: 3, versionCount: 2 } as never)] })
  const kept = (followed(undefined, read) as PaneView).stages[0]!.blocks[0]!
  expect(Object.keys(kept).sort()).toEqual(['id', 'key', 'kind', 'version'])
})

test("the Yard page's loopback address is linked as localhost, which Claude Code Desktop links", () => {
  expect(linkOf('http://127.0.0.1:7411/#tree=%2Fw')).toBe('http://localhost:7411/#tree=%2Fw')
  expect(linkOf('https://yard.example/#x')).toBe('https://yard.example/#x')
})

test('a read since the revision shown that changed nothing gives the view shown, so the pane is not drawn again', () => {
  const view = first()
  expect(followed(view, readDoc({ revision: 4, since: 4, stages: [] }))).toBe(view)
  expect(followed(view, readDoc({ revision: 5, since: 4, stages: [] }))).not.toBe(view)
})

test("a whole read keeps the agent that owns each stage, which the stage in hand names", () => {
  expect(first().stages[1]!.owner).toEqual(OWNER)
})

test("where the read names no branch, the command's answer names the Yard Log by its title", () => {
  const view = followed(undefined, readDoc({ branch: '', yardLog: { key: 'yard-log-1', title: 'Shelf work', closedBy: 'open' } }))!
  expect(answerOf({ view, failure: null }, true, false)).toContain('The Yard page for Shelf work shows its Yard Log in full')
})
