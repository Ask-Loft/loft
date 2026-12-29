---
name: yard
description: Keep the branch's Yard Log while planning, building, fixing and reviewing a change on a git branch of a repository that uses Loft, one that holds `spec/loftspec.yaml`, `loft.lock.json` or a Yard Log under `.yard/`, or whose session's context holds Yard's briefing. Yard Log holds the work's stages and tasks, the person's questions and approvals, and what each step produced and decided. Use for any work on a branch of such a repository, even where the person does not name Yard, such as when work on a new branch or a wave begins, when a session starts or resumes on a branch whose Yard Log is open, when a change is planned, built, fixed or reviewed, and before a branch is merged. It does not apply in any other repository.
---

# Yard Log

Yard Log is the branch's record of how its work was planned, asked about, decided and done. You
write it as typed blocks; the person reads it on the Yard page and answers and approves through
the page or a supported dialog. `loft` keeps it as YAML under `.yard/<branch>/`, and it is
committed with the work.

The host adaptation below names the operations you can call, the native actions recorded for
you, and how to present questions and plans. This shared workflow covers the stages, what each
step produced, the decisions and the reports of Loft. Use the adaptation's operations to read,
write, wait, withdraw, close and record a publish. Each result gives the revision and the page's
address; give the person the address when they ask where to answer.

## Route the situation

Read a reference completely before the step it covers; one reading in a conversation is enough.

- Read [`references/planning.md`](references/planning.md) before you plan a change: at the start of
  each branch that builds one, whenever the person asks for a plan, and when you break a plan
  into tasks.
- Read [`references/specification.md`](references/specification.md) where the working tree holds a
  Loft specification (`spec/loftspec.yaml`), before you change `spec/`, record a `loft` block or
  plan a build on a changed specification.
- Read [`references/worktrees-and-delegation.md`](references/worktrees-and-delegation.md) before you
  work in a worktree other than your own directory, hand a task to another agent or take up a
  task handed to you.
- Read [`references/waves.md`](references/waves.md) when work spans more than one subsystem or more
  than eight tasks, and before a wave's closing review.

## The blocks

Every block has an `id` (lowercase letters, digits and hyphens, starting with a letter) and a
`kind`. Every block but a stage names its `stage`. `after` places a block after another one; a new
block without it goes last. Writing a block again with the same id makes a new version of it,
which holds the whole block: write every field you mean to keep. Every earlier version stays in
Yard Log. A block keeps its kind and its stage, and `after` names a block of the same stage. A
block that an open submission holds cannot change: withdraw the submission first.

- `stage`: `title`, `goal` and `status` (`planned`, `active`, `done` or `dropped`).
- `note`: `markdown`, with an optional `title`, `tone` (`info`, `success`, `warning` or `danger`)
  and `folded`. Markdown only: a note holds no raw HTML.
- `question`: `prompt`, a short `header`, an optional `context` in Markdown, and two or more
  `options`, each with a `label`, a `detail` and `recommended`. Labels are unique, and a
  question with one answer recommends at most one option. `multiple` lets the person choose more
  than one option. The person can always answer in their own words as well, after the options.
- `approval`: `title` and `markdown`: something the person approves, or rejects with a reason.
- `plan`: `title`, `markdown` and, for a plan file within the tree, its `path` relative to the tree.
  Never set `planMode`: the adapter sets it on a plan presented through the host's plan mode.
- `decision`: `title`, `consequence`, and the `question` it settles, by the question's id.
- `task`: `title`, `state` (`open`, `active`, `done` or `dropped`), `detail` and `type`
  (`regular`, the default, `fix`, or `review` for a review of the change), a `reason` only where it
  is dropped, and an optional `assignee`: an agent's `host` and `session`, plus `agent` and
  `agentType` for a subagent.
- `loft`: a `view` of the branch's Loft specification (`spec-change`, `decision`, `trace`,
  `findings` or `publish`) and an optional `note`, in Markdown with no raw HTML. `loft` runs the
  view and keeps its report, as [`references/specification.md`](references/specification.md) says.

Only the person answers and decides: never write an answer or an outcome. Only `loft` records a
`loft` block's report: never write one, and never write a `loft` block again once written.

## Open Yard Log as the work begins

Your first write on a branch opens the branch's Yard Log, titled with the branch's name. Open it
when work on the branch begins, before the work's first step: write the stages you foresee, with
the first one `active`. Each branch has its own Yard Log, so cut the branch before you write.
Yard Log, once closed, takes no more writes: more work goes on a branch of its own.

## Read before you write

When a session starts, and each time a wait returns, read Yard Log with `since` set to the
revision you last read, and take in what the person answered or decided meanwhile. The adapter
gives you the revision you last read when the session starts. Base each write on the revision you
last read, in `basedOn`. A write refused because Yard Log changed names the blocks that changed
under you: read them, then write again on the new revision.

