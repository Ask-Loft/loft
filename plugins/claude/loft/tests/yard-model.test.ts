import { expect, test } from 'claude-code/testing'

import { askResultOf, feedbackIn, givenOf, planId, planPath, planTitle, questionBlocks, taskId, taskState } from '../hooks/adapter/asking/answers'
import { APPROVE, dialogOf, MORE, recordedOf, REJECT } from '../hooks/adapter/asking/dialog'
import { activeStage, lastUnplanned, waitingOf, whoOf, type Block } from '../hooks/adapter/log'
import { loftSubcommands } from '../hooks/adapter/events/shell'
import { failureOf } from '../hooks/adapter/run'
import { actionsOf, argumentsOf, commandOf, specOf, startedPage, TOOL_NAMES } from '../hooks/adapter/tools'
import { block, readDoc, stage } from './yard-world'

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
  expect(Object.keys(schema('yard_read').properties)).toEqual(['since', 'reports', 'tree'])
  expect(Object.keys(schema('yard_write').properties)).toEqual(['batch', 'basedOn', 'send', 'parent', 'tree'])
  expect(schema('yard_wait').required).toEqual(['submission'])
  expect(schema('yard_withdraw').required).toEqual(['submission'])
  expect(Object.keys(schema('yard_close').properties)).toEqual(['drop', 'tree'])
  expect(schema('yard_close').required).toEqual([])
  expect(Object.keys(schema('yard_published').properties)).toEqual(['branch', 'note', 'tree'])
  expect(Object.keys(schema('yard_assembly').properties)).toEqual([
    'action',
    'name',
    'base',
    'parent',
    'to',
    'reason',
    'url',
    'number',
    'state',
    'commit',
    'mergeCommit',
    'mergedAt',
    'task',
    'features',
    'requirements',
    'criteria',
    'parts',
    'tasks',
    'tree',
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
  expect(action.enum).toEqual(['start', 'back', 'pause', 'resume', 'pr', 'size', 'ship'])
  expect(argumentsOf('yard_assembly', { action: 'start', name: 'Shelf' })).toEqual({ args: { action: 'start', name: 'Shelf' } })
  expect(argumentsOf('yard_assembly', { action: 'launch' })).toEqual({
    fault: '`yard_assembly`: the field `action` must be one of `start`, `back`, `pause`, `resume`, `pr`, `size`, `ship`.',
  })
  expect(argumentsOf('yard_assembly', {})).toEqual({ fault: '`yard_assembly`: the field `action` is required.' })
  expect(commandOf('yard_assembly', { action: 'start', name: 'Shelf' }, main).args).toEqual(['assembly', 'start', '--name', 'Shelf', '--session', 's1'])
  expect(commandOf('yard_assembly', { action: 'start' }, main).args).toEqual(['assembly', 'start', '--session', 's1'])
})

test("yard_assembly offers the mod's actions that loft's report lists, and where it lists none, those of the reported protocol", () => {
  const enumOf = (actions: readonly string[]) =>
    (specOf('yard_assembly', actions).inputSchema as { properties: { action: { enum: string[] } } }).properties.action.enum
  const everyAction = ['start', 'back', 'pause', 'resume', 'run', 'pr', 'ship', 'check', 'brief', 'size']
  expect(actionsOf({ protocol: 7, assemblyActions: everyAction })).toEqual(['start', 'back', 'pause', 'resume', 'pr', 'size', 'ship'])
  expect(actionsOf({ protocol: 7, assemblyActions: ['start', 'back', 'pause', 'resume', 'run', 'pr', 'check', 'brief'] })).toEqual(['start', 'back', 'pause', 'resume', 'pr'])
  expect(actionsOf({ protocol: 7, assemblyActions: ['start', 'resume'] })).toEqual(['start', 'resume'])
  // A loft older than the list runs the actions its protocol brought, and no later one.
  expect(actionsOf({ protocol: 6 })).toEqual(['start', 'back', 'pause', 'resume', 'pr'])
  expect(actionsOf({ protocol: 7, assemblyActions: 'size' })).toEqual(['start', 'back', 'pause', 'resume', 'pr'])
  expect(enumOf(['start', 'back', 'pause', 'resume', 'pr'])).toEqual(['start', 'back', 'pause', 'resume', 'pr'])
  expect(enumOf(actionsOf({ protocol: 7, assemblyActions: everyAction }))).toEqual(['start', 'back', 'pause', 'resume', 'pr', 'size', 'ship'])
})

