// What Yard Client's hooks keep while the module is loaded: the settings, whether Yard Client is
// on, the session's chain of ids, the page server, the events not yet posted. A reload starts it
// over. And the calls every hook makes through it: who is calling,
// and running `loft yard` in their directory.

import { atom, read, update } from 'claude-code'
import type { EngineInterface, PluginOptions } from 'claude-code'

import { settingsOf, type Ran, type Settings } from '../loft'
import { relativeTo } from '../model'
import { HOST, type descriptor } from './contract'
import { flushingOf, startFlush, WRITES, type Flushing } from './flushing'
import { outboxOf, type Outbox } from './outbox'
import { pageOf, type Asker } from './log'
import { callerArgs, succeeded, yard, type Caller } from './run'
import { register as registerTree, serverOf, type Server } from './server'

/** The plugin's name, as Claude Code names it in a dispatch's origin and in its tools. */
export const PLUGIN = 'loft'

/** The page's address for the branch's Yard Log, which a dialog shows above what it asks. */
const page = atom({ plugin: 'loft', key: 'yardPage' } as const, null)

/** The page's address, as the last `loft yard` run gave it; null until one does. */
export async function pageNoted($: EngineInterface) {
  return read($, page)
}

/** How the person decided a plan. */
export type Outcome = { verdict?: unknown; reason?: unknown; channel?: unknown }

export type YardState = {
  settings: Settings
  adapter: ReturnType<typeof descriptor> | undefined
  server: Server
  box: Outbox
  /** The flush of the outbox the mod runs in the background. */
  flushing: Flushing
  /** Each subagent's type, by its id. */
  types: Map<string, string>
  /** This process's sessions, the current one first: a `/clear` or a resume starts another. */
  sessions: string[]
  /** Capture tails, reserved synchronously by session and native agent at hook receipt. */
  captures: Map<string, Promise<void>>
  /** Exact actors whose execution ended, by `actorKey`, until a new identified start. */
  endedTasks: Set<string>
  /** The sessions whose events have carried the adapter's descriptor. */
  described: Set<string>
  /** The session that ended with `/clear` or a resume, until `loft yard continue` records it. */
  continues: string | undefined
  /** The sessions and project directories the mod has checked its `loft` for, by `checkKey`. */
  checked: Set<string>
  /** The sessions told why Yard Client is off. */
  noticed: Set<string>
  /** The sessions in which a turn of the main agent has seen to it that Claude Code lists Yard's tools. */
  listed: Set<string>
  /** The sessions for which the Yard home was asked to record that the mod registered Yard's tools in them. */
  registered: Set<string>
  /** Whether a person is at the session's prompt, as its start said; false where a program drives it. */
  isInteractive: boolean
  /** The cycle whose station the conversation is being moved to, until its brief is submitted or given up. */
  movingTo: string | undefined
  isOn: boolean
  /** Whether Yard Client waits until the session asks for it, where `loft.yard` is `request`. */
  waits: boolean
  /** The check under way; none once a check leaves Yard Client off. */
  enabling: Promise<boolean> | undefined
}

function fresh(options: PluginOptions): YardState {
  const settings = settingsOf(options)
  return {
    settings,
    adapter: undefined,
    server: serverOf(),
    box: outboxOf(settings.port),
    flushing: flushingOf(),
    types: new Map(),
    sessions: [],
    captures: new Map(),
    endedTasks: new Set(),
    described: new Set(),
    continues: undefined,
    checked: new Set(),
    noticed: new Set(),
    listed: new Set(),
    registered: new Set(),
    isInteractive: true,
    movingTo: undefined,
    isOn: false,
    waits: false,
    enabling: undefined,
  }
}

export const state: YardState = fresh({})

/** Starts the state over for a module just loaded with these options. */
export function reset(options: PluginOptions) {
  Object.assign(state, fresh(options))
}

/** One key for an exact actor, the session and its subagent: its capture lane and its end. */
export const actorKey = (session: string | undefined, agentId?: string) => JSON.stringify([session ?? null, agentId ?? null])

/** One key for a check of the mod's `loft`: the session and the project directory it ran for. */
export const checkKey = (session: string, root: string) => JSON.stringify([session, root])

