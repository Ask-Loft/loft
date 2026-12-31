// The world beneath Yard Client's hooks, answered from memory: `loft yard` as the plugin's
// `loftCommand` runs it, the page server's events and beat, the token file, the host's dialogs and
// tools. Each run, post and dialog is recorded for the tests to read.

import { mock, test } from 'claude-code/testing'

import { idOf, type Block, type Stage } from '../hooks/adapter/log'

type Body = Extract<Parameters<typeof test>[1], (...args: never[]) => unknown>
export type Engine = Parameters<Body>[0]
export type On = Parameters<Body>[1]

export const TREE = '/work/shelf'
export const HOME = '/home/reader'
export const SESSION = 'session-1'
export const PAGE = 'http://127.0.0.1:7411/#tree=%2Fwork%2Fshelf&branch=feat%2Fshelf'
/** Yard's tools, as Yard Client registers them. */
export const TOOLS = ['yard_read', 'yard_write', 'yard_wait', 'yard_withdraw', 'yard_close', 'yard_published']
/** The actions of `loft yard assembly`, as `loft yard protocol` of this `loft` lists them. */
export const ASSEMBLY_ACTIONS = ['start', 'back', 'pause', 'resume', 'run', 'pr', 'ship', 'check', 'brief', 'size']
/** What `loft yard protocol` reports of a working tree that does not use Loft. */
export const OUTSIDE = { usesLoft: false }
/** A directory of a repository that does not use Loft. */
export const PLAIN = '/work/plain'

/**
 * What Claude Code's built-in guard refuses to run a mod's command with, in an argument or on its
 * standard input: the name of one of its settings files, as Claude Code 2.1.358 was seen to.
 */
export const GUARDED = /\.claude[\\/]+(?:settings(?:\.local)?|cowork_settings|keybindings)\.json/i

type Doc = Record<string, unknown>

/** A block as `loft yard` documents give it. */
export function block(id: string, kind: string, body: Record<string, unknown>): Block {
  return { id, key: `k-${id}`, kind, version: { body } }
}

/** A stage with its owner, holding no blocks. */
export function stage(id: string, status: string, owner: Stage['owner']): Stage {
  return { ...block(id, 'stage', { title: `Stage ${id}`, goal: '', status }), owner, blocks: [] }
}

/** The session's main agent, as it owns a stage or sends a submission. */
export const OWNER = { host: 'claude-code', session: SESSION }

/** The surfaces Claude Code draws a pane on. */
export const SURFACES = ['terminal', 'desktop', 'vscode', 'mobile'] as const

/** A stage the main agent owns, holding `blocks`. */
export function staged(id: string, status: string, ...blocks: Block[]) {
  return { ...stage(id, status, OWNER), blocks }
}

/** A stage the main agent owns, with its goal, holding `blocks`. */
export function goaled(id: string, status: string, goal: string, ...blocks: Block[]) {
  const held = staged(id, status, ...blocks)
  return { ...held, version: { body: { ...held.version.body, goal } } }
}

/** A `loft yard read` document of an open Yard Log, with these fields over it. */
export function readDoc(fields: Doc = {}): Doc {
  return {
    schema: 'loft-yard-read/1',
    outcome: 'read',
    errors: [],
    tree: TREE,
    commonDir: `${TREE}/.git`,
    branch: 'feat/shelf',
    revision: 4,
    lastRead: 4,
    ignored: false,
    page: { available: true, port: 7411, url: PAGE },
    yardLog: { key: 'yard-log-1', title: 'feat/shelf', closedBy: 'open' },
    stages: [],
    submissions: [],
    ...fields,
  }
}

/** A promise resolved from outside. */
export function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>(settle => (resolve = settle))
  return { promise, resolve }
}

const sameActor = (actor: unknown, session: string | undefined, agent: string | undefined) => {
  const named = (actor ?? {}) as { session?: string; agent?: string }
  return named.session === session && (named.agent ?? undefined) === agent
}

