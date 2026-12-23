// Each station of an Assembly starts from its brief (the Feature "Start each station from its
// inputs"). When the main agent's turn ends with its answer, and the Assembly its session works on
// stands in a cycle other than the one the conversation last worked in, the mod compacts the
// conversation, keeping nothing of the work at earlier stations, and then submits the station's
// brief, as `loft yard assembly brief` gives it, as the prompt of the next turn. It compacts and
// never clears or loads another conversation, so the terminal keeps the whole conversation for the
// person. The cycle the conversation last worked in is kept with the conversation, so a resumed
// session carries it. A conversation that keeps none yet takes the one the Assembly stands in as
// its own, unless its session recorded work in Yard Log before that cycle began, as when the whole
// of Intent ran in its first turn: it then starts the station from its brief as well. A compaction
// is refused while a turn runs, so it is tried again shortly; one vetoed, or refused for too long,
// submits no brief, and the next turn's end tries again. A session a program drives (`claude -p`,
// the SDK) cannot compact, so there a refused compaction gives way to the brief alone, and the
// Assembly moves on all the same. It calls Claude Code's compaction and prompt, and hooks neither
// event.

import { atom, read, update } from 'claude-code'
import type { EngineInterface } from 'claude-code'

import type { StationWorked } from '../../types'
import { isObject } from '../model'
import type { TurnCompleteEvent } from '../shared'
import { callerArgs, succeeded } from './run'
import { callerOf, run, state } from './state'

/** The Assembly and the cycle the conversation last worked in, kept with the conversation. */
const worked = atom({ plugin: 'loft', key: 'yardStation' } as const, null as StationWorked | null, { shape: 'yard-station-1' })

/** How long to wait before compacting again while a turn still runs, and how many times to try. */
export const RETRY_MS = 500
const TRIES = 20

/**
 * A station's brief, as `loft yard assembly brief` gives it; `workedEarlier` says whether the
 * session recorded work in Yard Log before the cycle began.
 */
export type Brief = { assembly: string; name: string; station: string; cycle: string; number: number; workedEarlier: boolean; text: string }

/** The brief a `loft yard assembly brief` document gives, where it gives one. */
export function briefFrom(doc: Record<string, unknown>): Brief | undefined {
  const { assembly, station, cycle, text } = doc
  if (doc.outcome !== 'briefed' || !isObject(assembly) || !isObject(station) || !isObject(cycle) || typeof text !== 'string') return undefined
  if (typeof assembly.key !== 'string' || typeof cycle.key !== 'string') return undefined
  return {
    assembly: assembly.key,
    name: typeof assembly.name === 'string' ? assembly.name : assembly.key,
    station: typeof station.title === 'string' ? station.title : String(station.id ?? ''),
    cycle: cycle.key,
    number: typeof cycle.number === 'number' ? cycle.number : 1,
    workedEarlier: doc.workedEarlier === true,
    text,
  }
}

/** What the compaction's summary keeps: nothing of the work at earlier stations, which Yard Log keeps. */
export function instructionsOf(brief: Brief): string {
  return [
    `The Assembly ${brief.name} moves on to ${brief.station}, cycle ${brief.number}.`,
    'Keep nothing of the work done at earlier stations: Yard Log keeps it, and the next prompt gives this station everything it takes from them.',
    'Summarize in a few lines only how the person asked you to work, where they did.',
  ].join(' ')
}

/**
 * Starts the next station from its brief, where the turn that ended, `e`, is the main agent's, ended
 * with its answer, and left the Assembly in a cycle the conversation has not worked in. A
 * conversation that keeps no cycle of the Assembly takes the current one as its own, unless its
 * session worked before that cycle began. One already being moved to the cycle is left to that.
 */
export async function startFromBrief($: EngineInterface, e: TurnCompleteEvent): Promise<void> {
  if (e.agentId !== undefined || e.reason !== 'answer') return
  const brief = await briefOf($)
  if (brief === undefined) return
  const before = await read($, worked)
  if (before?.assembly === brief.assembly && before.cycle === brief.cycle) return
  if (before?.assembly !== brief.assembly && !brief.workedEarlier) {
    await keep($, brief)
    return
  }
  if (state.movingTo === brief.cycle) return
  state.movingTo = brief.cycle
  $.clock.after(0, () => void moveTo($, brief, TRIES))
}

/** The brief `loft yard assembly brief` gives the session's main agent, where it gives one. */
async function briefOf($: EngineInterface): Promise<Brief | undefined> {
  const cwd = await $.session.cwd()
  const caller = await callerOf($, undefined)
  const ran = await run($, cwd, ['assembly', 'brief', ...callerArgs(caller)])
  return succeeded(ran) ? briefFrom(ran.doc) : undefined
}

/** Keeps `brief`'s Assembly and cycle as the ones the conversation works in. */
function keep($: EngineInterface, brief: Brief) {
  return update($, worked, () => ({ assembly: brief.assembly, cycle: brief.cycle }), { lasts: 'transcript' })
}

/**
 * Compacts the conversation for `brief`'s station, then submits the brief; `tries` bounds the waits
 * for the turn to end. A session a program drives, which cannot compact, takes the brief alone. It
 * stops where a later cycle has taken the place of `brief`'s.
 */
async function moveTo($: EngineInterface, brief: Brief, tries: number): Promise<void> {
  const isCurrent = () => state.movingTo === brief.cycle
  if (!isCurrent()) return
  let isGivenUp = false
  try {
    const compacted = await $.session.compact({ instructions: instructionsOf(brief) })
    isGivenUp = typeof compacted.skip === 'string'
  } catch {
    if (state.isInteractive && tries > 1) {
      $.clock.after(RETRY_MS, () => void moveTo($, brief, tries - 1))
      return
    }
    isGivenUp = state.isInteractive
  }
  try {
    if (!isGivenUp && isCurrent()) await submit($, brief)
  } finally {
    if (isCurrent()) state.movingTo = undefined
  }
}

/** Keeps `brief`'s cycle as the conversation's and submits the brief as the next turn's prompt. */
async function submit($: EngineInterface, brief: Brief) {
  await keep($, brief)
  await $.prompt.submit({ text: brief.text })
}
