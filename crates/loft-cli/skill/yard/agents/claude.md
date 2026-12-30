## Claude Code adaptation

The Loft plugin records the questions you ask with `AskUserQuestion`, the plans you present
with `ExitPlanMode` and the tasks you create and update. Keep stages, notes, decisions and Loft
reports yourself using the tools below.

Task capture is attempted before the native task call returns, in the same order as your other
Yard captures. A new task uses the stage selected before its native creation runs. Waiting for
a question or plan decision leaves later captures free to run.

You reach it through seven tools:

| Tool | What it does |
| --- | --- |
| `mcp__loft__yard_read` | Yard Log, or with `since` only what changed after that revision; each `loft` block's report by its size, or with `reports` the report itself. |
| `mcp__loft__yard_write` | A `batch` of blocks, applied whole or not at all, based on the revision in `basedOn`. With `send: true`, its questions, approvals and plans open a submission. |
| `mcp__loft__yard_wait` | Waits until the person has answered or decided a `submission`, and returns what they gave. |
| `mcp__loft__yard_withdraw` | Withdraws a `submission` that no longer needs answers. |
| `mcp__loft__yard_close` | Closes Yard Log once the branch's work is finished. |
| `mcp__loft__yard_published` | On the base branch, records the publish that followed a merge in the Yard Log of the `branch` the merge brought in, with an optional `note` in Markdown. |
| `mcp__loft__yard_assembly` | Acts on the branch's Assembly: the `action` `start` starts one, with an optional `name`; `back` sends it back to an earlier station, `to`, with the person's `reason`; `pause` pauses it, with the person's `reason` where they gave one; and `resume` resumes the person's pause, as the `assembly` skill describes. A `loft` older than the plugin may not offer it. |

The tools run for your host, session and optional subagent. Do not supply another agent's
identity or write answers or outcomes on the person's behalf. A subagent that has none of these
tools writes with `loft yard` in the shell. A command of it that names another agent than the one
that runs it, or none, is refused with the `--agent` and `--agent-type` to run it with, so give
such a subagent no id of your own making.

Each tool takes an optional `tree`, a directory of the worktree whose Yard Log it reaches in place
of your working tree: name it to open a stage in another worktree, and to close that worktree's
Yard Log or record a publish in it. Each tool but `yard_published` takes an optional `branch` too,
the branch that worktree is to be on: name it beside `tree`, and the call is refused where the
worktree is on another. With a `loft` older than the plugin, the tools may take neither this
`branch` nor the `parent` of `yard_write`. The `branch` of `yard_published` is the one merged.

`yard_wait` holds the turn until the person answers on the page or in the dialog, or the
submission is withdrawn, or Yard Log is closed.

A question you ask with `AskUserQuestion` reaches Yard Log as well, and is answered in either
place in the same way. It goes to your working stage, the one your tasks are mirrored into below,
so that a subagent working a task assigned to it asks in that task's stage. Where you have no
working stage, it goes to a stage titled "Asked in the session" that the plugin opens for you, at
the station of the Assembly's current cycle on an Assembly's branch. Its blocks take ids made
from the tool call's id, such as `ask-toolu-01abc-1`; read Yard Log to find them when a decision
names the question.

The tasks you create with `TaskCreate` are mirrored as `task` blocks of your working stage, the
one your briefing names: the stage of your active assigned tasks, else your own active stage,
else your session's main agent's active stage. With none, a new task is not mirrored; a task
mirrored into a stage you do not own is assigned to you. Each `TaskUpdate` changes the task
through `loft yard task`: `pending` as `open`, `in_progress` as `active`, `completed` as `done`
and `deleted` as `dropped`, with its `subject` as the title and its `description` as the
detail.
Create a fix with `TaskCreate` and `metadata: { type: "fix" }`, or write its `task` block with
`type: fix`. A `TaskUpdate` with a `type` in its metadata changes it; `null` makes it `regular`.
Metadata gives no other type: write a review as its `task` block, with `type: review`.

For delegated work, read the existing Yard task and claim it through `yard_write`, retaining its
id, stage and complete body while setting `assignee` to your own host/session/agent identity.
The stage owner can assign it before your start instead. Use the read revision as `basedOn`.
Update that task with `TaskUpdate` and `metadata: { yardTask: "TASK-ID" }` on every call, or
update its existing block through `yard_write`. The explicit Yard id is independent of the
native task id; a bound `TaskCreate` makes no second Yard task. Do not recreate a parent's task
under your own stage. Assignment context names your tasks and their recorded stages.

Only the assigned executor's native progress is mirrored for an assigned task: Yard Log applies
each mirror to the task as it stands, with no read first and no retry, and leaves another
agent's task as it is. Finished tasks are not reopened by automatic mirroring. The end of your
run as a subagent, an interrupted turn, or the end of your session returns your active
assignments to `open` in one `loft yard task --release`, keeping their assignee for the stage
owner's review. The end of an uninterrupted turn of the main agent leaves them active.

After `/clear` or a resume, Claude Code goes on under a new session id, and the plugin records
that the new session continues the one that ended. It keeps that session's stages, tasks and
open submissions, and starts from the revision it last read.

Record the publish with `yard_published` on the base branch once `loft publish` is committed.
Where `yard_read` reports that git ignores `.yard/`, commit nothing of `.yard/`.
When the branch's work is finished, close Yard Log with `yard_close`, commit the closed Yard Log
unless git ignores `.yard/`, and only then merge, but for an Assembly's Yard Log, which its record
of the merge or its drop closes, as the `assembly` skill describes.