test('a yard_assembly call naming an action the loft lacks is refused, naming the field action and saying to bring loft up to date', () => {
  const older = ['start', 'back', 'pause', 'resume', 'pr']
  const lacking = "`yard_assembly`: the field `action` names `size`, which the `loft` this mod runs does not have; bring `loft` up to date with the mod."
  expect(argumentsOf('yard_assembly', { ...REACH }, older)).toEqual({ fault: lacking })
  expect(argumentsOf('yard_assembly', { action: 'SHIP' }, older)).toEqual({
    fault: "`yard_assembly`: the field `action` names `ship`, which the `loft` this mod runs does not have; bring `loft` up to date with the mod.",
  })
  expect(argumentsOf('yard_assembly', { action: 'launch' }, older)).toEqual({
    fault: '`yard_assembly`: the field `action` must be one of `start`, `back`, `pause`, `resume`, `pr`.',
  })
  expect(argumentsOf('yard_assembly', { action: 'pause' }, older)).toEqual({ args: { action: 'pause' } })
})

test("a run that loft refuses as a usage error says so with what loft printed on standard error, and never that its output could not be read", () => {
  const usage = "error: unrecognized subcommand 'ship'\n\nUsage: loft yard assembly <COMMAND>\n\nFor more information, try '--help'.\n"
  const refused = failureOf({ exitCode: 2, stderr: usage, printed: 0 })
  expect(refused).toBe(
    "loft refused the call's usage: error: unrecognized subcommand 'ship'\n\nUsage: loft yard assembly <COMMAND>\n\nFor more information, try '--help'. Bring `loft` up to date with the mod.",
  )
  expect(refused).not.toMatch(/could not be read as a document/)
  const unexpected = failureOf({ exitCode: 2, stderr: "error: unexpected argument '--base' found\n", printed: 0 })
  expect(unexpected).toBe("loft refused the call's usage: error: unexpected argument '--base' found Bring `loft` up to date with the mod.")
  const missing = failureOf({ exitCode: 2, stderr: "error: a value is required for '--to <TO>' but none was supplied\n", printed: 0 })
  expect(missing).toBe("loft refused the call's usage: error: a value is required for '--to <TO>' but none was supplied")
  expect(failureOf({ exitCode: 2, stderr: '', printed: 0 })).toBe("loft refused the call's usage, and printed nothing on standard error")
})