/**
 * The briefing `loft yard read --context` adds for the caller `argv` names, as loft works it out:
 * the working stage is the one stage of the caller's active assigned tasks, else its own active
 * stage, else its session's main agent's.
 */
export function briefingOf(doc: Doc, argv: readonly string[]): Doc {
  const session = flagOf(argv, '--session')
  const agent = flagOf(argv, '--agent')
  const stages = (doc.stages ?? []) as Stage[]
  const tasks = stages.flatMap(each => (each.blocks ?? [])
    .filter(held => held.kind === 'task' && sameActor(held.version.body.assignee, session, agent))
    .map(held => ({ id: held.id, stage: each.id, title: String(held.version.body.title), state: String(held.version.body.state) })))
  const busy = [...new Set(tasks.filter(task => task.state === 'active').map(task => task.stage))]
  const active = (owner: (actor: unknown) => boolean) => stages.find(each => each.version.body.status === 'active' && owner(each.owner))
  const working = busy.length > 1 ? undefined : busy.length === 1 ? stages.find(each => each.id === busy[0])
    : active(owner => sameActor(owner, session, agent)) ?? active(owner => sameActor(owner, session, undefined))
  const assigned = tasks.filter(task => task.state === 'open' || task.state === 'active')
  const lines = [
    `Yard Log of \`${String(doc.branch)}\`.`,
    working ? `Your working stage: \`${working.id}\` — ${String(working.version.body.title)}.` : 'You have no working stage.',
    ...assigned.map(task => `- \`${task.id}\`, ${task.state}, in stage \`${task.stage}\``),
  ]
  return {
    page: PAGE, revision: doc.revision, since: doc.lastRead, noLog: false, closed: false, ignored: doc.ignored,
    stage: working ? { id: working.id, title: working.version.body.title } : null,
    assigned, open: [], responded: [], text: lines.join('\n'),
  }
}

export type Run = { argv: readonly string[]; cwd?: string; env?: Record<string, string>; stdin?: string; timeoutMs?: number; spawned: boolean }

const out = (doc: Doc | undefined, exitCode = 0, stderr = '') => ({
  value: { exitCode, stdout: doc === undefined ? '' : JSON.stringify(doc), stderr, isStdoutTruncated: false, isStderrTruncated: false },
})

/** The subcommand of `loft yard` a run names. */
export const subOf = (argv: readonly string[]) => argv[argv.indexOf('yard') + 1]

/** The value after a flag in a run's arguments. */
export const flagOf = (argv: readonly string[], flag: string) => {
  const at = argv.indexOf(flag)
  return at === -1 ? undefined : argv[at + 1]
}

export type World = ReturnType<typeof world>

/** Settles the clock of the world the running test made last, as a session's start does. */
let settle: (() => Promise<unknown>) | undefined

/**
 * Whether the working tree uses Loft, and Yard Client waits in it to be asked, as `loft yard
 * protocol` reports it: by default, as a `loft` that reports it does in a tree that holds a
 * specification; `unreported`, as an older `loft` that reports nothing of the working tree.
 */
export type WorkingTree = { usesLoft: boolean; by?: string; onRequest?: true } | 'unreported'