A read gives each `loft` block's report by its size in `reportBytes`, not the report: a report
can run to hundreds of kilobytes, and the page draws them for the person. It also gives the number
of items of each list it counts in `reportCounts`, such as 45 items in `graph.diff`: check what a report
holds by its counts, and read it whole only for what they do not say. Where you need what a report
holds, read with `reports` as well as `since`, so that only the reports you need come back.

## Open a stage for each step

Before each step of the work, write a stage for it, `active`, with a goal that names what the step
leaves done ("The store reads and writes Yard Log as YAML", not "Work on the store"). When the
step ends, mark the stage `done`, or `dropped` with a note on why, before you open the next. Write
the stages you foresee as `planned`, so the person sees the road ahead.

Each agent can own one active stage. A subagent executing an assigned task keeps that task in
its recorded stage, without taking ownership of the stage or opening a stage just to execute it.
For independent work, it opens a stage of its own.

## Plan, then wait to be asked to build

Begin no stage that builds the change unless the person asked for the build as well as the plan.
Where they asked you to plan, shape or specify the change, stop once the plan is written, and
leave the build's stages `planned`: they show the road ahead without starting down it. Tell the
person the plan is ready and that the build waits for them to ask for it. A plan the person
approved counts as asking for the build it describes, through any supported approval interface.
A question they answered does not, and a change to the specification the person approved does not
count as asking for its build: it settles what is built, not when.

## Keep each task true as you go

Yard Log dates each task by the writes that change its state, so a task's state is only as true
as the moment it is written. Write `task` blocks yourself, or use the task mirroring described
by the host adaptation where it is available.

Either way, mark a task `active` in a write before its work starts. As soon as its work ends, mark
it `done`, or `dropped` with its `reason`. Different tasks can be active in parallel,
including tasks executed by different agents within one stage. Update each task when its own
work ends, independently of the others. An agent's end alone does not prove its task complete:
unfinished execution returns to `open`, retaining its assignee for review or reassignment. An
agent ends when its run as a subagent ends, when its session ends, or when it is interrupted;
the end of a turn of a session's main agent is not its end, and its tasks stay as they are.
After a stale refusal, reread the task and preserve the latest assignment and unrelated fields
before retrying; stop if the task was reassigned to someone else.
Never mark the tasks of a stage `done` in one write at its end: the ones not marked as they ran
show no time of their own on the page's Gantt chart.

## Mark the fixes the person asked for

A task is a fix where the person asked you to correct work already done: a fault they found, a
change they reviewed, a plan or approval they rejected with a reason. A task you take on by
yourself, a correction of your own included, is `regular`. The page marks each fix apart, so the
person sees how much of a stage went on what they asked to have put right.

To record a fix, write its `task` block with `type: fix`, or use the host adaptation's task
metadata.

## Keep one note of the issues you meet

Each stage that builds the change keeps one note, under one id such as `build-issues`, of the
issues you run into yourself during its work: failing tests, defects in existing code, wrong
assumptions, review findings. Give each issue how it was found, its fix and its state, in a
table, and write the note again as each issue is found or fixed. The note stands apart from the
plan's tasks and from the fixes the person asked for. A build plan includes keeping it.

## Check the page and recover a connection

On first use of Yard and before sending the person to the page for a decision, run
`loft yard page` in the intended worktree with the selected Yard home. It verifies the
connection and can start a missing server or recover a crashed one while automatic starts
are allowed. Give the verified address for this branch. A cached link, a guessed port or a
running worker cannot confirm that the page works.

If the page goes down during a wait, keep the same submission open. Check the connection
again with `loft yard page`. After a deliberate stop, explain `loft yard start` and run it
only when the person asks to restore the page. After recovery run `loft yard page` again
before saying the page is available. Read the same submission for an answer and continue
the host's supported wait if needed. Never duplicate the submission. A working page alone
does not establish that decision notifications are available.

For an unresolved failure run `loft yard doctor`. Share just the cause and next action,
without sensitive output. A blocked launch may need a terminal outside the host. For a busy
port, suggest a free port. For a stuck server, identify the affected home and ask the person
to inspect the process. For a rejected wildcard, suggest loopback or a specific address.
Do not kill processes or change the person's listening addresses.

## Ask once per decision point, then wait

Gather the questions of one decision point and send them together as one submission, rather than
ask them one at a time: write them with `send: true`, then wait on the submission
the write gave.

- Give each question a recommended option, and put the reasoning for each option in its `detail`:
  what choosing it leads to, and why you recommend the one you do.