test("yard_assembly's start takes an optional base, the branch the Assembly's branch was cut from, and runs the start with --base naming it", () => {
  const main = { session: 's1' }
  const based = { action: 'start', base: 'feat/shelf' }
  expect(argumentsOf('yard_assembly', based)).toEqual({ args: based })
  expect(argumentsOf('yard_assembly', { action: 'start', base: 7 })).toEqual({ fault: '`yard_assembly`: the field `base` must be a string.' })
  expect(commandOf('yard_assembly', based, main).args).toEqual(['assembly', 'start', '--base', 'feat/shelf', '--session', 's1'])
  // Without a base the start reads it from git, else from the mod's `baseBranch` setting.
  expect(commandOf('yard_assembly', { action: 'start' }, main).args).not.toContain('--base')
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

test("yard_assembly start takes a parent, `<branch>:<task id>`, naming the main's branch and its task, and runs loft yard assembly start --parent", () => {
  const args = { action: 'start', parent: 'feat/shelf:shelf-north', tree: '/work/north' }
  expect(argumentsOf('yard_assembly', args)).toEqual({ args })
  expect(argumentsOf('yard_assembly', { action: 'start', parent: 7 })).toEqual({ fault: '`yard_assembly`: the field `parent` must be a string.' })
  expect(commandOf('yard_assembly', args, { session: 's1', tree: '/work/north' }).args).toEqual([
    'assembly',
    'start',
    '--parent',
    'feat/shelf:shelf-north',
    '--session',
    's1',
    '--tree',
    '/work/north',
  ])
})

test('yard_assembly pr with a task records, from the main, the merge of the sub-assembly the task names', () => {
  const merged = { action: 'pr', url: 'https://forge.example/pull/9', number: 9, state: 'merged', mergeCommit: 'm9', task: 'shelf-north' }
  expect(argumentsOf('yard_assembly', merged)).toEqual({ args: merged })
  expect(argumentsOf('yard_assembly', { ...merged, task: 3 })).toEqual({ fault: '`yard_assembly`: the field `task` must be a string.' })
  expect(commandOf('yard_assembly', merged, { session: 's1' }).args).toEqual([
    'assembly',
    'pr',
    '--url',
    'https://forge.example/pull/9',
    '--number',
    '9',
    '--state',
    'merged',
    '--merge-commit',
    'm9',
    '--task',
    'shelf-north',
    '--session',
    's1',
  ])
})

/** A `yard_assembly` size call with the reach an agent estimates. */
const REACH = { action: 'size', features: 2, requirements: 9, criteria: 30, parts: 3, tasks: 7 }
const FIGURES = ['features', 'requirements', 'criteria', 'parts', 'tasks']

test('yard_assembly size runs loft yard assembly size with the Features, Requirements, criteria, parts and tasks the agent estimates', () => {
  expect(argumentsOf('yard_assembly', REACH)).toEqual({ args: REACH })
  expect(commandOf('yard_assembly', REACH, { session: 's1' }).args).toEqual([
    'assembly',
    'size',
    '--features',
    '2',
    '--requirements',
    '9',
    '--criteria',
    '30',
    '--parts',
    '3',
    '--tasks',
    '7',
    '--session',
    's1',
  ])
  const schema = specOf('yard_assembly').inputSchema as { properties: Record<string, { type: string }> }
  for (const figure of FIGURES) expect(schema.properties[figure]?.type).toBe('integer')
})

test('a yard_assembly size that leaves out one of its five figures, or gives one that is no whole number, is refused naming it', () => {
  for (const figure of FIGURES) {
    expect(argumentsOf('yard_assembly', { ...REACH, [figure]: undefined })).toEqual({
      fault: `\`yard_assembly\`: the field \`${figure}\` is required with the action \`size\`.`,
    })
    expect(argumentsOf('yard_assembly', { ...REACH, [figure]: 1.5 })).toEqual({
      fault: `\`yard_assembly\`: the field \`${figure}\` must be a whole number of 0 or more.`,
    })
  }
})

test('yard_assembly ship runs loft yard assembly ship, which takes no field beside the action', () => {
  expect(argumentsOf('yard_assembly', { action: 'ship' })).toEqual({ args: { action: 'ship' } })
  expect(commandOf('yard_assembly', { action: 'ship' }, { session: 's1' }).args).toEqual(['assembly', 'ship', '--session', 's1'])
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
  for (const action of ['start', 'pause', 'resume', 'ship']) expect(fault({ action })).toBeUndefined()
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
  // A sub-assembly's start gives its page as any Assembly's does.
  const parent = { key: 'yard-log-main', branch: 'feat/shelf', task: 'k-shelf-north' }
  expect(startedPage({ outcome: 'started', parent, page: { available: true, port: 7411, url } })).toBe(url)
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

test("yard_write's parent opens a wave's Yard Log with `--parent <branch>:<stage id>`", () => {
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
