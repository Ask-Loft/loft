// Yard's tools: what each takes, how its input is checked, and the `loft yard` command it runs
// (the Feature "Yard's tools"). Pure.

import type { ToolSpec } from 'claude-code'

import { ASSEMBLES, NAMES_BRANCH } from './contract'
import { isObject } from '../model'
import { pageOf } from './log'
import { callerArgs, type Caller } from './run'

export type ToolName = 'yard_read' | 'yard_write' | 'yard_wait' | 'yard_withdraw' | 'yard_close' | 'yard_published' | 'yard_assembly'

type Field = {
  type: 'integer' | 'boolean' | 'string' | 'array'
  description: string
  isRequired?: boolean
  oneOf?: readonly string[]
  /** The yard protocol from which the tool takes the field, where not every one does. */
  since?: number
}

/** The actions `yard_assembly` takes, each running `loft yard assembly` with it. */
const ASSEMBLY_ACTIONS = ['start', 'back', 'pause', 'resume', 'pr'] as const

/** The states of a pull request, which a forge's command line gives in letters of any case. */
const PULL_STATES = ['open', 'closed', 'merged'] as const

/** The worktree a call names in place of the agent's working tree. */
const TREE: Field = {
  type: 'string',
  description:
    "A directory of the worktree whose Yard Log to reach, of this repository or another, in place of your working tree: the worktree that holds your working stage, else your own directory.",
}

/** The branch a call means, which the worktree it reaches is to be on. */
const BRANCH: Field = {
  type: 'string',
  description:
    'The branch you mean, which the worktree this call reaches is to be on: name it beside `tree`. Where the worktree is on another branch by then, the call is refused and changes nothing.',
  since: NAMES_BRANCH,
}

const FIELDS: Record<ToolName, Record<string, Field>> = {
  yard_read: {
    since: { type: 'integer', description: 'Return only what changed after this revision.' },
    reports: {
      type: 'boolean',
      description: "Return each loft block's report, which is otherwise given by its size in bytes and the number of items of each list it counts; best with `since`.",
    },
    tree: TREE,
    branch: BRANCH,
  },
  yard_write: {
    batch: {
      type: 'array',
      description: 'The blocks to write, each an object with its id and kind, as the yard skill describes.',
      isRequired: true,
    },
    basedOn: { type: 'integer', description: 'The revision last read: a block changed since then is refused.' },
    send: { type: 'boolean', description: "Send the batch's questions, approvals and plans to the person." },
    parent: {
      type: 'string',
      description:
        "The parent of the wave whose Yard Log this writes: the parent's branch and the id of its stage for this wave, as `<branch>:<stage id>`. That branch becomes the base branch of a Yard Log the write opens; one already open takes a parent once, and only where its base branch is that branch.",
      since: NAMES_BRANCH,
    },
    tree: TREE,
    branch: BRANCH,
  },
  yard_wait: { submission: { type: 'string', description: "The submission's key, as `yard_write` gave it.", isRequired: true }, tree: TREE, branch: BRANCH },
  yard_withdraw: { submission: { type: 'string', description: "The submission's key.", isRequired: true }, tree: TREE, branch: BRANCH },
  yard_close: {
    drop: {
      type: 'string',
      description:
        "Drop the branch's Assembly, as the person asked, with their reason in their words: final, and only an Assembly's Yard Log takes it.",
    },
    tree: TREE,
    branch: BRANCH,
  },
  yard_published: {
    branch: { type: 'string', description: 'The branch whose Yard Log the merge brought into the base branch.', isRequired: true },
    note: { type: 'string', description: 'A note on the publish, in Markdown.' },
    tree: TREE,
  },
  yard_assembly: {
    action: {
      type: 'string',
      description:
        "What to do: `start` starts an Assembly on the branch you are on, which you cut for it first, and opens the branch's Yard Log as the Assembly's; `back` sends it back to an earlier station, `pause` stops it where it stands and `resume` lifts the person's pause, each only as the person asked in the chat, recorded for them; `pr` records the pull request of the approved ship request as the forge's own command line gave it.",
      isRequired: true,
      oneOf: ASSEMBLY_ACTIONS,
    },
    name: { type: 'string', description: "With `start`, the Assembly's name; the branch's name where none is given." },
    to: { type: 'string', description: 'Required with `back`: the id of the station the person sends the Assembly back to, one before its own.' },
    reason: { type: 'string', description: "Required with `back`: the person's reason, in their words; with `pause`, their reason where they gave one." },
    url: { type: 'string', description: "Required with `pr`: the pull request's address, as the forge gives it." },
    number: { type: 'integer', description: "Required with `pr`: the pull request's number, 1 or more." },
    state: { type: 'string', description: 'Required with `pr`: its state, as the forge gives it.', oneOf: PULL_STATES },
    commit: { type: 'string', description: 'Required with `pr` and the state `open`: the commit you pushed to it.' },
    mergeCommit: { type: 'string', description: 'Required with `pr` and the state `merged`: the merge commit, which ships the Assembly.' },
    mergedAt: { type: 'string', description: 'With `pr` and the state `merged`, when the forge merged it, in RFC 3339.' },
    tree: TREE,
    branch: BRANCH,
  },
}

