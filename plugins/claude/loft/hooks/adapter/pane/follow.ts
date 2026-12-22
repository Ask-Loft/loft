// The Yard pane's command and its follow of Yard Log: `/yard-pane` opens the pane, which reads the
// Yard Log of the session's working tree whole, then every second only what changed since the
// revision it shows, while a surface draws it, and stops once the pane is closed. It never marks a
// revision read (the Feature "Follow Yard Log in a pane").

import type { EngineInterface, On, Timer } from 'claude-code'

import type { YardPane } from '../../../types'

import { callerArgs, failureOf, succeeded } from '../run'
import { callerOf, run, state } from '../state'
import { browserOf, paneOf, setBrowser, setPane } from './atoms'
import { showPage } from './browser'
import { answerOf, followed } from './model'

/** The pane's id, which its `ui.render` hook names as `requestId`. */
export const PANE = 'yard'
const COMMAND = 'yard-pane'
/** How often an open pane reads what changed. */
const FOLLOW = 1000

/**
 * What the module keeps of the follow: its timer; the read under way, if one is, and whether another
 * is asked for after it; the epoch, which an open moves on so that a read begun before it writes
 * nothing; the notice an answer left for the next write; whether an open asked for the Yard
 * page in Desktop's browser pane that no read has yet brought the address of; and the view and
 * failure the last read ended with, which a caller of `readPane` is given.
 */
const following = {
  timer: undefined as Timer | undefined,
  reading: undefined as Promise<void> | undefined,
  again: false,
  epoch: 0,
  notice: undefined as string | null | undefined,
  isPageAsked: false,
  read: { view: null, failure: null } as Read,
}

/** What a read of Yard Log ended with: the view, and why the read failed, if it did. */
type Read = Pick<YardPane, 'view' | 'failure'>

/** Offers `/yard-pane` for the session, to run even while a turn runs. */
export async function registerCommand($: EngineInterface) {
  await $.command.register({ name: COMMAND, description: "Follow the branch's Yard Log in a pane, and answer there", immediate: true })
}

/**
 * Opens the pane, or shows it again, read whole, and follows Yard Log while it stays open; the
 * first read that brings the Yard page's address shows the page in Desktop's browser pane.
 */
async function openPane($: EngineInterface) {
  following.epoch++
  following.isPageAsked = true
  following.read = { view: null, failure: null }
  await setPane($, () => ({ view: null, failure: null, notice: null }))
  const opened = await $.ui.open({ id: PANE, title: 'Yard' })
  const read = await readPane($)
  following.timer ??= $.clock.every(FOLLOW, () => void tick($))
  return { opened, read }
}

/** Shows the Yard page in Desktop's browser pane, without holding up the read that brought it. */
function askBrowser($: EngineInterface, page: string) {
  following.isPageAsked = false
  showBeside($, page)
}

/**
 * Shows the Yard page at `page` in Desktop's browser pane, without holding up the caller: in the
 * tab that shows the page already, else in a new one.
 */
export function showBeside($: EngineInterface, page: string) {
  void (async () => {
    const shown = await showPage($, page, (await browserOf($))?.tab ?? null)
    if (shown) await setBrowser($, shown)
  })().catch(() => {
    // A pane closed or a module reloaded meanwhile: the next open asks again.
  })
}

async function tick($: EngineInterface) {
  const open = (await $.ui.panes()).find(each => each.id === PANE)
  if (!open) {
    following.timer?.cancel()
    following.timer = undefined
    return
  }
  if (open.isPlaced && open.isShown) await readPane($)
}

/**
 * Reads what changed since the revision shown, and keeps `notice`, where an answer gives one, for
 * the same write. A read asked for while one is under way runs once that one ends; either way, it
 * settles once Yard Log is read as the caller asked, with what that read ended with.
 */
export function readPane($: EngineInterface, notice?: string | null): Promise<Read> {
  if (notice !== undefined) following.notice = notice
  following.again = true
  following.reading ??= (async () => {
    try {
      while (following.again) {
        following.again = false
        await readOnce($)
      }
    } finally {
      following.reading = undefined
    }
  })()
  return following.reading.then(() => following.read)
}

/**
 * One read: since the revision shown, or whole where nothing is shown yet or the read names another
 * tree, branch or Yard Log than the one shown. A read that changes nothing writes nothing, and one
 * an open overtook is read again.
 */
async function readOnce($: EngineInterface) {
  const epoch = following.epoch
  const held = await paneOf($)
  const shown = held.view ?? undefined
  let ran = await readSince($, shown?.revision)
  let view = succeeded(ran) ? followed(shown, ran.doc) : shown
  if (view === undefined && shown !== undefined) {
    // Another Yard Log than the one shown: nothing of the one shown stays, read or not.
    ran = await readSince($, undefined)
    view = succeeded(ran) ? followed(undefined, ran.doc) : undefined
  }
  if (epoch !== following.epoch) {
    following.again = true
    return
  }
  const failure = succeeded(ran) ? null : failureOf(ran)
  following.read = { view: view ?? null, failure }
  if (following.isPageAsked && view?.page) askBrowser($, view.page)
  const notice = following.notice
  following.notice = undefined
  if (view === shown && failure === held.failure && notice === undefined) return
  await setPane($, before => ({ ...before, view: view ?? null, failure, notice: notice === undefined ? before.notice : notice }))
}

/** One `loft yard read` for the session's main agent, since `since` where given, else whole. */
async function readSince($: EngineInterface, since: number | undefined) {
  const [caller, cwd] = await Promise.all([callerOf($, undefined), $.session.cwd()])
  return run($, cwd, ['read', ...callerArgs(caller), ...(since === undefined ? [] : ['--since', String(since)])])
}

/**
 * Hooks `/yard-pane`, and starts the follow over for a module just loaded. While Yard Client is
 * off, the command is not offered, and a run of it opens nothing and reads nothing.
 */
export function registerPane(on: On) {
  following.timer?.cancel()
  Object.assign(following, { timer: undefined, reading: undefined, again: false, epoch: 0, notice: undefined, isPageAsked: false, read: { view: null, failure: null } })
  on('command.run', { command: COMMAND }, async $ => {
    if (!state.isOn) return { text: 'Yard Client is off in this session.' }
    const { opened, read } = await openPane($)
    const isDesktop = (await $.session.surfaces()).includes('desktop')
    return { text: answerOf(read, opened.isPlaced, isDesktop) }
  })
}