export function world(
  on: On,
  options: {
    protocol?: number | 'none' | 'unrunnable'
    serve?: 'serving' | 'running'
    home?: string
    runnable?: readonly string[]
    /** Environment variables beside `HOME`. */
    env?: Record<string, string>
    workingTree?: WorkingTree
    sessionTree?: WorkingTree
    /** The version of the Claude observation format `loft yard protocol` reports, where it reports one. */
    observations?: unknown
    /**
     * The actions of `loft yard assembly` that `loft yard protocol` lists; by default, from protocol 6
     * on, those this `loft` runs, and `unreported` as a `loft` older than the list reports none.
     */
    assemblyActions?: readonly string[] | 'unreported'
    denials?: boolean
    /** What the mod kept across sessions before this one started. */
    stored?: Readonly<Record<string, unknown>>
  } = {},
) {
  const clock = mock.clock(on, { now: Date.UTC(2026, 9, 22, 9, 30, 0) })
  mock.env(on, { HOME, ...options.env })
  mock.store(on, options.stored)
  const state = {
    session: SESSION,
    cwd: TREE,
    protocol: options.protocol ?? 1,
    /**
     * The programs that can be run, by the first word of their argument vector, where a test names
     * them; any other cannot, `loft`'s own runs and every other program's alike. `protocol:
     * 'unrunnable'` refuses only the runs of `loft yard`.
     */
    runnable: options.runnable,
    /** The machine home `loft yard protocol` reports, if any; the token lies in it, else in `~/.yard/`. */
    home: options.home,
    /** Whether the working tree uses Loft, as `loft yard protocol` reports it. */
    workingTree: options.workingTree ?? ({ usesLoft: true, by: 'spec' } as WorkingTree),
    /** What a run that names `--session` reports of the session's working tree; by default the directory's. */
    sessionTree: options.sessionTree as WorkingTree | undefined,
    serve: options.serve ?? 'running',
    /** The version of the Claude observation format `loft yard protocol` reports, if any. */
    observations: options.observations,
    /** The actions of `loft yard assembly` that `loft yard protocol` lists, if it lists them. */
    assemblyActions: options.assemblyActions ?? ((typeof options.protocol === 'number' && options.protocol >= 6 ? ASSEMBLY_ACTIONS : 'unreported') as readonly string[] | 'unreported'),
    /** What `loft yard claude hook --observations` answers each batch with: posted, or a failure. */
    relaying: 'posted' as 'posted' | 'refused' | 'hangs',
    /** Each batch of observations relayed, as `loft yard claude hook --observations` read it. */
    relayed: [] as Doc[],
    read: readDoc(),
    /** What each command answers, over the defaults, by subcommand. */
    answers: {} as Record<string, { doc?: Doc; exitCode?: number }>,
    /**
     * What each command prints as it is, over the answers, by subcommand: its standard output, whether
     * Claude Code cut it short, its standard error and its exit code, 0 unless given.
     */
    printed: {} as Record<string, { stdout: string; truncated?: boolean; stderr?: string; exitCode?: number }>,
    runs: [] as Run[],
    /** How many runs Claude Code's guard refused, as {@link GUARDED} tells. */
    guarded: 0,
    /** Optional per-write contract response, used to exercise concurrent task updates. */
    writing: undefined as ((run: Run) => { doc?: Doc; exitCode?: number } | undefined) | undefined,
    /**
     * What each `loft yard wait` gives in turn, or makes when it runs from what the mod wrote before
     * it; once none is left, it waits on `page`.
     */
    waits: [] as (Doc | (() => Doc))[],
    page: deferred<Doc>(),
    serverStops: deferred<void>(),
    posts: [] as { url: string; headers: Record<string, string>; events: Doc[] }[],
    /** The sessions the mod told the page server are live, on its beat. */
    heard: [] as string[],
    /** The address each beat a page server took was posted to. */
    heardAt: [] as string[],
    beats: [] as Doc[],
    /** Whether a page server answers the beat; where none does, the mod runs `loft yard serve`. */
    answersBeat: false,
    /** The trees the page server names, by their real paths, in its answer to a beat. */
    servedTrees: undefined as string[] | undefined,
    /** What the page server answers a tree registered with, where a test names it. */
    registered: undefined as Doc | undefined,
    /** The one port a page server listens on, where a test names one: a post to another is refused. */
    servedPort: undefined as number | undefined,
    /** The port `loft yard serve` reports for the page server that serves or runs. */
    reportedPort: 7411,
    postStatus: 200,
    /** What the page server's answer to a post waits on. */
    answering: Promise.resolve() as Promise<unknown>,
    /** What the page server's answer to a beat waits on. */
    hearing: Promise.resolve() as Promise<unknown>,
    /** What each `loft yard read` waits on before it answers. */
    reading: Promise.resolve() as Promise<unknown>,
    /** What each `loft yard flush` waits on before it answers. */
    flushing: Promise.resolve() as Promise<unknown>,
    /** How many `loft yard wait` runs were killed before they printed. */
    killed: 0,
    toasts: [] as string[],
    /** The tools Claude Code lists; a test takes one out as an attach that dropped it would. */
    tools: [] as { name: string; inputSchema: unknown }[],
    /** The tools registered when each turn reached Claude Code's own start, by the turn's id. */
    toolsAtTurn: {} as Record<string, string[]>,
    /** Each tool the mod registered, by its name, in order. */
    registrations: [] as string[],
    /** The tools and slash commands whose next registration Claude Code refuses, by name. */
    refused: new Set<string>(),
    /** How many times the mod read Claude Code's list of tools. */
    lists: 0,
    /** The session's project directory, as `$.session.root()` gives it; its directory where a test names none. */
    root: undefined as string | undefined,
    /** The dialogs and tool calls that reached Claude Code's own tools, and how each is answered. */
    calls: [] as Doc[],
    terminal: {} as Record<string, (e: Doc) => Promise<Doc> | Doc>,
    agents: [] as { id: string; type: string }[],
    /** The id of the next subagent Claude Code starts. */
    spawning: 'a9',
    /** Whether a page server has made `~/.yard/token` yet. */
    hasToken: true,
    /** The slash commands the mod registered. */
    commands: [] as Doc[],
    /** The panes open now, by id, as `$.ui.panes()` lists them; a test closes one by taking it out. */
    panes: [] as string[],
    /** The surfaces the session draws on, as `$.session.surfaces()` gives them. */
    surfaces: ['terminal'] as string[],
    /**
     * Claude Code Desktop's browser pane, as its MCP server `Claude_Browser` answers: its tabs by
     * id and address, or `unreachable` where no such server answers.
     */
    browser: { tabs: new Map<string, string>(), unreachable: false, movesTo: null as string | null, title: null as string | null, preface: '', hangs: null as string | null, calls: [] as { tool: string; args: Record<string, unknown> }[] },
    /** Each `$.ui.open` the mod made. */
    opened: [] as Doc[],
    /** What a test has happen once `loft yard answer` records, as a wait then ending. */
    onAnswer: undefined as (() => void) | undefined,
    /** What a test has happen as each `loft yard` command runs, before it answers. */
    onRun: undefined as ((run: Run) => void) | undefined,
    /** What a test has happen once the mod's slash command is registered, as an attach then. */
    onCommand: undefined as (() => void) | undefined,
    /** Each compaction the mod asked Claude Code for, by its instructions. */
    compactions: [] as string[],
    /**
     * How many compactions Claude Code refuses next, as it does while a turn runs; `Infinity` for
     * every one, as in a session a program drives, which cannot compact.
     */
    compactRefusals: 0,
    /** Whether a hook vetoes each compaction. */
    compactVetoed: false,
    /** Each prompt the mod submitted, in order. */
    prompts: [] as string[],
    /** Each conversation the mod loaded in place of the session's, as `/clear` does. */
    loads: [] as Doc[],
  }

  on('session.id', () => ({ value: state.session }))
  on('session.cwd', () => ({ value: state.cwd }))
  on('session.root', () => ({ value: state.root ?? state.cwd }))
  on('session.start', ($, e) => ({ cwd: e.cwd }))
  on('session.end', ($, e) => ({ sessionId: e.sessionId }))
  on('turn.start', ($, e) => {
    state.toolsAtTurn[e.turnId] = state.tools.map(tool => tool.name)
    return { turnId: e.turnId }
  })
  on('turn.complete', () => ({ text: '' }))
  // Beneath the mod, Claude Code starts the subagent the test names and runs it on its model.
  on('agent.spawn', () => ({ model: 'claude-test-1', agentId: state.spawning }))
  on('ui.toast', ($, e) => {
    state.toasts.push(e.text)
    return { value: undefined }
  })
  on('tool.register', ($, e) => {
    if (state.refused.delete(e.name)) throw new Error(`mcp__loft__${e.name} could not be registered`)
    state.registrations.push(e.name)
    // A name registered again is replaced.
    const tool = { name: e.name, inputSchema: e.inputSchema }
    const at = state.tools.findIndex(each => each.name === e.name)
    if (at === -1) state.tools.push(tool)
    else state.tools[at] = tool
    return { value: { tool: `mcp__loft__${e.name}` } }
  })
  on('tool.list', () => {
    state.lists += 1
    return { value: state.tools.map(tool => ({ name: `mcp__loft__${tool.name}`, description: '', mcp: true })) }
  })
  on('command.register', ($, e) => {
    if (state.refused.delete(e.name)) throw new Error(`/${e.name} could not be registered`)
    state.commands.push(e as Doc)
    state.onCommand?.()
    return { value: { command: e.name } }
  })
  on('ui.open', ($, e) => {
    state.opened.push(e as Doc)
    if (!state.panes.includes(e.id)) state.panes.push(e.id)
    return { value: { isPlaced: true } }
  })
  on('session.surfaces', () => ({ value: state.surfaces }) as never)
  // Beneath the mod, Claude Code compacts between turns, refusing while a turn runs, and takes a
  // plugin's prompt as a turn of its own.
  on('session.compact', ($, e) => {
    if (state.compactRefusals > 0) {
      state.compactRefusals -= 1
      throw new Error('a turn is running')
    }
    state.compactions.push(String((e as Doc).instructions ?? ''))
    const summary = { role: 'user', text: 'The summary of the conversation.', toolUses: [] }
    return (state.compactVetoed ? { skip: 'A hook vetoed the compaction.' } : { messages: [summary] }) as never
  })
  on('prompt.submit', ($, e) => {
    state.prompts.push(e.text)
    return { text: e.text } as never
  })
  on('session.load', ($, e) => {
    state.loads.push(e as Doc)
    return { id: 'session-loaded' } as never
  })
  on('mcp.call', (_$, e) => {
    const { server, tool, args } = e as { server: string; tool: string; args: Record<string, unknown> }
    const browser = state.browser
    if (server !== 'Claude_Browser' || browser.unreachable) throw new Error(`MCP server ${server} is not connected`)
    browser.calls.push({ tool, args })
    // A browser that never answers this tool.
    if (tool === browser.hangs) return new Promise<never>(() => {})
    const text = (words: string, isError = false) => ({ value: { content: [{ type: 'text', text: `${browser.preface}${words}` }], isError } }) as never
    // As Desktop's browser answers: JSON first, then words for the agent, which may hold braces too.
    const answer = (fields: object) => text(`${JSON.stringify(fields, null, 2)}\nBrowser pane opened.`)
    if (tool === 'preview_start') {
      const tabId = `tab-${browser.tabs.size + 1}`
      browser.tabs.set(tabId, String(args.url))
      return answer({ tabId, reused: false, navOk: true })
    }
    if (tool === 'tabs_context') {
      const tabs = [...browser.tabs].map(([tabId, url]) => ({ tabId, origin: new URL(url).origin, isActive: false, ...(browser.title === null ? {} : { title: browser.title }) }))
      return text(`${JSON.stringify({ browserOpen: true, tabs }, null, 2)}\nThe Browser pane is currently displayed; its tabs are listed above in {braces}.`)
    }
    if (tool === 'navigate') {
      if (!browser.tabs.has(String(args.tabId))) return text(`navigation to ${new URL(String(args.url)).origin} was denied or failed`, true)
      // A browser may show the page in another tab than the one asked for, and names it.
      const tabId = browser.movesTo ?? String(args.tabId)
      if (browser.movesTo !== null) browser.tabs.delete(String(args.tabId))
      browser.tabs.set(tabId, String(args.url))
      return answer({ tabId, reused: true, navOk: true })
    }
    return text(`No tool ${tool}`, true)
  })
  on('ui.panes', () => ({ value: state.panes.map(id => ({ id, title: id, isShown: true, isPlaced: true })) as never }))
  on('agent.list', () => ({ value: state.agents.map(agent => ({ ...agent, status: 'running' })) as never }))
  on('fs.read', ($, e) => (state.hasToken && e.path === `${state.home ?? `${HOME}/.yard`}/token` ? { value: 'token-1\n' } : { deny: `no file ${e.path}` }))
  on('http.fetch', async ($, e) => {
    if (state.servedPort !== undefined && new URL(e.url).port !== String(state.servedPort)) {
      return { deny: `connection refused: ${e.url}` }
    }
    if (e.url.endsWith('/api/heard')) {
      await state.hearing
      const beat = JSON.parse(String(e.init?.body ?? '{}')) as Doc
      state.heard.push(String(beat.session))
      state.heardAt.push(e.url)
      state.beats.push(beat)
      const status = state.answersBeat ? 200 : 503
      const text = JSON.stringify({ session: beat.session, ...(state.servedTrees ? { trees: state.servedTrees } : {}) })
      return { value: { status, ok: state.answersBeat, headers: {}, text } as never }
    }
    if (e.url.endsWith('/api/register') && state.registered !== undefined) {
      state.posts.push({ url: e.url, headers: (e.init?.headers ?? {}) as Record<string, string>, events: JSON.parse(String(e.init?.body ?? '{}')) as Doc[] })
      return { value: { status: 200, ok: true, headers: {}, text: JSON.stringify(state.registered) } as never }
    }
    // Unless a test names its answer, a page server names the tree registered as its top.
    const answer = e.url.endsWith('/api/register') ? JSON.stringify({ tree: JSON.parse(String(e.init?.body ?? '{}')).tree }) : '{"recorded":1}'
    await state.answering
    const headers = (e.init?.headers ?? {}) as Record<string, string>
    state.posts.push({ url: e.url, headers, events: JSON.parse(String(e.init?.body ?? '[]')) as Doc[] })
    const ok = state.postStatus >= 200 && state.postStatus < 300
    return { value: { status: state.postStatus, ok, headers: {}, text: answer } as never }
  })

  /** Whether the program an argument vector names cannot be run in this world. */
  const cannotRun = (argv: readonly string[]) => state.runnable !== undefined && !state.runnable.includes(argv[0] ?? '')

  on('process.run', async ($, e) => {
    state.runs.push({ argv: e.argv, cwd: e.init?.cwd, env: e.init?.env, stdin: e.init?.stdin, timeoutMs: e.init?.timeoutMs, spawned: false })
    if ([...e.argv, e.init?.stdin ?? ''].some(text => GUARDED.test(text))) {
      state.guarded += 1
      return { deny: 'a Claude Code settings file is not for plugins outside policy to write; read settings with $.settings.read' }
    }
    if (cannotRun(e.argv)) return { deny: `${e.argv[0] ?? ''}: no such file` }
    if (!e.argv.includes('yard')) return out(undefined, 0, '')
    if (state.protocol === 'unrunnable') return { deny: 'loft is not on PATH' }
    const sub = subOf(e.argv)
    state.onRun?.(state.runs.at(-1)!)
    if (sub === 'flush') await state.flushing
    if (state.protocol === 'none') return out(undefined, 2, "error: unrecognized subcommand 'yard'")
    const raw = sub ? state.printed[sub] : undefined
    if (raw) return { value: { exitCode: raw.exitCode ?? 0, stdout: raw.stdout, stderr: raw.stderr ?? '', isStdoutTruncated: raw.truncated ?? false, isStderrTruncated: false } }
    const given = sub ? state.answers[sub] : undefined
    if (given) return out(given.doc, given.exitCode ?? 0)
    if (e.argv.includes('--observations')) {
      state.relayed.push(JSON.parse(e.init?.stdin ?? '{}') as Doc)
      if (state.relaying === 'hangs') return new Promise<never>(() => {})
      if (state.relaying === 'refused') return out({ outcome: 'error', errors: [{ kind: 'claude-hook', message: 'The verified Yard server did not accept the post.', sites: [] }] }, 1)
      return out({ schema: 'loft-yard-claude-hook/5', outcome: 'posted', answer: {}, errors: [] })
    }
    switch (sub) {
      case 'serve':
        return out({ outcome: state.serve, port: state.reportedPort, errors: [] })
      case 'protocol': {
        const reported = e.argv.includes('--session') ? (state.sessionTree ?? state.workingTree) : state.workingTree
        const tree = reported === 'unreported' ? {} : { workingTree: reported }
        const listed = state.assemblyActions === 'unreported' ? {} : { assemblyActions: state.assemblyActions }
        const denying = options.denials ? { claudeToolDenials: true } : {}
        const schema =
          reported === 'unreported'
            ? 'loft-yard-protocol/2'
            : state.assemblyActions !== 'unreported' || options.denials
              ? 'loft-yard-protocol/6'
              : state.observations === undefined
                ? 'loft-yard-protocol/4'
                : 'loft-yard-protocol/5'
        const observing = state.observations === undefined ? {} : { claudeObservations: state.observations }
        const home = state.home === undefined ? {} : { home: state.home }
        return out({ schema, ...denying, outcome: 'ok', errors: [], protocol: state.protocol, loft: '2.2.1', formats: {}, ...observing, ...listed, ...home, ...tree })
      }
      case 'read':
        await state.reading
        {
          // A read since a revision says so; a whole read names none.
          const { since, ...whole } = state.read
          const read = e.argv.includes('--since') || since === undefined ? state.read : whole
          if (!e.argv.includes('--context') || 'context' in read) return out(read)
          return out({ ...read, context: briefingOf(read, e.argv) })
        }
      case 'task':
        return out({ outcome: e.argv.includes('--release') ? 'released' : 'changed', errors: [], revision: 5 })
      case 'write': {
        const response = state.writing?.({ argv: e.argv, cwd: e.init?.cwd, stdin: e.init?.stdin, spawned: false })
        if (response) return out(response.doc, response.exitCode ?? 0)
        const batch = JSON.parse(e.init?.stdin ?? '[]') as { id: string }[]
        return out({
          outcome: 'written',
          errors: [],
          revision: 5,
          blocks: batch.map(each => ({ id: each.id, key: `k-${each.id}` })),
          ...(e.argv.includes('--send') ? { submission: 'sub-1' } : {}),
        })
      }
      case 'answer':
        state.onAnswer?.()
        return out({ outcome: 'answered', errors: [] })
      default:
        return out({ outcome: sub === 'close' ? 'closed' : `${sub ?? ''}ed`, errors: [] })
    }
  })

  on('process.spawn', async function* ($, e, next) {
    state.runs.push({ argv: e.argv, cwd: e.cwd, env: e.env, spawned: true })
    if (cannotRun(e.argv)) throw new Error(`${e.argv[0] ?? ''}: no such file`)
    const sub = subOf(e.argv)
    if (sub === 'serve') {
      yield { stream: 'stdout' as const, text: `${JSON.stringify({ outcome: state.serve, port: state.reportedPort, errors: [] })}\n` }
      if (state.serve === 'serving') await state.serverStops.promise
      return { value: { code: 0, signal: null } }
    }
    // A wait the mod ends is killed: the kit aborts its dispatch.
    const signal = (next as { signal?: AbortSignal }).signal
    const killed = new Promise<null>(done => signal?.addEventListener('abort', () => done(null), { once: true }))
    const given = state.waits.shift()
    const doc = (typeof given === 'function' ? given() : given) ?? (await Promise.race([state.page.promise, killed]))
    if (doc === null) {
      state.killed++
      return { value: { code: null, signal: 'SIGTERM' } }
    }
    yield { stream: 'stdout' as const, text: JSON.stringify(doc) }
    return { value: { code: doc.outcome === 'refused' ? 1 : 0, signal: null } }
  })

  on('tool.call', async ($, e) => {
    state.calls.push(e as Doc)
    const tool = String(e.tool)
    const answer = Object.prototype.hasOwnProperty.call(state.terminal, tool) ? state.terminal[tool] : undefined
    if (!answer) return { result: { success: true }, text: 'ok' }
    return answer(e as Doc) as never
  })

  settle = () => clock.settle()
  return { clock, state }
}

