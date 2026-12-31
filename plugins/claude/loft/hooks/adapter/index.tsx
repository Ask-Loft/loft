// Yard Client's hooks: once `loft yard protocol` shows that the `loft` the plugin runs speaks a
// protocol this mod speaks, they register Yard's tools, which the Yard home records once a session
// for `loft yard doctor`, keep a page server running, send the
// agent's questions, plans and tasks to Yard Log and the session's events to the page server.
// Otherwise they leave Claude Code as it is and tell the person once (the Features "Yard's tools",
// "Keep the mod and loft in step" and "Start with the session"). Where the protocol is one this
// mod speaks and the check, run again for the session where its directory shows nothing, shows
// that the session's working tree does not use Loft, they leave Claude Code as it is, say nothing
// and run no other `loft` command (the Feature "Stay out of a repository that does not use Loft").
// They check again at the next session start, or at the main agent's turn in another session or
// project directory, which is also where they check when no session start reaches the mod; and the
// main agent's first turn in each session registers again those of Yard's tools that Claude Code
// no longer lists (the Feature "Start with the session"). So they do where it shows that Yard
// Client waits until the session asks for it, and then check again as each turn of the main agent
// starts and after each skill the agent loads (the Feature "Wait until a session asks for Yard").
// They hook no event that Claude Code's built-in guard passes over for a user's mod: the plugin's
// command hooks serve those (the Feature "The Loft plugin").

import type { EngineInterface, On, PluginOptions } from 'claude-code'

import { loftCandidates, QUIET, type Doc, type Ran } from '../loft'
import { isObject } from '../model'
import { isAskable } from './asking/answers'
import { askQuestions, ownDialog, presentPlan, waitOn } from './asking/asking'
import { capture, checkCapture } from './asking/capture'
import { descriptor, INDEPENDENT, LISTENS, OBSERVATIONS } from './contract'
import { registerEvents } from './events/events'
import { flushAtBeat, startFlush } from './flushing'
import { flush, resume } from './outbox'
import { registerDraw } from './pane/draw'
import { registerCommand, registerPane, showBeside } from './pane/follow'
import { refusalOf, succeeded, yard } from './run'
import { beat, BEAT } from './server'
import { callerOf, checkKey, continued, pageNoted, PLUGIN, prepare, reset, run, state } from './state'
import { mirrorCreated, mirrorUpdated } from './tasks'
import { endAssigned } from './events/task-writes'
import { actionsOf, argumentsOf, commandOf, specOf, startedPage, toolsOf, type ToolName } from './tools'

/** The plugin's version: the same as the `loft` it is released with (`tests/project/plugins/mod.rs`). */
export const PLUGIN_VERSION = '3.0.0-alpha.3'
/** The oldest and the newest yard protocol this mod speaks. */
export const PROTOCOLS = { oldest: 1, newest: 7 } as const

function protocolRange({ oldest, newest }: { oldest: number; newest: number }): string {
  return `${oldest}${newest === oldest ? '' : `–${newest}`}`
}

/**
 * Turns Yard Client on for `session`, once, where the protocol check in its project directory `cwd`
 * passes. A check that leaves it off lets the next one run, and one that fails partway leaves it off
 * and is forgotten, so that the next turn in that session and directory runs it again whole.
 */
export function ensureYard($: EngineInterface, cwd: string, session: string): Promise<boolean> {
  state.enabling ??= enable($, cwd, session)
    .catch((error: unknown) => {
      state.checked.delete(checkKey(session, cwd))
      throw error
    })
    .finally(() => {
      if (!state.isOn) state.enabling = undefined
    })
  return state.enabling
}

/**
 * Turns Yard Client on at the main agent's turn, where it is off and the mod has not checked yet for
 * the turn's session and project directory, once a check under way has ended: Claude Code Desktop
 * may attach a session to a Claude Code it started earlier, and the session's start then never
 * reaches the mod, or reaches it before the session is attached, in another directory. Where it is
 * on, the session's first turn registers again those of Yard's tools that Claude Code no longer
 * lists (the Feature "Start with the session").
 */