const DESCRIPTIONS: Record<ToolName, string> = {
  yard_read:
    "Read the branch's Yard Log: all of it, or what changed since a revision, each loft block's report by its size and its lists' counts unless `reports` asks for it. Gives the revision and the page's address.",
  yard_write:
    "Write a batch of blocks to the branch's Yard Log, opening it on the first write; with `send`, send its questions, approvals and plans to the person.",
  yard_wait:
    'Wait until the person answers a submission on the page or in the dialog, or it is withdrawn or Yard Log closed. Holds the turn until then.',
  yard_withdraw: 'Withdraw an open submission.',
  yard_close:
    "Close the branch's Yard Log once its work is done; it then takes no more writes. Leave an Assembly's Yard Log for the record of its merge to close: closed, it still takes that record once the person approved the ship request, or while a pull request is recorded as open. It closes your own directory's Yard Log unless `tree` names another. With `drop` and the person's reason, it drops the branch's Assembly.",
  yard_published: 'On the base branch, once `loft publish` is committed, record the publish in the Yard Log the merge brought in.',
  yard_assembly:
    "Act on the branch's Assembly: `start` starts one and gives its key and the short form of it, its name, its stages and the page's address; `back` sends it back to an earlier station with the person's reason; `pause` and `resume` stop it and carry it on, as the person asked; `pr` records its pull request, and once merged, ships it.",
}

export const TOOL_NAMES = Object.keys(FIELDS) as ToolName[]

/** The tools a `loft` of `protocol` serves: `yard_assembly` from protocol 5 on, every other one always. */
export function toolsOf(protocol: number): ToolName[] {
  return TOOL_NAMES.filter(name => name !== 'yard_assembly' || protocol >= ASSEMBLES)
}

/** The fields a tool takes where the `loft` that runs speaks `protocol`. */
function fieldsOf(name: ToolName, protocol: number): Record<string, Field> {
  return Object.fromEntries(Object.entries(FIELDS[name]).filter(([, { since }]) => since === undefined || protocol >= since))
}

/** The tool as `$.tool.register` takes it, for a `loft` of `protocol`. */
export function specOf(name: ToolName, protocol: number): ToolSpec {
  const fields = fieldsOf(name, protocol)
  return {
    name,
    description: DESCRIPTIONS[name],
    isDeferred: false,
    inputSchema: {
      type: 'object',
      properties: Object.fromEntries(
        Object.entries(fields).map(([field, { type, description, oneOf }]) => [
          field,
          type === 'array'
            ? { type, description, items: { type: 'object' } }
            : { type, description, ...(oneOf ? { enum: [...oneOf] } : {}) },
        ]),
      ),
      required: Object.entries(fields)
        .filter(([, field]) => field.isRequired)
        .map(([field]) => field),
      additionalProperties: false,
    },
  }
}

/** The keys a tool call carries beside the tool's own arguments. */
const RESERVED = new Set(['tool', 'tool_use_id', 'agentId', 'requestMeta', 'consent'])

const fits = (type: Field['type'], value: unknown) =>
  type === 'integer'
    ? Number.isInteger(value) && (value as number) >= 0
    : type === 'array'
      ? Array.isArray(value) && value.every(each => typeof each === 'object' && each !== null && !Array.isArray(each))
      : typeof value === type

/** The fields each action of `yard_assembly` needs beside it, and those a pull request's state needs. */
const NEEDED: Record<string, readonly string[]> = { back: ['to', 'reason'], pr: ['url', 'number', 'state'] }
const NEEDED_IN: Record<string, string> = { open: 'commit', merged: 'mergeCommit' }