/** The calling agent, once the session it may continue is recorded. */
export async function callerOf($: EngineInterface, agentId: string | undefined): Promise<Caller> {
  const session = await continued($)
  const agent = await agentOf($, agentId)
  return { session, ...(agent ? { agent } : {}) }
}

/**
 * The session now, after recording once, with `loft yard continue`, that it continues the one
 * that ended with `/clear` or a resume: before any other `loft yard` command it runs.
 */
export async function continued($: EngineInterface): Promise<string> {
  const session = await $.session.id()
  if (state.sessions[0] !== session) state.sessions.unshift(session)
  const ended = state.continues
  if (ended !== undefined && ended !== session) {
    state.continues = undefined
    await yard($, state.settings, await $.session.cwd(), ['continue', '--session', session, '--from', ended], { beyond: false })
  }
  return session
}

/** Who asks, for matching the records Yard Log keeps: the session's ids and the subagent's. */
export function askerOf(caller: Caller): Asker {
  return {
    host: HOST,
    sessions: [caller.session, ...state.sessions.filter(each => each !== caller.session)],
    ...(caller.agent ? { agent: caller.agent.id } : {}),
  }
}

/**
 * Runs `loft yard <args>` in `cwd`, noting the page's address and any tree not yet served, and
 * flushing the outbox in the background after a write of Yard Log.
 */
export async function run($: EngineInterface, cwd: string, args: readonly string[], stdin?: string): Promise<Ran> {
  const ran = await yard($, state.settings, cwd, args, stdin === undefined ? {} : { stdin })
  if (state.isOn && succeeded(ran) && WRITES.has(args[0] ?? '')) startFlush($, state.settings, state.flushing, cwd)
  const url = pageOf(ran.doc)
  // Written only when it changes: every dialog and pane that shows it is drawn again on a write.
  if (url && url !== (await read($, page))) await update($, page, () => url)
  const tree = ran.doc?.tree
  if (state.isOn && typeof tree === 'string' && !state.server.trees.has(tree)) {
    void registerTree($, state.settings, state.server, state.box, state.sessions[0] ?? '', tree)
  }
  return ran
}

/**
 * Reads Yard Log on the agent's behalf: with no `--mark-read`, so the revision it last read stays
 * as it was, as the mod reads it to mirror a task or to send what the agent asks.
 */
export async function peek($: EngineInterface, cwd: string, caller: Caller): Promise<Ran> {
  return run($, cwd, ['read', ...callerArgs(caller)])
}

/**
 * Where the calling agent works, who it is, and Yard Log as the mod peeks at it on their behalf;
 * undefined where Yard Log cannot be read. With `briefed`, the read holds the agent's briefing
 * too, still without `--mark-read`. Where the read went to a worktree other than the agent's
 * directory's, the agent's working tree, the caller names that worktree, so that the capture's
 * later commands go where it chose its stage even if the working tree moves meanwhile; a `loft`
 * that never redirects a read is never given `--tree`.
 */
export async function prepare($: EngineInterface, agentId: string | undefined, briefed = false) {
  const cwd = await $.session.cwd()
  const caller = await callerOf($, agentId)
  const read = briefed ? await run($, cwd, ['read', '--context', ...callerArgs(caller)]) : await peek($, cwd, caller)
  if (!succeeded(read)) return undefined
  const tree = typeof read.doc.tree === 'string' ? read.doc.tree : undefined
  const isElsewhere = tree !== undefined && tree !== cwd && relativeTo(tree, cwd) === undefined
  return { cwd, caller: isElsewhere ? { ...caller, tree } : caller, doc: read.doc }
}

/** A subagent's type, as Claude Code lists it. */
export async function typeOf($: EngineInterface, agentId: string): Promise<string> {
  try {
    return (await $.agent.list()).find(agent => agent.id === agentId)?.type ?? 'subagent'
  } catch {
    return 'subagent'
  }
}

/** The agent an event names: a subagent by its id and type; the main agent names none. */
export async function agentOf($: EngineInterface, agentId: string | undefined) {
  return agentId ? { id: agentId, type: state.types.get(agentId) ?? (await typeOf($, agentId)) } : undefined
}