export async function ensureYardAtTurn($: EngineInterface): Promise<void> {
  const session = await $.session.id()
  if (state.listed.has(session)) return
  const root = await $.session.root()
  // A check under way may be of another session or directory: the turn's own runs once it ends.
  while (state.enabling !== undefined && !state.isOn) await state.enabling.catch(() => false)
  if (state.isOn) await relist($)
  else if (!state.checked.has(checkKey(session, root))) await ensureYard($, root, session)
  if (state.isOn) state.listed.add(session)
  if (state.isOn) void recordRegistration($, root)
}

/**
 * Has the Yard home record, once a session, that the mod registered Yard's tools in it, so that
 * `loft yard doctor --session` can tell whether the session sees them (the Feature "Yard's tools").
 * It runs after any record of the session a `/clear` or a resume continues; a `loft` that keeps no
 * such record refuses it, and is let be.
 */
async function recordRegistration($: EngineInterface, cwd: string): Promise<void> {
  const session = await continued($)
  if (state.registered.has(session)) return
  state.registered.add(session)
  const tools = toolsOf(state.settings.protocol ?? PROTOCOLS.oldest).map(name => `mcp__${PLUGIN}__${name}`)
  const stdin = JSON.stringify({ session, tools })
  await yard($, state.settings, cwd, ['claude', 'hook', '--registered'], { stdin, beyond: false }).catch(() => undefined)
}

/**
 * Registers again each of Yard's tools that Claude Code does not list: an attach of the session by
 * Claude Code Desktop may drop the tools the mod registered before it. A registration that fails is
 * tried again at the next turn.
 */
async function relist($: EngineInterface): Promise<void> {
  const listed = new Set((await $.tool.list()).map(tool => tool.name))
  await registerTools($, toolsOf(state.settings.protocol ?? PROTOCOLS.oldest).filter(name => !listed.has(`mcp__${PLUGIN}__${name}`)))
}

/** Registers the tools `names`, `yard_assembly` offering the actions the `loft` the mod runs has. */
async function registerTools($: EngineInterface, names: readonly ToolName[]): Promise<void> {
  await Promise.all(names.map(name => $.tool.register(specOf(name, state.settings.actions))))
}

async function enable($: EngineInterface, cwd: string, session: string): Promise<boolean> {
  state.checked.add(checkKey(session, cwd))
  const { checked, tried } = await findLoft($, cwd)
  const protocol = checked.doc?.protocol
  if (!succeeded(checked) || typeof protocol !== 'number') return off($, session, checked, cwd, undefined, tried.slice(1))
  if (protocol < PROTOCOLS.oldest || protocol > PROTOCOLS.newest) return off($, session, checked, cwd, protocol)
  // A working tree that does not use Loft, or in which Yard Client waits to be asked, is left as it
  // would be without the plugin, silently, unless Yard Client acts for the session all the same: its
  // working stage lies in another worktree that uses Loft, or it asked (the Features "Stay out of a
  // repository that does not use Loft" and "Wait until a session asks for Yard"). The next session
  // start, or the main agent's turn in another session or project directory, checks again (the
  // Feature "Start with the session").
  if (isHeldBack(checked.doc)) {
    const own = await checkSession($, cwd, session)
    if (!isServed(own)) {
      state.waits = waitsToBeAsked(succeeded(own) ? own.doc : checked.doc)
      return false
    }
  }
  return turnOn($, cwd, checked.doc, protocol)
}

/**
 * Turns Yard Client on where it waits and the session has asked for it since, as one run of `loft
 * yard protocol` for the session tells: the plugin's command hooks hear what asks, a prompt or the
 * load of a skill, and record it before this runs.
 */
export async function turnOnIfAsked($: EngineInterface): Promise<void> {
  if (!state.waits) return
  const cwd = await $.session.cwd()
  const own = await checkSession($, cwd, await $.session.id())
  const protocol = own.doc?.protocol
  // Two skills loaded at once check at once; the first that hears the asking turns it on for both.
  if (state.waits && isServed(own) && typeof protocol === 'number') {
    state.enabling = turnOn($, cwd, own.doc, protocol).finally(() => {
      if (!state.isOn) state.enabling = undefined
    })
  }
  await state.enabling
}