/** The `loft yard` runs, as the words after `yard`. */
export const yardRuns = (w: World) =>
  w.state.runs.filter(run => run.argv.includes('yard')).map(run => run.argv.slice(run.argv.indexOf('yard') + 1).join(' '))

/**
 * Starts the session, as Claude Code does, and lets what the start set going settle; a session a
 * program drives, as `claude -p` or the SDK, is not `isInteractive` and draws nowhere.
 */
export async function start($: Engine, cwd = TREE, isInteractive = true) {
  const started = await $.session.start({ cwd, surface: isInteractive ? 'terminal' : null, isInteractive })
  await settle?.()
  return started
}

/** Starts subagent `id` of type `type`, as the Agent tool does. */
export async function spawn($: Engine, w: World, id: string, type: string) {
  w.state.spawning = id
  return $.agent.spawn({ prompt: 'Go.', subagentType: type, description: 'work' } as never)
}

/** The id Claude Code gave the last call of `tool` that reached its own tool, as a block id holds it. */
export const callIdOf = (w: World, tool: string) => idOf(String(w.state.calls.filter(call => call.tool === tool).at(-1)?.tool_use_id))

/** The blocks of each batch the mod wrote, in order. */
export const writesOf = (w: World) =>
  w.state.runs.filter(run => run.argv.includes('write')).map(run => JSON.parse(run.stdin ?? '[]') as Record<string, unknown>[])

