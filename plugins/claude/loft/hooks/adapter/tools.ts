// Yard's tools: what each takes, how its input is checked, and the `loft yard` command it runs
// (the Feature "Yard's tools"). Pure.

import type { ToolSpec } from 'claude-code'

import { ASSEMBLES, PROTOCOL_ACTIONS } from './contract'
import { isObject } from '../model'
import { pageOf } from './log'
import { callerArgs, type Caller } from './run'

export type ToolName = 'yard_read' | 'yard_write' | 'yard_wait' | 'yard_withdraw' | 'yard_close' | 'yard_published' | 'yard_assembly'

type Field = { type: 'integer' | 'boolean' | 'string' | 'array'; description: string; isRequired?: boolean; oneOf?: readonly string[] }

/**
 * The actions `yard_assembly` takes, each running `loft yard assembly` with it, where the `loft` the
 * mod runs has it ({@link actionsOf}).
 */
const ASSEMBLY_ACTIONS: readonly string[] = ['start', 'back', 'pause', 'resume', 'pr', 'size', 'ship']

/**
 * The actions `yard_assembly` offers with the `loft` whose `loft yard protocol` reported `doc`: the
 * mod's own that the report lists in `assemblyActions`, else those of the protocols that list none.
 * Two builds of one prerelease carry one version, so only the report tells what a build runs.
 */
export function actionsOf(doc: Record<string, unknown>): string[] {
  const listed: unknown = doc.assemblyActions
  const runs: readonly unknown[] = Array.isArray(listed) ? listed : PROTOCOL_ACTIONS
  return ASSEMBLY_ACTIONS.filter(action => runs.includes(action))
}

/** `yard_assembly`'s action, one of the mod's own; {@link fieldsOf} narrows it to those `loft` has. */
const ACTION: Field = {
  type: 'string',
  description:
    "What to do: `size` gives the size of a piece of work, S to XL, from what you estimate it reaches, at Intent before you write the intent; `start` starts an Assembly on the branch you are on, which you cut for it first, and opens the branch's Yard Log as the Assembly's, and with `parent` starts a sub-assembly for a main Assembly's task; `back` sends it back to an earlier station, `pause` stops it where it stands and `resume` lifts the person's pause, each only as the person asked in the chat, recorded for them; `pr` records the pull request of the approved ship request as the forge's own command line gave it, and with `task` records in a main Assembly the merge of the sub-assembly its task names; `ship` ships a main Assembly that has nothing left to merge on its sub-assemblies' merges, with no pull request of its own, once the person approved its ship request.",
  isRequired: true,
  oneOf: ASSEMBLY_ACTIONS,
}

/** The states of a pull request, which a forge's command line gives in letters of any case. */
const PULL_STATES = ['open', 'closed', 'merged'] as const

/** The worktree a call names in place of the agent's working tree. */
const TREE: Field = {
  type: 'string',
  description:
    "A directory of the worktree whose Yard Log to reach, of this repository or another, in place of your working tree: the worktree that holds your working stage, else your own directory.",
}