/** Turns Yard Client on, in step with the `loft` whose `loft yard protocol` reported `doc`. */
async function turnOn($: EngineInterface, cwd: string, doc: Doc, protocol: number): Promise<true> {
  state.waits = false
  state.settings.protocol = protocol
  state.settings.actions = actionsOf(doc)
  state.adapter = protocol >= 2 ? descriptor(PLUGIN_VERSION, protocol) : undefined
  await registerTools($, toolsOf(protocol))
  void recordRegistration($, cwd)
  if (protocol >= INDEPENDENT) state.box.relay = state.settings
  else state.box.tokenPath = await tokenPathOf($, doc.home)
  // Where `loft` translates the observation format this mod writes, it is sent observations;
  // any other `loft` gets the events its protocol has.
  if (protocol >= INDEPENDENT && doc.claudeObservations === OBSERVATIONS) {
    state.box.observations = OBSERVATIONS
    state.box.denials = doc.claudeToolDenials === true
  }
  // Claude Code refuses the command where the person has one of that name; Yard's tools serve
  // without it.
  await registerCommand($).catch(() => {})
  const wildcards = state.settings.wildcards ?? []
  if (wildcards.length > 0) {
    $.ui.toast(`Yard cannot use yardListen addresses ${wildcards.join(', ')} for security reasons. Name specific IP addresses or clear the setting for loopback only.`, { timeoutMs: 15000 })
    // Keep contacting an existing server. serve() refuses every wildcard launch.
  }
  const notIp = state.settings.notIp ?? []
  if (notIp.length > 0) {
    $.ui.toast(`The loft plugin's yardListen setting contains invalid IP addresses: ${notIp.join(', ')}. Yard skipped them.`, { timeoutMs: 15000 })
  }
  if (protocol < LISTENS && state.settings.listen.length > 0) {
    $.ui.toast(`The loft plugin's yardListen setting waits for a newer loft: loft ${String(doc.loft ?? '')} speaks the yard protocol ${protocol}, so the page opens on this machine alone until loft is brought up to date.`, { timeoutMs: 15000 })
  }
  // The first beat tells of what the session's last process left unposted.
  await resume($, state.box)
  void beat($, state.settings, state.server, state.box, await continued($), cwd)
  startFlush($, state.settings, state.flushing, cwd)
  $.clock.every(BEAT, async () => {
    state.server.ticks += 1
    const current = await $.session.cwd()
    void beat($, state.settings, state.server, state.box, await continued($), current)
    void flush($, state.box)
    flushAtBeat($, state.settings, state.flushing, current)
  })
  // On once nothing is left that may fail: Yard Client is never turned off again.
  state.isOn = true
  return true
}

/**
 * Asks `loft yard protocol` through `loftCommand`; where that is the bare `loft` and it cannot be
 * run, through the `loft` that `cargo install` puts in the `bin` of cargo's home (`CARGO_HOME`,
 * else `~/.cargo`), which a host that never reads the shell's startup files leaves off the search
 * path. The first that runs is the session's `loft` from then on. Gives what that run gave, else what `loftCommand`'s gave, and
 * each command tried.
 */
async function findLoft($: EngineInterface, cwd: string): Promise<{ checked: Ran; tried: string[] }> {
  const settings = state.settings
  const tried: string[] = []
  let first: Ran | undefined
  for (const words of loftCandidates(settings.words, await homeOf($), await $.env.get('CARGO_HOME'))) {
    tried.push(words.join(' '))
    const checked = await yard($, { ...settings, words }, cwd, ['protocol'], { beyond: false })
    if (checked.unrun === undefined) {
      settings.words = words
      return { checked, tried }
    }
    first ??= checked
  }
  return { checked: first ?? { exitCode: -1, stderr: '', unrun: 'no command to run' }, tried }
}

/** The person's home directory: `HOME`, else `USERPROFILE` as Windows names it. */
async function homeOf($: EngineInterface): Promise<string | undefined> {
  return (await $.env.get('HOME')) ?? (await $.env.get('USERPROFILE'))
}

/** What `loft yard protocol` reports of the working tree: nothing, for a `loft` that does not. */
function treeOf(doc: Doc | undefined): Doc {
  const tree = doc?.workingTree
  return isObject(tree) ? tree : {}
}

/**
 * Whether `loft yard protocol` reports that the working tree it ran in does not use Loft, or that
 * Yard Client waits in it to be asked; a `loft` that reports nothing of the working tree leaves
 * Yard Client to the protocol alone.
 */
function isHeldBack(doc: Doc): boolean {
  return treeOf(doc).usesLoft === false || waitsToBeAsked(doc)
}

