// The Loft plugin's one hooks module: Yard Client. The events Yard records around Claude Code's own
// handling are hooked here, and first, so that a tool call one of Yard's own hooks answers is still
// recorded; then Yard registers its own hooks (the Feature "The Loft plugin"). A turn's end also
// starts the next station of an Assembly from its brief, where the turn moved it on to a new cycle
// (the Feature "Start each station from its inputs").

import type { Register } from 'claude-code'

import { eventsOfToolCall, eventsOfTurnEnd, eventsOfTurnStart } from './adapter/events/events'
import { ensureYard, ensureYardAtTurn, registerYard, turnOnIfAsked } from './adapter/index'
import { state } from './adapter/state'
import { startFromBrief } from './adapter/stations'

export const register: Register = (on, options) => {
  on('session.start', async ($, e, next) => {
    state.isInteractive = e.isInteractive
    // Yard's tools are registered here, before the session's first turn; a check that fails runs
    // again at the main agent's next turn.
    await $.session.id().then(session => ensureYard($, e.cwd, session)).catch(() => {})
    return next(e)
  })

  // The main agent's turn turns Yard Client on where no session start did, or where it waited and
  // the turn's prompt asked for it, or registers its tools again where Claude Code no longer lists
  // them, and the turn's events are recorded, the first turn served's too: one hook for all, since
  // Claude Code takes one hook for each event without a matcher from a module.
  on('turn.start', async ($, e, next) => {
    if (!e.agentId) {
      await ensureYardAtTurn($).catch(() => {})
      await turnOnIfAsked($).catch(() => {})
    }
    return eventsOfTurnStart($, e, next)
  })

  on('tool.call', ($, e, next) => eventsOfToolCall($, e, next))

  on('turn.complete', async ($, e, next) => {
    const ended = await next(e)
    await eventsOfTurnEnd($, e)
    if (state.isOn) await startFromBrief($, e).catch(() => {})
    return ended
  })

  registerYard(on, options)
}
