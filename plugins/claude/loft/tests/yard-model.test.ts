import { expect, test } from 'claude-code/testing'

import { askResultOf, feedbackIn, givenOf, planId, planPath, planTitle, questionBlocks, taskId, taskState } from '../hooks/adapter/asking/answers'
import { APPROVE, dialogOf, MORE, recordedOf, REJECT } from '../hooks/adapter/asking/dialog'
import { activeStage, lastUnplanned, waitingOf, whoOf, type Block } from '../hooks/adapter/log'
import { loftSubcommands } from '../hooks/adapter/events/shell'
import { argumentsOf as argumentsUnder, commandOf, specOf as specUnder, startedPage, TOOL_NAMES, type ToolName } from '../hooks/adapter/tools'
import { block, readDoc, stage } from './yard-world'

// A test that names no protocol means protocol 7, under which the tools take every field.
const argumentsOf = (name: ToolName, e: Record<string, unknown>, protocol = 7) => argumentsUnder(name, e, protocol)
const specOf = (name: ToolName, protocol = 7) => specUnder(name, protocol)

const ASKED = [
  {
    question: 'Which readers does the change serve?',
    header: 'Readers',
    multiSelect: false,
    options: [
      { label: 'Members (Recommended)', description: 'Readers who hold a card' },
      { label: 'Visitors (Recommended)', description: '' },
    ],
  },
  {
    question: 'Which shelves?',
    header: 'Shelves',
    multiSelect: true,
    options: [
      { label: 'North (Recommended)', description: 'n' },
      { label: 'South (Recommended)', description: 's' },
      { label: 'East', description: 'e' },
    ],
  },
]

test('each question becomes a question block with its prompt, header, options and whether it takes more than one', () => {
  const blocks = questionBlocks(ASKED, ['ask-r1-1', 'ask-r1-2'], 'shape')
  expect(blocks[0]).toEqual({
    id: 'ask-r1-1',
    kind: 'question',
    stage: 'shape',
    prompt: 'Which readers does the change serve?',
    header: 'Readers',
    multiple: false,
    ownWords: true,
    options: [
      { label: 'Members', detail: 'Readers who hold a card', recommended: true },
      { label: 'Visitors', recommended: false },
    ],
  })
  expect(blocks[1]!.multiple).toBe(true)
})

test('a question that takes one option recommends only its first option marked recommended, and drops the words from every label', () => {
  const [one] = questionBlocks(ASKED, ['a', 'b'], 's')
  expect(one!.options.map(option => [option.label, option.recommended])).toEqual([
    ['Members', true],
    ['Visitors', false],
  ])
})

test('a question that takes more than one option recommends each option marked recommended', () => {
  const [, many] = questionBlocks(ASKED, ['a', 'b'], 's')
  expect(many!.options.map(option => option.recommended)).toEqual([true, true, false])
})

test('answers given on the page reach the agent by the labels it wrote, with words as written and the notes', () => {
  const answered = new Map<string, Block>([
    ['k1', { ...block('ask-r1-1', 'question', {}), key: 'k1', answer: { labels: ['Members'], notes: 'for now', channel: 'page' } }],
    ['k2', { ...block('ask-r1-2', 'question', {}), key: 'k2', answer: { labels: ['North', 'East'], words: 'and the attic', channel: 'page' } }],
  ])
  expect(askResultOf(ASKED, answered, ['ask-r1-1', 'ask-r1-2'])).toEqual({
    questions: ASKED,
    answers: {
      'Which readers does the change serve?': 'Members (Recommended)',
      'Which shelves?': 'North (Recommended), East, and the attic',
    },
    annotations: { 'Which readers does the change serve?': { notes: 'for now' } },
  })
})