const FIELDS: Record<ToolName, Record<string, Field>> = {
  yard_read: {
    since: { type: 'integer', description: 'Return only what changed after this revision.' },
    reports: {
      type: 'boolean',
      description: "Return each loft block's report, which is otherwise given by its size in bytes and the number of items of each list it counts; best with `since`.",
    },
    tree: TREE,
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
        "Only on the write that opens a wave's Yard Log: the parent's branch and the id of its stage for this wave, as `<branch>:<stage id>`. That branch becomes the wave's base branch.",
    },
    tree: TREE,
  },
  yard_wait: { submission: { type: 'string', description: "The submission's key, as `yard_write` gave it.", isRequired: true }, tree: TREE },
  yard_withdraw: { submission: { type: 'string', description: "The submission's key.", isRequired: true }, tree: TREE },
  yard_close: {
    drop: {
      type: 'string',
      description:
        "Drop the branch's Assembly, as the person asked, with their reason in their words: final, and only an Assembly's Yard Log takes it.",
    },
    tree: TREE,
  },
  yard_published: {
    branch: { type: 'string', description: 'The branch whose Yard Log the merge brought into the base branch.', isRequired: true },
    note: { type: 'string', description: 'A note on the publish, in Markdown.' },
    tree: TREE,
  },
  yard_assembly: {
    action: ACTION,
    name: { type: 'string', description: "With `start`, the Assembly's name; the branch's name where none is given. A sub-assembly takes the split's, so give none with `parent`." },
    base: {
      type: 'string',
      description:
        "With `start`, the branch you cut the Assembly's branch from, which it is merged into; give it where a start was refused for a base branch the repository lacks. A sub-assembly takes its main's, so give none with `parent`.",
    },
    parent: {
      type: 'string',
      description:
        "With `start`, to start a sub-assembly from its main Assembly: the main's branch and the id of its open task that names the sub-assembly, as `<branch>:<task id>`. Start it in the sub-assembly's worktree, on a branch you cut from the main's base branch; it takes the main's base branch.",
    },
    to: { type: 'string', description: 'Required with `back`: the id of the station the person sends the Assembly back to, one before its own.' },
    reason: { type: 'string', description: "Required with `back`: the person's reason, in their words; with `pause`, their reason where they gave one." },
    url: { type: 'string', description: "Required with `pr`: the pull request's address, as the forge gives it." },
    number: { type: 'integer', description: "Required with `pr`: the pull request's number, 1 or more." },
    state: { type: 'string', description: 'Required with `pr`: its state, as the forge gives it.', oneOf: PULL_STATES },
    commit: { type: 'string', description: 'Required with `pr` and the state `open`: the commit you pushed to it.' },
    mergeCommit: { type: 'string', description: 'Required with `pr` and the state `merged`: the merge commit, which ships the Assembly.' },
    mergedAt: { type: 'string', description: 'With `pr` and the state `merged`, when the forge merged it, in RFC 3339.' },
    task: {
      type: 'string',
      description:
        "With `pr` and the state `merged`, from a main Assembly: the id of its task that names the sub-assembly whose pull request merged, to record that merge where the sub-assembly has not.",
    },
    features: { type: 'integer', description: 'Required with `size`: the Features the work would add, change or remove, as you estimate them from the specification.' },
    requirements: { type: 'integer', description: 'Required with `size`: the Requirements the work would add, change or remove.' },
    criteria: { type: 'integer', description: 'Required with `size`: the criteria the work would add, change or remove.' },
    parts: {
      type: 'integer',
      description:
        'Required with `size`: the parts of the code the work would touch: the first two segments of a path, such as `crates/loft-cli`; the folder at the top for a file directly in one, such as `schemas`; and the top of the tree, once, for the files there; leaving out `spec/` and `.yard/`.',
    },
    tasks: { type: 'integer', description: 'Required with `size`: the tasks the work would take.' },
    tree: TREE,
  },
}

const DESCRIPTIONS: Record<ToolName, string> = {
  yard_read:
    "Read the branch's Yard Log: all of it, or what changed since a revision, each loft block's report by its size and its lists' counts unless `reports` asks for it. Gives the revision and the page's address.",
  yard_write:
    "Write a batch of blocks to the branch's Yard Log, opening it on the first write; with `send`, send its questions, approvals and plans to the person.",
  yard_wait:
    'Wait until the person answers a submission on the page or in the dialog, comments on one of its blocks on the page, or it is withdrawn or Yard Log closed. Holds the turn until then. A comment answers nothing: the submission stays open to be waited on again.',
  yard_withdraw: 'Withdraw an open submission.',
  yard_close:
    "Close the branch's Yard Log once its work is done; it then takes no more writes. It closes your own directory's Yard Log unless `tree` names another. With `drop` and the person's reason, it drops the branch's Assembly.",
  yard_published: 'On the base branch, once `loft publish` is committed, record the publish in the Yard Log the merge brought in.',
  yard_assembly:
    "Act on the branch's Assembly: `size` gives the size of the work from the reach you estimate, before the intent; `start` starts one and gives its key and the short form of it, its name, its stages and the page's address, or with `parent` starts a sub-assembly for a main's task; `back` sends it back to an earlier station with the person's reason; `pause` and `resume` stop it and carry it on, as the person asked; `pr` records its pull request, and once merged, ships it, or with `task` records a sub-assembly's merge in its main; `ship` ships a main with nothing left to merge on its sub-assemblies' merges.",
}