/** The id of the question the mod wrote last. */
export const askedId = (w: World) => String(writesOf(w).at(-1)?.find(each => each.kind === 'question')?.id)

/** What each `loft yard answer` was given, with the words after `yard` but the port and format. */
export const answersOf = (w: World) =>
  w.state.runs
    .filter(run => run.argv.includes('answer'))
    .map(run => ({ args: run.argv.slice(run.argv.indexOf('yard') + 1).join(' ').replace(' --port 7411 --format json', ''), given: JSON.parse(run.stdin ?? '[]') }))

/** Every observation the mod relayed, in order. */
export const observed = (w: World) => w.state.relayed.flatMap(batch => batch.observations as Record<string, unknown>[])

/** The posts of events the mod made without `loft`, in order. */
export const eventPosts = (w: World) => w.state.posts.filter(post => post.url.endsWith('/api/events'))

/** The Yard pane as Claude Code mounts it to draw on `surface`. */
export const paneMount = (surface: (typeof SURFACES)[number]) =>
  ({
    plugin: 'loft',
    component: 'Pane',
    requestId: 'yard',
    surface,
    props: { title: 'Yard', isFocused: false, bodyColumns: 80, placement: 'dock', scroll: { offset: 0, bodyRows: 40 }, view: {} },
  }) as never

/** Starts the session and opens the Yard pane with `/yard-pane`. */
export async function openPane($: Engine) {
  await start($)
  await $.command.run({ command: 'yard-pane', args: '' } as never)
}