test('answers given in the terminal are recorded by their labels without the recommendation, and anything else as the words typed', () => {
  const given = givenOf(ASKED, ['ask-r1-1', 'ask-r1-2'], {
    answers: { 'Which readers does the change serve?': 'Members (Recommended)', 'Which shelves?': 'Somewhere else' },
    annotations: { 'Which readers does the change serve?': { notes: ' later ' } },
  })
  expect(given).toEqual([
    { block: 'ask-r1-1', labels: ['Members'], notes: 'later' },
    { block: 'ask-r1-2', words: 'Somewhere else' },
  ])
})

test('a plan is titled by its first heading, or by its file where it has none, and its file names its block', () => {
  expect(planTitle('Intro\n\n## Build the shelf\nSteps', '/p/plans/shelf.md')).toBe('Build the shelf')
  expect(planTitle('No heading here', '/p/plans/groovy-plan.md')).toBe('groovy-plan')
  expect(planId('/p/plans/Groovy_Plan.md', 'plan-r3')).toBe('plan-groovy-plan')
  expect(planId(undefined, 'plan-r3')).toBe('plan-r3')
})

test("a plan keeps its file's path relative to the tree, and none for a file outside it", () => {
  expect(planPath('/work/shelf', '/work/shelf/docs/plans/shelf.md')).toBe('docs/plans/shelf.md')
  expect(planPath('/work/shelf/', '/work/shelf/plan.md')).toBe('plan.md')
  expect(planPath('/work/shelf', '/home/reader/.claude/plans/shelf.md')).toBeUndefined()
  expect(planPath('/work/shelf', '/work/shelf-2/plan.md')).toBeUndefined()
  expect(planPath('/work/shelf', '/work/shelf/../elsewhere/plan.md')).toBeUndefined()
  expect(planPath(undefined, '/work/shelf/plan.md')).toBeUndefined()
  expect(planPath('/work/shelf', undefined)).toBeUndefined()
})

test('the feedback typed with a rejection is read from what Claude Code gives the agent', () => {
  expect(feedbackIn("The user doesn't want to proceed. the user said: split it in two")).toBe('split it in two')
  expect(feedbackIn('Rejected.')).toBeUndefined()
})

test("a task's block id is made of the task's id and its agent, and its states follow the task's", () => {
  const main = whoOf({ session: '5F1C9A7E-0b2d-4c11-9e3a-77aa01c2d3e4' })
  expect(taskId('3', main)).toBe('task-5f1c9a7e-3')
  const sub = { session: '5f1c9a7e-0b2d', agent: { id: 'a9f2', type: 'Explore' } }
  expect(taskId('3', whoOf(sub))).toBe('task-a9f2-3')
  expect(taskId('1', whoOf({ session: 'b7d00e11-cleared' }))).not.toBe(taskId('1', main))
  expect(['pending', 'in_progress', 'completed', 'deleted'].map(taskState)).toEqual(['open', 'active', 'done', 'dropped'])
})

const question = (id: string, options: number) =>
  block(id, 'question', {
    prompt: `Pick for ${id}?`,
    header: 'A header longer than twelve',
    multiple: false,
    options: Array.from({ length: options }, (_, n) => ({ label: `O${n + 1}`, detail: `d${n + 1}`, recommended: n === 0 })),
  })

test('a dialog asks at most four blocks, in the order the submission holds them, with prompt, header and option details', () => {
  const dialog = dialogOf([1, 2, 3, 4, 5].map(n => question(`q${n}`, 2)), {})!
  expect(dialog.questions.map(each => each.question)).toEqual(['Pick for q1?', 'Pick for q2?', 'Pick for q3?', 'Pick for q4?'])
  expect(dialog.questions[0]).toEqual({
    question: 'Pick for q1?',
    header: 'A header lon',
    multiSelect: false,
    options: [
      { label: 'O1 (Recommended)', description: 'd1' },
      { label: 'O2', description: 'd2' },
    ],
  })
})