/** The fault of a `yard_assembly` call that leaves out a field its action needs, if it does. */
function leftOut(args: Record<string, unknown>): string | undefined {
  const { action, state } = args
  const absent = NEEDED[String(action)]?.find(field => args[field] === undefined)
  if (absent !== undefined) return `the field \`${absent}\` is required with the action \`${String(action)}\`.`
  const commit = action === 'pr' ? NEEDED_IN[String(state)] : undefined
  if (commit === undefined || args[commit] !== undefined) return undefined
  return `the field \`${commit}\` is required with the action \`pr\` and the state \`${String(state)}\`.`
}

/**
 * The input's arguments, a value of a fixed list in the list's own letters, or the fault that names
 * the field at fault, which may be one the tool takes only from a protocol later than `protocol`.
 */
export function argumentsOf(name: ToolName, e: Record<string, unknown>, protocol: number): { args: Record<string, unknown> } | { fault: string } {
  const fields = fieldsOf(name, protocol)
  const args: Record<string, unknown> = {}
  for (const [field, value] of Object.entries(e)) {
    if (RESERVED.has(field) || value === undefined) continue
    const expected = fields[field]
    if (!expected) return { fault: `\`${name}\` takes no field \`${field}\`.` }
    if (!fits(expected.type, value)) return { fault: `\`${name}\`: the field \`${field}\` must be ${article(expected.type)}.` }
    const listed = expected.oneOf?.find(each => each === String(value).toLowerCase())
    if (expected.oneOf && listed === undefined) {
      return { fault: `\`${name}\`: the field \`${field}\` must be one of ${expected.oneOf.map(each => `\`${each}\``).join(', ')}.` }
    }
    args[field] = listed ?? value
  }
  for (const [field, { isRequired }] of Object.entries(fields)) {
    if (isRequired && args[field] === undefined) return { fault: `\`${name}\`: the field \`${field}\` is required.` }
  }
  const absent = name === 'yard_assembly' ? leftOut(args) : undefined
  return absent === undefined ? { args } : { fault: `\`${name}\`: ${absent}` }
}

function article(type: Field['type']): string {
  return type === 'integer' ? 'a whole number of 0 or more' : type === 'array' ? 'a list of objects' : `a ${type}`
}

/**
 * The `loft yard` command a call runs: its arguments, and what it reads on standard input.
 * `yard_wait` runs its own wait, asking in Claude Code's dialog meanwhile (`waitOn`).
 */
export function commandOf(name: Exclude<ToolName, 'yard_wait'>, args: Record<string, unknown>, caller: Caller): { args: string[]; stdin?: string } {
  const who = callerArgs(caller)
  switch (name) {
    case 'yard_read':
      // The agent's own read records the revision it read.
      return {
        args: [
          'read',
          ...(args.since !== undefined ? ['--since', String(args.since)] : []),
          ...(args.reports === true ? ['--reports'] : []),
          '--mark-read',
          ...who,
        ],
      }
    case 'yard_write':
      return {
        args: [
          'write',
          '--input',
          '-',
          ...(args.send === true ? ['--send'] : []),
          ...(args.basedOn !== undefined ? ['--based-on', String(args.basedOn)] : []),
          ...(args.parent !== undefined ? ['--parent', String(args.parent)] : []),
          ...who,
        ],
        stdin: JSON.stringify(args.batch),
      }
    case 'yard_withdraw':
      return { args: ['withdraw', '--submission', String(args.submission), ...who] }
    case 'yard_close':
      return { args: ['close', ...(args.drop !== undefined ? ['--drop', String(args.drop)] : []), ...who] }
    case 'yard_published':
      return {
        args: ['published', '--branch', String(args.branch), ...(args.note !== undefined ? ['--note', String(args.note)] : []), ...who],
      }
    case 'yard_assembly':
      return {
        args: ['assembly', String(args.action), ...assemblyArgs(args), ...who],
      }
  }
}

/** The options of `loft yard assembly` a `yard_assembly` call gives, each where it is given. */
const ASSEMBLY_FLAGS = [
  ['name', '--name'],
  ['to', '--to'],
  ['reason', '--reason'],
  ['url', '--url'],
  ['number', '--number'],
  ['state', '--state'],
  ['commit', '--commit'],
  ['mergeCommit', '--merge-commit'],
  ['mergedAt', '--merged-at'],
] as const

function assemblyArgs(args: Record<string, unknown>): string[] {
  return ASSEMBLY_FLAGS.flatMap(([field, flag]) => (args[field] !== undefined ? [flag, String(args[field])] : []))
}

/** The page's address a started Assembly's document gives, where a page server serves it. */
export function startedPage(doc: unknown): string | undefined {
  if (!isObject(doc) || doc.outcome !== 'started') return undefined
  return pageOf(doc) || undefined
}