/** Whether `loft yard protocol` reports that Yard Client waits until the session asks for it. */
function waitsToBeAsked(doc: Doc): boolean {
  return treeOf(doc).onRequest === true
}

/**
 * Runs `loft yard protocol` naming `session`, for which it reports what the command hooks decide:
 * the session's working stage may lie in another worktree, and the session may have asked for Yard.
 * A `loft` that reports the working tree takes `--session`.
 */
async function checkSession($: EngineInterface, cwd: string, session: string): Promise<Ran> {
  return yard($, state.settings, cwd, ['protocol', '--session', session], { beyond: false })
}

/** Whether the check of the session, as {@link checkSession} ran it, shows that Yard Client acts for it. */
function isServed(checked: Ran): checked is Ran & { doc: Doc } {
  return succeeded(checked) && treeOf(checked.doc).usesLoft === true && !waitsToBeAsked(checked.doc)
}

/**
 * The control token's file: in the machine home `loft yard protocol` reports, which
 * `LOFT_YARD_HOME` may move, else in `~/.yard/`, for a `loft` that reports none.
 */
async function tokenPathOf($: EngineInterface, reported: unknown): Promise<string | undefined> {
  if (typeof reported === 'string' && reported !== '') return `${reported}/token`
  const home = await homeOf($)
  return home ? `${home}/.yard/token` : undefined
}

/**
 * Tells the person once in `session` why Yard Client is off, naming `also`, the commands tried
 * after `loftCommand`; Claude Code's own dialogs then ask alone.
 */
async function off($: EngineInterface, session: string, checked: Ran, cwd: string, protocol?: number, also: string[] = []): Promise<false> {
  if (state.noticed.has(session)) return false
  state.noticed.add(session)
  const command = `\`${state.settings.words.join(' ')}\``
  const speaks = `the yard protocol ${protocolRange(PROTOCOLS)}`
  let text: string
  if (checked.unrun !== undefined) {
    const more = also.length > 0 ? ` Also tried: ${also.map(each => `\`${each}\``).join(', ')}.` : ''
    text = `Yard Client is off: ${command} cannot be run (${checked.unrun}).${more} Set the loft plugin's loftCommand setting to a loft that can, or put loft on the search path.`
  } else {
    const version = typeof checked.doc?.loft === 'string' ? checked.doc.loft : await versionOf($, cwd)
    const heard = protocol === undefined ? 'which has no yard commands' : `which speaks the yard protocol ${protocol}`
    const update = protocol !== undefined && protocol > PROTOCOLS.newest ? 'bring the loft plugin up to date' : 'bring loft up to date'
    text = `Yard Client is off: the loft plugin ${PLUGIN_VERSION} speaks ${speaks}, and ${command} runs loft ${version}, ${heard}. To use Yard Client, ${update}, or set the loft plugin's loftCommand setting.`
  }
  $.ui.toast(text, { timeoutMs: 15000 })
  return false
}

/** The version `loftCommand` reports, for the notice. */
async function versionOf($: EngineInterface, cwd: string): Promise<string> {
  try {
    const ran = await $.process.run([...state.settings.words, '--version'], { cwd, env: QUIET })
    return /\d+\.\d+\.\d+\S*/.exec(ran.stdout)?.[0] ?? 'of an unknown version'
  } catch {
    return 'of an unknown version'
  }
}

/** Serves one of Yard's tools with the document of its `loft yard` command. */
async function callTool($: EngineInterface, name: ToolName, e: Record<string, unknown>, signal: AbortSignal) {
  if (!state.isOn) return { deny: 'Yard Client is off in this session.' }
  const checked = argumentsOf(name, e, state.settings.actions)
  if ('fault' in checked) return { deny: checked.fault }
  const agentId = typeof e.agentId === 'string' ? e.agentId : undefined
  const prepared = capture(agentId, signal, async () => {
    const cwd = await $.session.cwd()
    const named = typeof checked.args.tree === 'string' ? { tree: checked.args.tree } : {}
    const caller = { ...(await callerOf($, agentId)), ...named }
    checkCapture(signal)
    if (name === 'yard_wait') return { kind: 'wait' as const, cwd, caller, given: [] }
    const command = commandOf(name, checked.args, caller)
    const given = [...command.args, command.stdin ?? '']
    return { kind: 'result' as const, given, ran: await run($, cwd, command.args, command.stdin) }
  })
  const ready = await prepared
  const ran = ready.kind === 'wait'
    ? await waitOn($, ready.cwd, ready.caller, String(checked.args.submission), signal)
    : ready.ran
  if (!succeeded(ran)) return { deny: refusalOf(ran, ready.given) }
  // A started Assembly is shown on the page, as the page is shown beside the session; a
  // sub-assembly started from its main's session is not (`startedPage`).
  const page = name === 'yard_assembly' ? startedPage(ran.doc) : undefined
  if (page !== undefined) showBeside($, page)
  return { result: JSON.stringify(ran.doc) }
}