test('a question with more than four options left shows the next three and More options, and four or fewer all of them', () => {
  const long = question('q1', 6)
  const first = dialogOf([long], {})!
  expect(first.questions[0]!.options.map(option => option.label)).toEqual(['O1 (Recommended)', 'O2', 'O3', MORE])
  const { given, paging } = recordedOf(first, { answers: { 'Pick for q1?': MORE } }, {})
  expect(given).toEqual([])
  const second = dialogOf([long], paging)!
  expect(second.questions[0]!.options.map(option => option.label)).toEqual(['O4', 'O5', 'O6'])
})

test('a question that takes more than one option, asked over two dialogs, records the options chosen in each', () => {
  const many = { ...question('q1', 6), version: { body: { ...question('q1', 6).version.body, multiple: true } } }
  const first = dialogOf([many], {})!
  const after = recordedOf(first, { answers: { 'Pick for q1?': `O2, ${MORE}` } }, {})
  const second = dialogOf([many], after.paging)!
  expect(recordedOf(second, { answers: { 'Pick for q1?': 'O5' } }, after.paging).given).toEqual([{ block: 'q1', labels: ['O2', 'O5'] }])
})

test('an approval or a plan is asked by its title, with Approve and Reject, and the notes or words of a rejection are its reason', () => {
  const plan = block('plan-shelf', 'plan', { title: 'Build the shelf', markdown: '# Build' })
  const approval = block('ship', 'approval', { title: 'Ship it?', markdown: '' })
  const other = block('other', 'approval', { title: 'Other?', markdown: '' })
  const dialog = dialogOf([plan, approval, other], {})!
  expect(dialog.questions.map(each => [each.question, each.header, each.options.map(option => option.label)])).toEqual([
    ['Build the shelf', 'Plan', [APPROVE, REJECT]],
    ['Ship it?', 'Approval', [APPROVE, REJECT]],
    ['Other?', 'Approval', [APPROVE, REJECT]],
  ])
  const answered = recordedOf(
    dialog,
    { answers: { 'Build the shelf': APPROVE, 'Ship it?': REJECT, 'Other?': 'not this week' }, annotations: { 'Ship it?': { notes: 'too soon' } } },
    {},
  )
  expect(answered.given).toEqual([
    { block: 'plan-shelf', verdict: 'approved' },
    { block: 'ship', verdict: 'rejected', reason: 'too soon' },
    { block: 'other', verdict: 'rejected', reason: 'not this week' },
  ])
})

test("a dialog for a subagent's submission names the subagent", () => {
  const dialog = dialogOf([question('q1', 2)], {}, 'subagent Explore a9')!
  expect(dialog.questions[0]!.question).toBe('Pick for q1? (subagent Explore a9)')
})

test("the active stage is the agent's own: a subagent's stage is not the main agent's", () => {
  const doc = readDoc({
    stages: [
      stage('shape', 'active', { session: 's1' }),
      stage('dig', 'active', { session: 's1', agent: 'a9', agentType: 'Explore' }),
      stage('later', 'planned', null),
    ],
  })
  expect(activeStage(doc, { sessions: ['s1'] })?.id).toBe('shape')
  expect(activeStage(doc, { sessions: ['s1'], agent: 'a9' })?.id).toBe('dig')
  expect(activeStage(doc, { sessions: ['s2'] })).toBeUndefined()
  expect(activeStage(doc, { sessions: ['s2', 's1'] })?.id).toBe('shape')
  expect(lastUnplanned(doc)?.id).toBe('dig')
})

test('the blocks of a submission that still wait are those not yet answered or decided', () => {
  const asked = { ...question('q1', 2), key: 'k1' }
  const answered = { ...question('q2', 2), key: 'k2', answer: { labels: ['O1'] } }
  const doc = readDoc({
    stages: [{ ...stage('shape', 'active', { session: 's1' }), blocks: [asked, answered] }],
    submissions: [{ agent: { session: 's1' }, open: [{ key: 'sub', blocks: ['k1', 'k2'], state: 'open' }] }],
  })
  expect(waitingOf(doc, 'sub').map(each => each.id)).toEqual(['q1'])
})

