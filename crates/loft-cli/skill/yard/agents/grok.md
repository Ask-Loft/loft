### Read, then write on what you read

- Pass a write's JSON batch on standard input, or name a file in place of `-`. Add `--send` to open
  a submission of its questions, approvals and plans.
- Give `--based-on` the revision of your last read with `--mark-read`. A write is refused only where
  a block it writes again changed after that revision, by your own write included, so read again
  before you write such a block again.
- On a stale refusal, read again with `--mark-read` and rebuild the write from what Yard Log now
  says. `--since REVISION` returns only what changed after that revision, and `--reports` a Loft
  report in full where you need it.
- Run the commands in your own directory. `--tree DIR` names another worktree in its place. Add
  `--branch BRANCH`, the branch that worktree is to be on, and the command is refused where it is on
  another; for `published` alone, `--branch` is the branch merged. A read also says whether git
  ignores `.yard/`; where it does, leave `.yard/` out of commits.
- `loft` writes under `.yard/` and in the Yard home. Where the client's sandbox or permissions stop
  it, tell the person what it needs; never work around them.

Only the main agent keeps Yard Log. Your caller is yours alone: a subagent or a background agent
runs no `loft yard` command, since it has no caller of its own and nothing judges or records its
calls.

### Questions and plans go to the page

Send questions, approvals and plans to the Yard page with `--send`, and give the person the
address `loft yard page` verified. Do not ask through the client's own question dialog or plan mode:
neither reaches Yard Log. Approval on the page neither changes the client's mode nor grants a
permission; both still govern what you may run.

Nothing tells you that the person has decided, so wait: run the wait with the submission key the
write gave. A wait that ends `pending` has no answer yet and has tried to tell Yard that you are
still there: run the same `loft yard wait --heartbeat` again, with nothing else between, for as long
as you need the decision. After 60 seconds without one, another session may take the submission up.
The client moves a long shell command to the background: give the shell tool a `block_until_ms`
above the wait's `--timeout`, such as 600000, or where it refuses that, `--timeout` fewer seconds.

A wait moved to the background still runs and still holds the submission: check it until it ends,
and take its result. Only where that is `pending` do you run the wait again. To give it up
earlier, stop it and make sure that it has exited. Never run two waits on one submission: the
second is refused as `leased`, and the refusal names who holds it. Where its result is lost, read
Yard Log: its `submissions` are those still open, and a wait on one already decided gives the
decision at once.

Never take a `pending` result for an answer or an approval, and never write the person's answer
yourself. Do not end your turn while a decision you need is pending: no later message wakes you.

### Tasks

Your to-do list is not mirrored, so write each `task` block yourself: `active` before its work
starts, `done` as its work ends. Take a task up as shown under "Take up a task": write it whole,
every field it already has included, with your own host and session as its `assignee`. Neither
`loft yard task` nor a write without an `assignee` assigns it. Once it is yours,
`loft yard task TASK-ID --state STATE`, with your caller's arguments and `--format json`, changes
the state alone, and `--type fix` marks a fix.

The end of the session, or the person's interruption of your turn, returns the active tasks
assigned to you to open, still assigned to you. One that is active and assigned to no one stays
active, though nobody works on it. When you go on, read Yard Log and make active those you take up
again.

### Limits

- Yard shows no token counts for your sessions: Grok Build reports none.
- The page shows your turns and tool calls once a hook has posted them, and hears of you only
  through a hook or a wait.
- While the person has the Assembly you work in paused, every tool call is denied except a command
  that only reads Yard Log or that resumes the Assembly as the person asked.
- A guard's refusal denies the call with its reason. A breach that is only warned of or recorded
  shows on the page, and you are not told.