- Use `context` for what the person needs to know to choose.
- Put an approval or a plan that belongs to the same decision point in the same submission.
- Keep option labels short so they fit the supported dialogs.

Each time you send a submission, give the person the page's address that the write's result
gives, in the words that tell them what waits on them, such as "Two questions wait on you at
<address>". Where the session offers a tool that shows a web page beside it and the page is not
shown there yet, open the page's address with that tool when you send your first submission.
Where the result gives no address, tell the person so, and that they can answer in the dialog.

The wait operation holds the turn until the person answers on the page or in the dialog, comments
on the page, or the submission is withdrawn, or Yard Log is closed. Read the answers and outcomes
from the wait's result before you go on, and act on them; where the person rejected something,
the reason says what to change. Withdraw a submission that the work has overtaken rather than
leave it waiting.

A wait that ends `commented` gives the person's comments, each with the block it names. A comment
is no answer and no decision: the blocks it names still wait on the person. Answer it in the
chat, then wait on the submission again. Where a comment asks for a change, withdraw the
submission, revise the block and send it again.

## Write what each stage produced

When a stage ends, write a note of what it produced: what was built or found, what it means for
the next step, and anything left open. Write the note in Markdown, with a table where things are
compared and a `mermaid` diagram wherever it describes states, a flow or a structure:
`stateDiagram-v2` for states, `flowchart` for flows and structures, `sequenceDiagram` for who calls
whom. Write nothing the diagram already says. Do the same in an approval and in a plan. Use a
tone where it helps the reader: `success` for a result, `warning` for a risk.

## Record each choice as a decision

Each time the person makes a choice, by an answer or a decision, write a `decision` block: the
choice as its `title`, what follows from it as its `consequence`, and the question it settles as
its `question`. Decisions are numbered in the order they are written. The page draws a decision at
the head of the question it settles, so make its consequence say what follows from the choice
rather than repeat the answer.

## Keep to your mode

Guards hold each agent to its mode's work wherever Yard Log is open. `build` is the default. `plan`
runs from the host's plan mode, or a `plan` you send, until the person approves it or the host
leaves plan mode. `spec` runs from an edit under `spec/` until `spec/` holds no change, committed or
reverted, or until the host's plan mode begins. Making a stage `active` returns you to `build`, as a
subagent's run ending does; a refused or failed edit leaves your mode as it is. In `spec`, edit only
`spec/` and the trace file, and make no stage active and send no plan until the spec gate of
[`references/specification.md`](references/specification.md) is passed; a main agent's turn ends
there only once the gate's approval is sent. In `plan`, edit only Markdown, or less where the host's
planning rules say so. Never change `spec/` and other files in one edit. The first edit of code in a
stage with no approved plan draws a warning, once, and is let through. A refusal names its rule and
the next step: take that step rather than work around the refusal. Leave `loft.guards`, the guards'
level, to the person. Set a plan's `preapprovesSpecEdits` only where the person asked that its build
edit `spec/` without a separate approval: approving the plan stands in for the gate's approval
alone, and every other step of the gate remains. A plan whose Markdown or `preapprovesSpecEdits`
changes after the person decides it waits for a new decision.

## Commit `.yard/` with the work

Commit `.yard/` in each commit of the work, beside the code it describes. Answers the person gave
since the last commit are committed with the next, and so is what Yard keeps for each session by
itself: its token totals under `.yard/<branch>/tokens/`, its activity under
`.yard/<branch>/activity/` and its consultation counts under `.yard/<branch>/consultation/`. Yard
keeps these up to date outside the working tree and brings them into `.yard/` with each write of
Yard Log, so a commit carries them as of your last write, and nothing of Yard's changes the tree
between your own commands.

Where a read reports that git ignores `.yard/`, the repository keeps Yard Log on the machine
alone: commit nothing of `.yard/`, and never add it to a commit by force.

## Close it before the merge

When the branch's work is finished, close Yard Log with the close operation, commit the closed
Yard Log unless git ignores `.yard/`, and only then merge. Closing withdraws any submission still
open.

## Grok Build adaptation: the Agents Window

Use the `loft` command line for Yard. The hooks that the person set up in `~/.cursor/hooks.json`
give the conversation its briefing, judge its tool calls by Yard's guards and record its turns. The
`loft-grok-build` plugin, which holds this skill, brings none itself. They run in local conversations
only, not in cloud agents.

### Your caller

The briefing at the start of the conversation ends with the line that names you:
`Yard caller: --host grok-build --session=SESSION`, with your own id for `SESSION`. Give exactly
those arguments to every operation below. The briefing is also your first marked read, whose
revision it states.

