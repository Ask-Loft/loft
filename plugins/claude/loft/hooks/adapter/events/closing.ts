// The tool calls that close a Yard Log, which keeps no event from then on, whenever the event was
// made (the Feature "Record a session's events"): such a call waits until what the mod keeps is
// posted, and the session is told of what was not.

import type { EngineInterface } from 'claude-code'

import { counted } from '../../model'
import { flushKept, unrecorded, type Outbox } from '../outbox'
import { reasonOf, type Tally } from '../unposted'
import { loftRuns, type Word } from './shell'

/**
 * How long a call that closes a Yard Log waits for the posts, in milliseconds: Claude Code gives a
 * hook 10 seconds of its own, and waiting for a post that another hook began counts toward them.
 */
const MOST_MS = 5000

/** Whether the pull request a call records merged, and is the Assembly's own rather than a sub-assembly's that `task` names. */
const isOwnMerge = (state: unknown, task: unknown) => String(state).toLowerCase() === 'merged' && task === undefined

/** What `words` give the option `flag`, as `--flag value` or `--flag=value`. */
function optionOf(words: string[], flag: string): string | undefined {
  const at = words.indexOf(flag)
  return at === -1 ? words.find(word => word.startsWith(`${flag}=`))?.slice(flag.length + 1) : words[at + 1]
}

/** Whether `loft`, given `run`, closes the Yard Log of the agent that runs it. */
function closes(run: Word[]): boolean {
  const words = run.map(word => word.text)
  const [yard, command, action] = words
  if (yard !== 'yard') return false
  if (command !== 'assembly') return command === 'close'
  return action === 'ship' || (action === 'pr' && isOwnMerge(optionOf(words, '--state'), optionOf(words, '--task')))
}

/** Whether the tool call `e` closes a Yard Log if it succeeds: by one of Yard's tools, or by its command in the shell. */
export function closesLog(e: Record<string, unknown>): boolean {
  if (e.tool === 'mcp__loft__yard_close') return true
  if (e.tool === 'mcp__loft__yard_assembly') {
    const action = String(e.action).toLowerCase()
    return action === 'ship' || (action === 'pr' && isOwnMerge(e.state, e.task))
  }
  return e.tool === 'Bash' && typeof e.command === 'string' && loftRuns(e.command).some(closes)
}

/** What the mod had not posted as a call that closes a Yard Log ran, and why. */
export type LeftOut = Tally & { reason: string }

/**
 * Posts what `box` keeps before a call that closes a Yard Log runs, once `told`, the events still
 * being read, are kept too: for at most MOST_MS. Gives what is still not recorded then, if anything is.
 */
export async function postBeforeClosing($: EngineInterface, box: Outbox, told: Promise<void>): Promise<LeftOut | undefined> {
  let isLate = false
  await new Promise<void>(resolve => {
    const timer = $.clock.after(MOST_MS, () => {
      isLate = true
      resolve()
    })
    void told
      .then(() => flushKept($, box))
      .catch(() => {})
      .then(() => {
        timer.cancel()
        resolve()
      })
  })
  const tally = unrecorded(box)
  if (tally.events === 0) return undefined
  return { ...tally, reason: isLate ? `no page server answered within ${MOST_MS / 1000} seconds` : (box.unposted.reason ?? reasonOf('')) }
}

/** Tells the session what the Yard Log that a call closed leaves out. */
export function tellLeftOut($: EngineInterface, { events, requests, reason }: LeftOut): void {
  const why = reason.replace(/\.$/, '')
  $.ui.toast(
    `The Yard Log closed before Yard recorded ${counted(events, 'event', 'events')} of this session (model requests: ${requests}), and leaves them out: ${why}.`,
    { timeoutMs: 15000 },
  )
}
