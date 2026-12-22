// Yard's tools: what each takes, how its input is checked, and the `loft yard` command it runs
// (the Feature "Yard's tools"). Pure.

import type { ToolSpec } from 'claude-code'

import { callerArgs, type Caller } from './run'

export type ToolName = 'yard_read' | 'yard_write' | 'yard_wait' | 'yard_withdraw' | 'yard_close' | 'yard_published'

type Field = { type: 'integer' | 'boolean' | 'string' | 'array'; description: string; isRequired?: boolean }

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
  yard_close: { tree: TREE },
  yard_published: {
    branch: { type: 'string', description: 'The branch whose Yard Log the merge brought into the base branch.', isRequired: true },
    note: { type: 'string', description: 'A note on the publish, in Markdown.' },
    tree: TREE,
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
    "Close the branch's Yard Log once its work is done; it then takes no more writes. It closes your own directory's Yard Log unless `tree` names another.",
  yard_published: 'On the base branch, once `loft publish` is committed, record the publish in the Yard Log the merge brought in.',
}

export const TOOL_NAMES = Object.keys(FIELDS) as ToolName[]

/** The tool as `$.tool.register` takes it. */
export function specOf(name: ToolName): ToolSpec {
  const fields = FIELDS[name]
  return {
    name,
    description: DESCRIPTIONS[name],
    isDeferred: false,
    inputSchema: {
      type: 'object',
      properties: Object.fromEntries(
        Object.entries(fields).map(([field, { type, description }]) => [
          field,
          type === 'array' ? { type, description, items: { type: 'object' } } : { type, description },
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

/** The input's arguments, or the fault that names the field at fault. */
export function argumentsOf(name: ToolName, e: Record<string, unknown>): { args: Record<string, unknown> } | { fault: string } {
  const fields = FIELDS[name]
  const args: Record<string, unknown> = {}
  for (const [field, value] of Object.entries(e)) {
    if (RESERVED.has(field) || value === undefined) continue
    const expected = fields[field]
    if (!expected) return { fault: `\`${name}\` takes no field \`${field}\`.` }
    if (!fits(expected.type, value)) return { fault: `\`${name}\`: the field \`${field}\` must be ${article(expected.type)}.` }
    args[field] = value
  }
  for (const [field, { isRequired }] of Object.entries(fields)) {
    if (isRequired && args[field] === undefined) return { fault: `\`${name}\`: the field \`${field}\` is required.` }
  }
  return { args }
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
      return { args: ['close', ...who] }
    case 'yard_published':
      return {
        args: ['published', '--branch', String(args.branch), ...(args.note !== undefined ? ['--note', String(args.note)] : []), ...who],
      }
  }
}
