# Other worktrees and delegated work

## Work in another worktree

Your work is recorded in your working tree: the worktree whose Yard Log holds your working stage,
else your own directory. Before you work in a worktree other than your own directory, of this
repository or another, open a stage in that worktree's Yard Log by naming its tree in the write,
with its branch cut first. Name the branch you mean beside the tree, so that the call is refused
where the worktree is on another branch by then. From then on your reads and writes, and the
questions, plans, tasks and events the adapter records for you, follow your working stage into the
worktree that holds it. Ending that stage returns the work to your own directory. Closing Yard Log
and recording a publish stay with your own directory: name the tree to close another worktree's
Yard Log or to record a publish in it. A subagent in a worktree of its own follows only its own
stage, or a task assigned to it, into another worktree.

## Delegate a task

A subagent that works on another branch keeps that branch's Yard Log.

Delegate by naming the existing task's id and stage explicitly. Record its assignment, or have
the worker claim the unassigned unfinished task for itself, before execution. Give the worker
the recorded task id, stage and instructions to read Yard Log under its own caller identity.

Put no agent id in the brief, nor a `loft yard` command that holds one: the host gives the worker
its id only as it starts. Under an id you made up, Yard Log names a writer that does not exist, and
the worker's tokens count toward none of its tasks. Leave the worker to name itself, as the host
adaptation says.

Keep the same task through handoff: never create a second task for the delegated work. The stage
owner or current assignee can reassign or release it; other agents cannot overwrite its
assignment or execution state. Use the host adaptation's explicit binding where supported, or
write the existing task directly. A new session needs an explicit assignment or stage handoff,
unless the host adaptation says it continues an earlier one. Never infer identity from an
agent's display name.

## Delegated work on Codex

For delegated work, claim or assign the existing task through a normal Yard write first. Use
its exact ID as the prefix of every bound native step: `[yard:TASK-ID] Local checklist wording`.
The adapter updates that task in its original stage without creating another task or requiring
a worker-owned stage. The prefix binds identity; the wording does not rename the task. Retain
the prefix on every update. Unknown, malformed or duplicate bindings create no replacement;
removing a bound step leaves the task unchanged. Another assignee's progress and terminal
delegated tasks are preserved.