Where Yard Client waits to be asked, the start gives the line below a notice that says so, with no
briefing. Work as you would without Yard, and keep no Yard Log. Your loading this skill asks for
nothing: only the person asks, with a prompt whose first line is exactly `Use Yard`, for this
conversation alone. If they want Yard, tell them so. Once they sent one, read your briefing as the
caller that the line names, which is `context.text` in the result:

```sh
loft yard read --host grok-build --session=SESSION --context --mark-read --format json
```

Without that line, leave Yard alone: run no `loft yard` command, even where this skill was loaded by
hand. Nothing replaces the line, so don't look for a substitute: open no file under `.yard/` or
`~/.yard/` to find an id, and never take a session id from another conversation, a file, the
directory or the latest start. The key of a stage, a task, a submission or Yard Log is no session.

Tell the person that this conversation has no Yard caller, and how to get one:

1. Check that `~/.cursor/hooks.json` holds Loft's hooks, and that `sessionStart` ran and succeeded
   in the client's Execution Log. Leave installing or changing hooks to the person.
2. Then open a new local conversation in the Agents Window. The editor's sidebar can leave the start
   out, and a conversation that began before the hooks were installed had none. One that began before
   `loft` was updated can need the same.

Go on with work that needs no Yard, if the person wants it. Use Yard only if a briefing with that
line reaches this conversation after all.

`loft` refuses a caller whose start no hook recorded, or whose conversation has ended or gone to
the background, also while a command waits. If it says `no recorded start`, stop using Yard and tell
the person the same. The start of a subagent leaves your caller as it is.

- "Yard is unavailable." above the line means that the briefing failed: read Yard Log with your
  caller, and run `loft yard doctor` where that fails too.
- "Yard's guards are unavailable in this conversation" means that nothing judges or records its
  calls, and that `loft yard` can refuse your caller: tell the person, and that a new conversation
  can have both once the Yard home can be written.

| Operation | Command |
| --- | --- |
| Read | `loft yard read --host grok-build --session=SESSION --mark-read --format json` |
| Write | `loft yard write --host grok-build --session=SESSION --input - --based-on REVISION --format json` |
| Wait | `loft yard wait --host grok-build --session=SESSION --submission KEY --timeout 540 --heartbeat --format json` |
| Withdraw | `loft yard withdraw --host grok-build --session=SESSION --submission KEY --format json` |
| Close | `loft yard close --host grok-build --session=SESSION --format json` |
| Record a publish | `loft yard published --host grok-build --session=SESSION --branch BRANCH --format json` |

Yard records the runs of the checks that your stage declares from your shell calls, by the exit code
the client reports of each. The Agents Window reports none for a command that fails, so that run has no
end: it shows as running or interrupted, never as failed. Say in your task what failed.

The client gives a command it moved to the background a shell ID and an output file. The file
starts with the command's `pid`, by which it can be stopped, and ends with its `exit_code` once
it has exited.

### Take up a task

Write the whole task with yourself as its assignee, as your `Yard caller` line names you:

```sh
loft yard write --host grok-build --session=SESSION \
  --input - --based-on REVISION --format json <<'JSON'
[{"id": "TASK-ID", "kind": "task", "stage": "STAGE-ID", "title": "TITLE", "state": "active",
  "assignee": {"host": "grok-build", "session": "SESSION"}}]
JSON
```

The quotes around the first `JSON` keep the shell from reading anything in the batch.

### Read, then write on what you read

- Pass a write's JSON batch on standard input, or name a file in place of `-`. Add `--send` to open
  a submission of its questions, approvals and plans.
- Give `--based-on` the revision of your last read with `--mark-read`. A write is refused only where
  a block it writes again changed after that revision, by your own write included, so read again
  before you write such a block again.
- On a stale refusal, read again with `--mark-read` and rebuild the write from what Yard Log now
  says. `--since REVISION` returns only what changed after that revision, and `--reports` a Loft
  report in full where you need it.
- Run the commands in your own directory. `--tree DIR` names another worktree in its place. A read
  also says whether git ignores `.yard/`; where it does, leave `.yard/` out of commits.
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

- Yard counts your tokens once for a whole turn, as it ends, toward the stage and the task that are active for
  you then: a task you finished earlier in the turn has none of them. Mark it `done` as its work ends all the
  same. The counts come from the client, and some can be missing, as those of a turn that Yard didn't serve from
  its prompt on. Where the page shows none they are unknown, not zero: tell the person so and give no estimate.
  Look for them in none of the client's own files.
- The page shows your turns and tool calls once a hook has posted them, and hears of you only
  through a hook or a wait.
- While the person has the Assembly you work in paused, every tool call is denied except a command
  that only reads Yard Log or that resumes the Assembly as the person asked.
- A guard's refusal denies the call with its reason. A breach that is only warned of or recorded
  shows on the page, and you are not told.