test('a shell command names the loft subcommands it runs by name, by path or through a variable it sets', () => {
  expect(loftSubcommands('loft check --fail-on warning && loft fmt --check')).toEqual(['check', 'fmt'])
  expect(loftSubcommands('./target/debug/loft reconcile --format json')).toEqual(['reconcile'])
  expect(loftSubcommands('L=/usr/local/bin/loft; "$L" status --base develop')).toEqual(['status'])
  expect(loftSubcommands('LOFT_TELEMETRY=off loft yard read')).toEqual(['yard'])
})

test('a subcommand is never taken from quoted text, a heredoc, or a word that is not one of loft', () => {
  expect(loftSubcommands('echo "loft check"')).toEqual([])
  expect(loftSubcommands("git commit -m 'loft publish'")).toEqual([])
  expect(loftSubcommands("cat <<'EOF'\nloft publish\nEOF\nloft verify")).toEqual(['verify'])
  expect(loftSubcommands('loft frobnicate')).toEqual([])
  expect(loftSubcommands('cargo run -q -p loft-cli -- check')).toEqual([])
})

test("each of Yard's seven tools has a JSON schema of its input", () => {
  expect(TOOL_NAMES).toEqual(['yard_read', 'yard_write', 'yard_wait', 'yard_withdraw', 'yard_close', 'yard_published', 'yard_assembly'])
  const schema = (name: (typeof TOOL_NAMES)[number]) => specOf(name).inputSchema as { properties: object; required: string[] }
  expect(Object.keys(schema('yard_read').properties)).toEqual(['since', 'reports', 'tree', 'branch'])
  expect(Object.keys(schema('yard_write').properties)).toEqual(['batch', 'basedOn', 'send', 'parent', 'tree', 'branch'])
  expect(schema('yard_wait').required).toEqual(['submission'])
  expect(schema('yard_withdraw').required).toEqual(['submission'])
  expect(Object.keys(schema('yard_close').properties)).toEqual(['drop', 'tree', 'branch'])
  expect(schema('yard_close').required).toEqual([])
  expect(Object.keys(schema('yard_published').properties)).toEqual(['branch', 'note', 'tree'])
  expect(Object.keys(schema('yard_assembly').properties)).toEqual([
    'action',
    'name',
    'to',
    'reason',
    'url',
    'number',
    'state',
    'commit',
    'mergeCommit',
    'mergedAt',
    'tree',
    'branch',
  ])
  expect(schema('yard_assembly').required).toEqual(['action'])
})

test("yard_close takes an optional drop, which runs loft yard close --drop with the person's reason", () => {
  const main = { session: 's1' }
  expect(argumentsOf('yard_close', { drop: 'No longer wanted.' })).toEqual({ args: { drop: 'No longer wanted.' } })
  expect(argumentsOf('yard_close', { drop: true })).toEqual({ fault: '`yard_close`: the field `drop` must be a string.' })
  expect(commandOf('yard_close', { drop: 'No longer wanted.' }, main).args).toEqual(['close', '--drop', 'No longer wanted.', '--session', 's1'])
  expect(commandOf('yard_close', {}, main).args).toEqual(['close', '--session', 's1'])
})

test('yard_assembly pr runs loft yard assembly pr with the pull request as the forge gave it', () => {
  const main = { session: 's1' }
  const merged = { action: 'pr', url: 'https://forge.example/pull/7', number: 7, state: 'merged', mergeCommit: 'm1', mergedAt: '2026-01-02T00:00:00Z' }
  expect(argumentsOf('yard_assembly', merged)).toEqual({ args: merged })
  expect(argumentsOf('yard_assembly', { action: 'pr', number: '7' })).toEqual({ fault: '`yard_assembly`: the field `number` must be a whole number of 0 or more.' })
  expect(commandOf('yard_assembly', merged, main).args).toEqual([
    'assembly',
    'pr',
    '--url',
    'https://forge.example/pull/7',
    '--number',
    '7',
    '--state',
    'merged',
    '--merge-commit',
    'm1',
    '--merged-at',
    '2026-01-02T00:00:00Z',
    '--session',
    's1',
  ])
  const open = { action: 'pr', url: 'https://forge.example/pull/7', number: 7, state: 'open', commit: 'c1' }
  expect(commandOf('yard_assembly', open, main).args).toEqual([
    'assembly',
    'pr',
    '--url',
    'https://forge.example/pull/7',
    '--number',
    '7',
    '--state',
    'open',
    '--commit',
    'c1',
    '--session',
    's1',
  ])
})

