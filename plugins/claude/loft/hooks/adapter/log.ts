// What the Yard hooks read in the documents `loft yard` prints: the stages, the stage active for
// an agent and its working stage, the station of an Assembly's current cycle, the blocks of a
// submission and which of them still wait on the person. Pure, so that each rule is tested on its
// own.

import type { Doc } from '../loft'
import { isObject, records } from '../model'
import { HOST } from './contract'

/** The agent a record names: its session, and for a subagent its id. */
export type Actor = { host?: string; session?: string; agent?: string; agentType?: string }

/** A block as a `loft yard` document gives it. */
export type Block = {
  id: string
  key: string
  kind: string
  stage?: string
  version: { body: Record<string, unknown> }
  answer?: Record<string, unknown> | null
  outcome?: Record<string, unknown> | null
}

/** A stage as `loft yard read` gives it: a block that holds blocks. */
export type Stage = Block & { owner?: Actor | null; blocks: Block[] }

/** Who is asking: the session and its earlier ids in this process, and the subagent, if one. */
export type Asker = { host?: string; sessions: readonly string[]; agent?: string }

export function stagesOf(doc: Doc): Stage[] {
  return records(doc.stages) as unknown as Stage[]
}

export function statusOf(block: Block): string | undefined {
  const status = block.version?.body?.status
  return typeof status === 'string' ? status : undefined
}

/** The station a record names: a stage's body or a stage to write its own, an Assembly its current cycle's. */
export function stationOf(body: Record<string, unknown> | undefined): string | undefined {
  return typeof body?.station === 'string' ? body.station : undefined
}

/** Whether a record's actor is the asking agent. */
export function isAsker(actor: Actor | null | undefined, asker: Asker): boolean {
  if (!actor?.session || !asker.sessions.includes(actor.session)) return false
  if ((actor.host ?? HOST) !== (asker.host ?? HOST)) return false
  return (actor.agent ?? undefined) === asker.agent
}

/** The stage `active` for the asking agent, if it has one. */
export function activeStage(doc: Doc, asker: Asker): Stage | undefined {
  return stagesOf(doc).find(stage => statusOf(stage) === 'active' && isAsker(stage.owner, asker))
}

/**
 * The agent's working stage, as the briefing of a `loft yard read --context` names it, and whether
 * the agent owns it: Yard Log's one rule of the stage an agent works in.
 */
export function workingStage(doc: Doc, asker: Asker): { id: string; owned: boolean } | undefined {
  const context = isObject(doc.context) ? doc.context : undefined
  const stage = isObject(context?.stage) ? context.stage : undefined
  if (typeof stage?.id !== 'string') return undefined
  const owner = stagesOf(doc).find(each => each.id === stage.id)?.owner
  return { id: stage.id, owned: isAsker(owner, asker) }
}

/** The Assembly a `loft yard read` document holds, if it holds one. */
export function assemblyOf(doc: Doc): Record<string, unknown> | undefined {
  const log = isObject(doc.yardLog) ? doc.yardLog : undefined
  return isObject(log?.assembly) ? log.assembly : undefined
}

/** The station of the current cycle of the Assembly a `loft yard read` document holds, if it holds one. */
export function assemblyStation(doc: Doc): string | undefined {
  return stationOf(assemblyOf(doc))
}

/** The last stage that is no longer `planned`: a stage the mod opens goes after it. */
export function lastUnplanned(doc: Doc): Stage | undefined {
  return stagesOf(doc)
    .filter(stage => statusOf(stage) !== 'planned')
    .at(-1)
}

/** Every block of every stage, by key. */
export function blocksByKey(doc: Doc): Map<string, Block> {
  const found = new Map<string, Block>()
  for (const stage of stagesOf(doc)) for (const block of stage.blocks ?? []) found.set(block.key, block)
  return found
}

/** The block with this id, and the id of the stage that holds it. */
export function blockById(doc: Doc, id: string): { block: Block; stage: Stage } | undefined {
  for (const stage of stagesOf(doc)) {
    const block = (stage.blocks ?? []).find(each => each.id === id)
    if (block) return { block, stage }
  }
  return undefined
}

/** An open submission, as `loft yard read` lists it under the agent that sent it. */
export type Submission = { key: string; blocks: string[]; agent: Actor }

/** When a submission was sent, as the page orders open submissions: its time, then the revision it reached. */
function sentOrder(submission: Record<string, unknown>): [number, number] {
  const sent = isObject(submission.sent) ? submission.sent : {}
  const at = typeof sent.at === 'string' ? Date.parse(sent.at) : NaN
  const reached = typeof submission.sentReached === 'number' ? submission.sentReached : typeof sent.revision === 'number' ? sent.revision : 0
  return [Number.isNaN(at) ? 0 : at, reached]
}

/** The open submissions, the oldest sent first, in the order the Yard page lists them. */
export function openSubmissions(doc: Doc): Submission[] {
  return records(doc.submissions)
    .flatMap(group => {
      const agent = (isObject(group.agent) ? group.agent : {}) as Actor
      return records(group.open)
        .filter(each => each.state === undefined || each.state === 'open')
        .map(each => ({ key: String(each.key), blocks: Array.isArray(each.blocks) ? each.blocks.map(String) : [], agent, order: sentOrder(each) }))
    })
    .sort((one, other) => one.order[0] - other.order[0] || one.order[1] - other.order[1] || one.key.localeCompare(other.key))
    .map(({ order: _order, ...submission }) => submission)
}

/** The kinds of block the person answers or decides. */
const ASKED = new Set(['question', 'approval', 'plan'])

/** Whether the person has yet to answer or decide the block. */
export function waits(block: Block): boolean {
  return ASKED.has(block.kind) && !block.answer && !block.outcome
}

/** The blocks of `keys` that still wait on the person, in that order. */
export function waitingAmong<B extends Block>(blocks: ReadonlyMap<string, B>, keys: readonly string[]): B[] {
  return keys.flatMap(key => {
    const block = blocks.get(key)
    return block && waits(block) ? [block] : []
  })
}

/** The blocks of a submission that still wait on the person, in the submission's order. */
export function waitingOf(doc: Doc, submission: string): Block[] {
  const sent = openSubmissions(doc).find(each => each.key === submission)
  return sent ? waitingAmong(blocksByKey(doc), sent.blocks) : []
}

/** The page's address for the branch's own Yard Log, where a page server serves it. */
export function pageOf(doc: Doc | undefined): string | undefined {
  const page = doc?.page
  return isObject(page) && page.available === true && typeof page.url === 'string' ? page.url : undefined
}

/**
 * The part of a minted block id that names who mints it: the subagent's id, or the session's,
 * cut to eight letters and digits. Two sessions, or two subagents asking at one revision, never
 * mint one id; the same agent minting for the same task does.
 */
export function whoOf(caller: { session: string; agent?: { id: string } }): string {
  return (caller.agent?.id ?? caller.session)
    .toLowerCase()
    .replace(/[^a-z0-9]/g, '')
    .slice(0, 8)
}

/** A block id made of words: lowercase letters, digits and hyphens, starting with a letter. */
export function idOf(...words: string[]): string {
  const joined = words
    .join('-')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
  return /^[a-z]/.test(joined) ? joined : `x-${joined}`
}
