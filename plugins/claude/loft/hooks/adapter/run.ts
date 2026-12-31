// How the Yard hooks run `loft yard`: as the mod runs `loft` (`../loft`), with the page server's
// port, the base branch for a write and the calling agent (the Feature "The Loft plugin").

import type { EngineInterface } from 'claude-code'

import { bytesOf, loftArgv, QUIET, runLoft, settingsFileIn, type Doc, type Ran, type Settings } from '../loft'
import { parseDocument } from '../model'
import { HOST } from './contract'

/** Whether the document reports a result, rather than a refusal or an error. */
export function succeeded(ran: Ran): ran is Ran & { doc: Doc } {
  return ran.doc !== undefined && ran.exitCode === 0 && ran.doc.outcome !== 'error' && ran.doc.outcome !== 'refused'
}

/** The exit code of a `loft` command that refuses its usage, which prints no document. */
const USAGE = 2

/** What `loft` says, on a usage error, of a subcommand or an argument it does not have. */
const LACKS = /unrecognized subcommand|unexpected argument|unrecognized argument/

/**
 * A usage error's message: that `loft` refused the call's usage, with what it said, and, where it
 * lacks what the mod asked of it, to bring it up to date with the mod.
 */
function usageOf(said: string): string {
  if (said === '') return "loft refused the call's usage, and printed nothing on standard error"
  const update = LACKS.test(said) ? ' Bring `loft` up to date with the mod.' : ''
  return `loft refused the call's usage: ${said}${update}`
}

/**
 * The command's own message for a run that did not succeed; for a usage error, what the command said
 * on standard error; for output that does not read as a document, the bytes printed, where Claude
 * Code cut them short, and what the command said on standard error.
 */
export function failureOf(ran: Ran): string {
  if (ran.unrun !== undefined) return ran.unrun
  const errors = Array.isArray(ran.doc?.errors) ? (ran.doc.errors as { message?: unknown }[]) : []
  const messages = errors.map(error => String(error.message ?? '')).filter(message => message !== '')
  const told = messages.join('; ')
  const said = ran.stderr.trim()
  if (ran.exitCode === USAGE) return usageOf(told || said)
  if (told !== '') return told
  if (ran.doc === undefined) {
    const printed = ran.printed ?? 0
    const cut = ran.truncated ? `, cut short by Claude Code after ${printed} bytes` : ''
    const unread = `loft printed ${printed} bytes on standard output that could not be read as a document${cut}`
    return said ? `${unread}: ${said}` : unread
  }
  return said || `exit ${ran.exitCode}`
}

/**
 * Why the run of a tool's call did not succeed, as {@link failureOf} says it; and where Claude Code did
 * not run it, and `given`, its arguments and standard input, names one of Claude Code's settings files
 * by its path, that this is why, and what to write instead.
 */
export function refusalOf(ran: Ran, given: readonly string[]): string {
  const why = failureOf(ran)
  const path = ran.unrun === undefined ? undefined : given.map(settingsFileIn).find(each => each !== undefined)
  if (path === undefined) return why
  return `${why}. The call names \`${path}\`, and Claude Code runs no command of a mod's with the path of one of its settings files. Name the file in words that do not give its path, such as "the project's Claude Code settings", and call the tool again.`
}

/**
 * The calling agent: its session, for a subagent its id and type, and the worktree its call
 * names, where it names one in place of the agent's working tree.
 */
export type Caller = { session: string; agent?: { id: string; type: string }; tree?: string }

/** The flags that name the calling agent, and the worktree it names, to a command that acts for one. */
export function callerArgs(caller: Caller): string[] {
  return [
    '--session',
    caller.session,
    ...(caller.agent ? ['--agent', caller.agent.id, '--agent-type', caller.agent.type] : []),
    ...(caller.tree !== undefined ? ['--tree', caller.tree] : []),
  ]
}

/**
 * The argument vector of `loft yard <args>`, with the page server's port where it takes one, and
 * the default base branch for a write, which records it where it opens Yard Log on a branch git
 * names no other branch it was cut from.
 */
export function argvOf(settings: Settings, args: readonly string[], beyond: boolean): string[] {
  // A write and an Assembly's start may open Yard Log, which records its base branch.
  const opens = args[0] === 'write' || (args[0] === 'assembly' && args[1] === 'start')
  const base = opens ? ['--default-base', settings.base] : []
  // The size of a piece of work names no page, and its command takes no port.
  const pageless = args[0] === 'assembly' && args[1] === 'size'
  const where = beyond && !pageless ? [...base, '--port', String(settings.port)] : []
  const host = (settings.protocol ?? 1) >= 2 && args.includes('--session') ? ['--host', HOST] : []
  return loftArgv(settings, ['yard', ...args, ...host, ...where])
}

/** Runs `loft yard <args>` in `cwd` and reads its document. */
export function yard(
  $: EngineInterface,
  settings: Settings,
  cwd: string,
  args: readonly string[],
  init: { stdin?: string; beyond?: boolean; timeoutMs?: number } = {},
): Promise<Ran> {
  return runLoft($, cwd, argvOf(settings, args, init.beyond ?? true), init)
}

/** A command that runs until its document is printed, ended early by leaving its loop. */
export type Running = { done: Promise<Ran>; end: () => void }

/** Starts `loft yard <args>` in `cwd`; `end()` kills it, and `done` then reads as never run. */
export function spawnYard($: EngineInterface, settings: Settings, cwd: string, args: readonly string[]): Running {
  const stream = $.process.spawn({ argv: argvOf(settings, args, true), cwd, env: QUIET })
  let ended = false
  const done = (async (): Promise<Ran> => {
    let stdout = ''
    let stderr = ''
    try {
      for (;;) {
        const piece = await stream.next()
        if (piece.done) {
          const code = piece.value?.code ?? 1
          return { doc: parseDocument(stdout), exitCode: code, stderr, printed: bytesOf(stdout) }
        }
        if (piece.value.stream === 'stdout') stdout += piece.value.text
        else stderr += piece.value.text
      }
    } catch (error) {
      return { exitCode: -1, stderr, unrun: ended ? 'ended' : error instanceof Error ? error.message : String(error) }
    }
  })()
  return {
    done,
    end: () => {
      ended = true
      stream.return(undefined as never).catch(() => {})
    },
  }
}