export const TOOL_NAMES = Object.keys(FIELDS) as ToolName[]

/** The tools a `loft` of `protocol` serves: `yard_assembly` from protocol 5 on, every other one always. */
export function toolsOf(protocol: number): ToolName[] {
  return TOOL_NAMES.filter(name => name !== 'yard_assembly' || protocol >= ASSEMBLES)
}

/** The fields of the tool `name`, `yard_assembly`'s action one of `actions`. */
function fieldsOf(name: ToolName, actions: readonly string[]): Record<string, Field> {
  if (name !== 'yard_assembly') return FIELDS[name]
  return { ...FIELDS.yard_assembly, action: { ...ACTION, oneOf: actions } }
}

/** The tool as `$.tool.register` takes it, `yard_assembly` offering `actions`. */
export function specOf(name: ToolName, actions: readonly string[] = ASSEMBLY_ACTIONS): ToolSpec {
  const fields = fieldsOf(name, actions)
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
const NEEDED: Record<string, readonly string[]> = {
  back: ['to', 'reason'],
  pr: ['url', 'number', 'state'],
  size: ['features', 'requirements', 'criteria', 'parts', 'tasks'],
}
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
 * The fault of a `yard_assembly` call whose action the mod knows and the `loft` it runs lacks, if
 * the call's `field` is its action and names one.
 */
function lackedAction(name: ToolName, field: string, value: unknown): string | undefined {
  const action = String(value).toLowerCase()
  if (name !== 'yard_assembly' || field !== 'action' || !ASSEMBLY_ACTIONS.includes(action)) return undefined
  return `\`${name}\`: the field \`action\` names \`${action}\`, which the \`loft\` this mod runs does not have; bring \`loft\` up to date with the mod.`
}

/**
 * The input's arguments, a value of a fixed list in the list's own letters, or the fault that names
 * the field at fault; `yard_assembly`'s action is one of `actions`, those the `loft` the mod runs has.
 */
export function argumentsOf(
  name: ToolName,
  e: Record<string, unknown>,
  actions: readonly string[] = ASSEMBLY_ACTIONS,
): { args: Record<string, unknown> } | { fault: string } {
  const fields = fieldsOf(name, actions)
  const args: Record<string, unknown> = {}
  for (const [field, value] of Object.entries(e)) {
    if (RESERVED.has(field) || value === undefined) continue
    const expected = fields[field]
    if (!expected) return { fault: `\`${name}\` takes no field \`${field}\`.` }
    if (!fits(expected.type, value)) return { fault: `\`${name}\`: the field \`${field}\` must be ${article(expected.type)}.` }
    const listed = expected.oneOf?.find(each => each === String(value).toLowerCase())
    if (expected.oneOf && listed === undefined) {
      const lacked = lackedAction(name, field, value)
      return { fault: lacked ?? `\`${name}\`: the field \`${field}\` must be one of ${expected.oneOf.map(each => `\`${each}\``).join(', ')}.` }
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
  ['base', '--base'],
  ['parent', '--parent'],
  ['to', '--to'],
  ['reason', '--reason'],
  ['url', '--url'],
  ['number', '--number'],
  ['state', '--state'],
  ['commit', '--commit'],
  ['mergeCommit', '--merge-commit'],
  ['mergedAt', '--merged-at'],
  ['task', '--task'],
  ['features', '--features'],
  ['requirements', '--requirements'],
  ['criteria', '--criteria'],
  ['parts', '--parts'],
  ['tasks', '--tasks'],
] as const

function assemblyArgs(args: Record<string, unknown>): string[] {
  return ASSEMBLY_FLAGS.flatMap(([field, flag]) => (args[field] !== undefined ? [flag, String(args[field])] : []))
}

/**
 * The page's address a started Assembly's document gives, where a page server serves it, a
 * sub-assembly's as any Assembly's: the page shown on it links back to its main.
 */
export function startedPage(doc: unknown): string | undefined {
  if (!isObject(doc) || doc.outcome !== 'started') return undefined
  return pageOf(doc) || undefined
}
