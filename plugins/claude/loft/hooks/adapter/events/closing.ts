// The tool calls that close a Yard Log, which keeps no event from then on, whenever the event was
// made (the Feature "Record a session's events"): such a call waits until what the mod keeps is
// posted, and the session is told of what was not.

import type { EngineInterface } from 'claude-code'

import { flushKept, unrecorded, type Outbox } from '../outbox'
import { numbersOf, type LeftOut } from '../unposted'
import { commandWithin, loftRuns, type Word } from './shell'

/**
 * How long a call that closes a Yard Log waits for the posts, in milliseconds: Claude Code gives a
 * hook 10 seconds of its own, and waiting for a post that another hook began counts toward them.
 */
const MOST_MS = 5000

/**
 * Whether Yard's `command` closes the Yard Log of the agent that gives it: `close`, or `assembly` with
 * the action that ships it, or that records its own pull request as merged, rather than one of a
 * sub-assembly's that `task` names.
 */
function closes(command: unknown, action: unknown, state: unknown, task: unknown): boolean {
  if (command !== 'assembly') return command === 'close'
  const [does, stands] = [action, state].map(value => String(value).toLowerCase())
  return does === 'ship' || (does === 'pr' && stands === 'merged' && task === undefined)
}

/** What `words` give the option `flag`, as `--flag value` or `--flag=value`. */
function optionOf(words: string[], flag: string): string | undefined {
  const at = words.indexOf(flag)
  return at === -1 ? words.find(word => word.startsWith(`${flag}=`))?.slice(flag.length + 1) : words[at + 1]
}

/** Whether `loft`, given `run`, closes the Yard Log of the agent that runs it. */
function runCloses(run: Word[]): boolean {
  const words = run.map(word => word.text)
  const [yard, command, action] = words
  return yard === 'yard' && closes(command, action, optionOf(words, '--state'), optionOf(words, '--task'))
}

/** Whether the tool call `e` closes a Yard Log if it succeeds: by one of Yard's tools, or by its command in the shell. */
export function closesLog(e: Record<string, unknown>): boolean {
  if (e.tool === 'Bash') return typeof e.command === 'string' && loftRuns(e.command, commandWithin).some(runCloses)
  const command = /^mcp__loft__yard_(\w+)$/.exec(String(e.tool))?.[1]
  return closes(command, e.action, e.state, e.task)
}

/**
 * Posts what `box` keeps before a call that closes a Yard Log runs, once `told`, the events still
 * being read, are kept too: for at most MOST_MS. Gives what is still not recorded then, if anything is.
 */
export async function postBeforeClosing($: EngineInterface, box: Outbox, told: Promise<void>): Promise<LeftOut | undefined> {
  let expire!: () => void
  const late = new Promise<boolean>(resolve => (expire = () => resolve(true)))
  const timer = $.clock.after(MOST_MS, expire)
  const posted = told.then(() => flushKept($, box)).then(() => false, () => false)
  const isLate = await Promise.race([posted, late])
  timer.cancel()
  const tally = unrecorded(box)
  if (tally.events === 0) return undefined
  return { ...tally, reason: isLate ? `no page server answered within ${MOST_MS / 1000} seconds` : box.unposted.reason }
}

/** Tells the session what the Yard Log that a call closed leaves out. */
export function tellLeftOut($: EngineInterface, left: LeftOut): void {
  const told = `The Yard Log closed before Yard recorded ${numbersOf(left)}, and leaves them out: ${left.reason}.`
  $.ui.toast(told, { timeoutMs: 15000 })
}