test('yard_assembly takes an action, and start runs loft yard assembly start with the name it is given', () => {
  const main = { session: 's1' }
  const action = (specOf('yard_assembly').inputSchema as { properties: { action: { enum: string[] } } }).properties.action
  expect(action.enum).toEqual(['start', 'back', 'pause', 'resume', 'pr'])
  expect(argumentsOf('yard_assembly', { action: 'start', name: 'Shelf' })).toEqual({ args: { action: 'start', name: 'Shelf' } })
  expect(argumentsOf('yard_assembly', { action: 'launch' })).toEqual({
    fault: '`yard_assembly`: the field `action` must be one of `start`, `back`, `pause`, `resume`, `pr`.',
  })
  expect(argumentsOf('yard_assembly', {})).toEqual({ fault: '`yard_assembly`: the field `action` is required.' })
  expect(commandOf('yard_assembly', { action: 'start', name: 'Shelf' }, main).args).toEqual(['assembly', 'start', '--name', 'Shelf', '--session', 's1'])
  expect(commandOf('yard_assembly', { action: 'start' }, main).args).toEqual(['assembly', 'start', '--session', 's1'])
})

test('yard_assembly back runs loft yard assembly back with the station and the reason the person gave', () => {
  const main = { session: 's1' }
  const args = { action: 'back', to: 'specify', reason: 'The plan misses the import.' }
  expect(argumentsOf('yard_assembly', args)).toEqual({ args })
  expect(argumentsOf('yard_assembly', { action: 'back', to: 2 })).toEqual({ fault: '`yard_assembly`: the field `to` must be a string.' })
  expect(commandOf('yard_assembly', args, main).args).toEqual([
    'assembly',
    'back',
    '--to',
    'specify',
    '--reason',
    'The plan misses the import.',
    '--session',
    's1',
  ])
})

test('yard_assembly pause and resume run loft yard assembly pause, with the reason the person gave, and resume', () => {
  const main = { session: 's1' }
  const pause = { action: 'pause', reason: 'Lunch first.' }
  expect(argumentsOf('yard_assembly', pause)).toEqual({ args: pause })
  expect(commandOf('yard_assembly', pause, main).args).toEqual(['assembly', 'pause', '--reason', 'Lunch first.', '--session', 's1'])
  expect(commandOf('yard_assembly', { action: 'pause' }, main).args).toEqual(['assembly', 'pause', '--session', 's1'])
  expect(commandOf('yard_assembly', { action: 'resume' }, main).args).toEqual(['assembly', 'resume', '--session', 's1'])
})

test('a yard_assembly call that leaves out a field its action needs is refused, naming the field and the action', () => {
  const fault = (args: Record<string, unknown>) => {
    const checked = argumentsOf('yard_assembly', args)
    return 'fault' in checked ? checked.fault : undefined
  }
  expect(fault({ action: 'back', reason: 'Too slow.' })).toBe('`yard_assembly`: the field `to` is required with the action `back`.')
  expect(fault({ action: 'back', to: 'build' })).toBe('`yard_assembly`: the field `reason` is required with the action `back`.')
  const pull = { action: 'pr', url: 'https://forge.example/pull/7', number: 7, state: 'closed' }
  expect(fault(pull)).toBeUndefined()
  for (const field of ['url', 'number', 'state']) {
    expect(fault({ ...pull, [field]: undefined })).toBe(`\`yard_assembly\`: the field \`${field}\` is required with the action \`pr\`.`)
  }
  for (const action of ['start', 'pause', 'resume']) expect(fault({ action })).toBeUndefined()
})