/** Registers Yard Client's own hooks; the entry hooks the events it records around Claude Code's. */
export function registerYard(on: On, options: PluginOptions) {
  reset(options)

  on('session.end', async ($, e, next) => {
    // A session Yard Client never served is continued by none: the next one asks for itself.
    if (state.isOn) {
      await endAssigned($, undefined).catch(() => {})
      if (e.reason === 'clear' || e.reason === 'resume') state.continues = e.sessionId
    }
    return next(e)
  })

  // What asks for Yard has been heard once a skill has loaded, as once a prompt's turn starts (the
  // entry hook's): Yard's tools are then there for the model request that follows.
  on('tool.call', { tool: 'Skill' }, async ($, e, next) => {
    const loaded = await next(e)
    await turnOnIfAsked($).catch(() => {})
    return loaded
  })

  // Each tool is served by a hook whose matcher names it literally.
  on('tool.call', { tool: 'mcp__loft__yard_read' }, ($, e, next) => callTool($, 'yard_read', e, next.signal))
  on('tool.call', { tool: 'mcp__loft__yard_write' }, ($, e, next) => callTool($, 'yard_write', e, next.signal))
  on('tool.call', { tool: 'mcp__loft__yard_wait' }, ($, e, next) => callTool($, 'yard_wait', e, next.signal))
  on('tool.call', { tool: 'mcp__loft__yard_withdraw' }, ($, e, next) => callTool($, 'yard_withdraw', e, next.signal))
  on('tool.call', { tool: 'mcp__loft__yard_close' }, ($, e, next) => callTool($, 'yard_close', e, next.signal))
  on('tool.call', { tool: 'mcp__loft__yard_published' }, ($, e, next) => callTool($, 'yard_published', e, next.signal))
  on('tool.call', { tool: 'mcp__loft__yard_assembly' }, ($, e, next) => callTool($, 'yard_assembly', e, next.signal))

  on('tool.call', { tool: 'AskUserQuestion' }, async ($, e, next) => {
    if (next.origin.plugin === PLUGIN) return ownDialog(e, next)
    if (!state.isOn || !isAskable(e)) return next(e)
    return askQuestions($, e, next)
  })

  on('tool.call', { tool: 'ExitPlanMode' }, async ($, e, next) => {
    if (!state.isOn) return next(e)
    return presentPlan($, e as typeof e & { plan?: unknown; planFilePath?: unknown }, next)
  })

  // Keep task preparation, native execution and its mirror in the same capture slot.
  on('tool.call', { tool: 'TaskCreate' }, ($, e, next) => {
    if (!state.isOn) return next(e)
    return capture(e.agentId, next.signal, async keep => {
      const asking = await prepare($, e.agentId, true).catch(() => undefined)
      checkCapture(next.signal)
      const ran = keep(await next(e))
      if (!next.signal.aborted) await mirrorCreated($, e, ran, asking, next.signal).catch(() => {})
      return ran
    })
  })

  on('tool.call', { tool: 'TaskUpdate' }, ($, e, next) => {
    if (!state.isOn) return next(e)
    return capture(e.agentId, next.signal, async keep => {
      const ran = keep(await next(e))
      if (!next.signal.aborted) await mirrorUpdated($, e, ran, next.signal).catch(() => {})
      return ran
    })
  })

  on('ui.render', { component: 'AskUserQuestion' }, async ($, e, next) => {
    const drawn = await next(e)
    const url = state.isOn ? await pageNoted($) : null
    if (!url) return drawn
    const { Box, Text } = $.ui.resolve(e)
    return (
      <Box flexDirection="column">
        <Text dimColor>Also on the Yard page: {url}</Text>
        {drawn}
      </Box>
    )
  })

  registerEvents(on)
  registerPane(on)
  registerDraw(on)
}
