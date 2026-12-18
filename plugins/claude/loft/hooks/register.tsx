// The Loft plugin's one hooks module: Yard Client. The events Yard records around Claude Code's own
// handling are hooked here, and first, so that a tool call one of Yard's own hooks answers is still
// recorded; then Yard registers its own hooks (the Feature "The Loft plugin").

import type { Register } from 'claude-code'

import { eventsOfToolCall, eventsOfTurnEnd, eventsOfTurnStart } from './adapter/events/events'
import { ensureYard, ensureYardAtTurn, registerYard } from './adapter/index'

export const register: Register = (on, options) => {
  on('session.start', async ($, e, next) => {
    // Yard's tools are registered here, before the session's first turn; a check that fails runs
    // again at the main agent's next turn.
    await $.session.id().then(session => ensureYard($, e.cwd, session)).catch(() => {})
    return next(e)
  })

  // The main agent's turn turns Yard Client on where no session start did, or registers its tools
  // again where Claude Code no longer lists them, and the turn's events are recorded: one hook for
  // both, since Claude Code takes one hook for each event without a matcher from a module.
  on('turn.start', async ($, e, next) => {
    if (!e.agentId) await ensureYardAtTurn($).catch(() => {})
    return eventsOfTurnStart($, e, next)
  })

  on('tool.call', ($, e, next) => eventsOfToolCall($, e, next))

  on('turn.complete', async ($, e, next) => {
    const ended = await next(e)
    await eventsOfTurnEnd($, e)
    return ended
  })

  registerYard(on, options)
}