test('a pull request is recorded open with the commit pushed to it and merged with its merge commit, its state taken in any case', () => {
  const pull = { action: 'pr', url: 'https://forge.example/pull/7', number: 7 }
  expect(argumentsOf('yard_assembly', { ...pull, state: 'open' })).toEqual({
    fault: '`yard_assembly`: the field `commit` is required with the action `pr` and the state `open`.',
  })
  expect(argumentsOf('yard_assembly', { ...pull, state: 'MERGED', commit: 'c1' })).toEqual({
    fault: '`yard_assembly`: the field `mergeCommit` is required with the action `pr` and the state `merged`.',
  })
  expect(argumentsOf('yard_assembly', { ...pull, state: 'OPEN', commit: 'c1' })).toEqual({ args: { ...pull, state: 'open', commit: 'c1' } })
  expect(argumentsOf('yard_assembly', { ...pull, state: 'draft' })).toEqual({
    fault: '`yard_assembly`: the field `state` must be one of `open`, `closed`, `merged`.',
  })
})

test("a started Assembly's page is the address its start gives, where a page server serves it", () => {
  const url = 'http://127.0.0.1:7411/#tree=%2Fwork%2Fshelf&branch=feat%2Fshelf'
  expect(startedPage({ outcome: 'started', page: { available: true, port: 7411, url } })).toBe(url)
  expect(startedPage({ outcome: 'started', page: { available: false, port: 7411 } })).toBeUndefined()
  expect(startedPage({ outcome: 'refused', page: { available: true, port: 7411, url } })).toBeUndefined()
  expect(startedPage(undefined)).toBeUndefined()
})

test('an input that does not match its schema names the field at fault', () => {
  expect(argumentsOf('yard_read', { since: -1 })).toEqual({ fault: '`yard_read`: the field `since` must be a whole number of 0 or more.' })
  expect(argumentsOf('yard_write', { batch: 'x' })).toEqual({ fault: '`yard_write`: the field `batch` must be a list of objects.' })
  expect(argumentsOf('yard_wait', {})).toEqual({ fault: '`yard_wait`: the field `submission` is required.' })
  expect(argumentsOf('yard_close', { force: true })).toEqual({ fault: '`yard_close` takes no field `force`.' })
  expect(argumentsOf('yard_read', { tool: 'mcp__loft__yard_read', tool_use_id: 't', since: 2 })).toEqual({ args: { since: 2 } })
})

test("each tool runs its loft yard command with the caller's session and, for a subagent, its id and type", () => {
  const main = { session: 's1' }
  const sub = { session: 's1', agent: { id: 'a9', type: 'Explore' } }
  expect(commandOf('yard_read', { since: 3 }, main).args).toEqual(['read', '--since', '3', '--mark-read', '--session', 's1'])
  expect(commandOf('yard_write', { batch: [{ id: 'x' }], send: true, basedOn: 4 }, sub)).toEqual({
    args: ['write', '--input', '-', '--send', '--based-on', '4', '--session', 's1', '--agent', 'a9', '--agent-type', 'Explore'],
    stdin: '[{"id":"x"}]',
  })
  expect(commandOf('yard_published', { branch: 'feat/x', note: 'n' }, main).args).toEqual(['published', '--branch', 'feat/x', '--note', 'n', '--session', 's1'])
})

test('each tool but yard_published takes an optional branch, the one its worktree is to be on', () => {
  for (const name of TOOL_NAMES.filter(each => each !== 'yard_published')) {
    const { properties, required } = specOf(name).inputSchema as { properties: Record<string, { type: string; description: string }>; required: string[] }
    expect(properties.branch?.type).toBe('string')
    expect(properties.branch?.description).toContain('is refused')
    expect(required).not.toContain('branch')
  }
  const published = specOf('yard_published').inputSchema as { properties: Record<string, { description: string }>; required: string[] }
  expect(published.properties.branch?.description).toBe('The branch whose Yard Log the merge brought into the base branch.')
  expect(published.required).toContain('branch')
})

test('before protocol 7 no tool offers the optional branch or parent, and yard_published still requires the branch merged', () => {
  const offering = (field: string, protocol: number) =>
    TOOL_NAMES.filter(name => field in (specOf(name, protocol).inputSchema as { properties: object }).properties)
  for (const protocol of [1, 6]) {
    expect(offering('branch', protocol)).toEqual(['yard_published'])
    expect(offering('parent', protocol)).toEqual([])
    expect(offering('tree', protocol)).toEqual(TOOL_NAMES)
    expect(specOf('yard_published', protocol)).toEqual(specOf('yard_published', 7))
  }
  expect(offering('branch', 7)).toEqual(TOOL_NAMES)
  expect(offering('parent', 7)).toEqual(['yard_write'])
})

test('before protocol 7 a call that names the optional branch or parent is refused naming the field, and yard_published takes its branch', () => {
  const inputs: Partial<Record<ToolName, Record<string, unknown>>> = { yard_write: { batch: [] }, yard_wait: { submission: 's' }, yard_withdraw: { submission: 's' }, yard_assembly: { action: 'pause' } }
  for (const name of TOOL_NAMES.filter(each => each !== 'yard_published')) {
    const input = { ...inputs[name], branch: 'feat/press' }
    expect(argumentsOf(name, input, 6)).toEqual({ fault: `\`${name}\` takes no field \`branch\`.` })
    expect(argumentsOf(name, input, 7)).toEqual({ args: input })
  }
  const write = { batch: [], parent: 'feat/product:w4' }
  expect(argumentsOf('yard_write', write, 6)).toEqual({ fault: '`yard_write` takes no field `parent`.' })
  expect(argumentsOf('yard_write', write, 7)).toEqual({ args: write })
  expect(argumentsOf('yard_published', { branch: 'feat/shelf' }, 6)).toEqual({ args: { branch: 'feat/shelf' } })
  expect(argumentsOf('yard_published', {}, 6)).toEqual({ fault: '`yard_published`: the field `branch` is required.' })
})

test('a caller names the branch after the tree, and either alone', () => {
  const main = { session: 's1' }
  expect(commandOf('yard_close', {}, { ...main, tree: '/work/press', branch: 'feat/press' }).args).toEqual([
    'close',
    '--session',
    's1',
    '--tree',
    '/work/press',
    '--branch',
    'feat/press',
  ])
  expect(commandOf('yard_close', {}, { ...main, branch: 'feat/press' }).args).toEqual(['close', '--session', 's1', '--branch', 'feat/press'])
  expect(commandOf('yard_close', {}, main).args).not.toContain('--branch')
})

test("yard_write's parent names the parent of a wave with `--parent <branch>:<stage id>`", () => {
  const { args } = commandOf('yard_write', { batch: [{ id: 'x' }], parent: 'feat/product:w4' }, { session: 's1' })
  expect(args).toEqual(['write', '--input', '-', '--parent', 'feat/product:w4', '--session', 's1'])
  expect(argumentsOf('yard_write', { batch: [], parent: 4 })).toEqual({ fault: '`yard_write`: the field `parent` must be a string.' })
})

test('Reject with no notes typed records the block as rejected with no reason', () => {
  const approval = block('ship', 'approval', { title: 'Ship it?', markdown: '' })
  const dialog = dialogOf([approval], {})!
  const answered = recordedOf(dialog, { answers: { 'Ship it?': REJECT }, annotations: { 'Ship it?': { notes: '  ' } } }, {})
  expect(answered.given).toEqual([{ block: 'ship', verdict: 'rejected' }])
})
