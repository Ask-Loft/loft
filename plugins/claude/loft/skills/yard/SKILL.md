---
name: yard
description: Keep the branch's Yard Log while planning, building, fixing and reviewing a change on a git branch: its stages and tasks, the person's questions and approvals, and what each step produced and decided. Use for any work on a git branch, even where the person does not name Yard: when work on a new branch or a wave begins, when a session starts or resumes on a branch whose Yard Log is open, when a change is planned, built, fixed or reviewed, and before a branch is merged.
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
  Never set `planMode`: the adapter sets it on a plan presented through the host's plan mode. Set
  `preapprovesSpecEdits` only as "Keep to your mode" says.
- `decision`: `title`, `consequence`, and the `question` it settles, by the question's id.
- `task`: `title`, `state` (`open`, `active`, `done` or `dropped`), `detail` and `type`
  (`regular`, the default, or `fix`), with optional `assignee`: an agent's `host` and `session`,
  plus `agent` and `agentType` for a subagent.
- `loft`: a `view` of the branch's Loft specification (`spec-change`, `decision`, `trace`,
  `findings` or `publish`) and an optional `note`, in Markdown with no raw HTML. `loft` runs the
  view and keeps its report; see below.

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
For independent work, it opens a stage of its own. A subagent that works on another branch keeps
that branch's Yard Log.

Delegate by naming the existing task's id and stage explicitly. Record its assignment, or have
the worker claim the unassigned unfinished task for itself, before execution. Give the worker
the recorded task id, stage and instructions to read Yard Log under its own caller identity.
Keep the same task through handoff: never create a second task for the delegated work. The stage
owner or current assignee can reassign or release it; other agents cannot overwrite its
assignment or execution state. Use the host adaptation's explicit binding where supported, or
write the existing task directly. A new session needs an explicit assignment or stage handoff,
unless the host adaptation says it continues an earlier one. Never infer identity from an
agent's display name.

## Work in another worktree

Your work is recorded in your working tree: the worktree whose Yard Log holds your working stage,
else your own directory. Before you work in a worktree other than your own directory, of this
repository or another, open a stage in that worktree's Yard Log by naming its tree in the write,
with its branch cut first. From then on your reads and writes, and the questions, plans, tasks
and events the adapter records for you, follow your working stage into the worktree that holds it.
Ending that stage returns the work to your own directory. Closing Yard Log and recording a publish
stay with your own directory: name the tree to close another worktree's Yard Log or to record a
publish in it. A subagent in a worktree of its own follows only its own stage, or a task assigned
to it, into another worktree.

## Plan, then wait to be asked to build

Begin no stage that builds the change unless the person asked for the build as well as the plan.
Where they asked you to plan, shape or specify the change, stop once the plan is written, and
leave the build's stages `planned`: they show the road ahead without starting down it. Tell the
person the plan is ready and that the build waits for them to ask for it. A plan the person
approved counts as asking for the build it describes, through any supported approval interface.
A question they answered does not, and a change to the specification the person approved does not
count as asking for its build: it settles what is built, not when.

## Plan at the start of each branch

When work that builds a change begins on a branch, each wave's branch included, plan the
branch's work before you write any of its code, through the host adaptation's planning
interface. Where the specification changes first, that plan is the build's plan, once the change
is approved and committed. A session that resumes or continues a branch whose plan is approved
goes on with that plan.

## Make bounded tasks part of the plan

Break each implementation plan into bounded tasks. Each task has one concrete outcome. Give
each task an explicit scope and a verifiable completion condition, such as a focused check or
an observable result. Split a task whose outcomes can be finished independently. For example,
"Reject invalid record keys" has a clear finish when the focused refusal check passes.

Once the person approves the implementation plan, register every planned implementation task
in Yard Log before the first implementation task starts. Use the host adaptation's task
mirroring when available, or write explicit `task` blocks otherwise. Put each task in its
stage, ready to be marked `active` when its work begins.

## Keep each task true as you go

Yard Log dates each task by the writes that change its state, so a task's state is only as true
as the moment it is written. Write `task` blocks yourself, or use the task mirroring described
by the host adaptation where it is available.

Either way, mark a task `active` in a write before its work starts. As soon as its work ends, mark
it `done`, or `dropped` with a reason in its `detail`. Different tasks can be active in parallel,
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

## Ask once per decision point, then wait

Gather the questions of one decision point and send them together as one submission, rather than
ask them one at a time: write them with `send: true`, then wait on the submission
the write gave.

- Give each question a recommended option, and put the reasoning for each option in its `detail`:
  what choosing it leads to, and why you recommend the one you do.
- Use `context` for what the person needs to know to choose.
- Put an approval or a plan that belongs to the same decision point in the same submission.
- Keep option labels short so they fit the supported dialogs.

The wait operation holds the turn until the person answers on the page or in the dialog, or the
submission is withdrawn, or Yard Log is closed. Read the answers and outcomes from the wait's
result before you go on, and act on them; where the person rejected something, the reason says
what to change. Withdraw a submission that the work has overtaken rather than leave it waiting.

## Write what each stage produced

When a stage ends, write a note of what it produced: what was built or found, what it means for
the next step, and anything left open. Write the note in Markdown, with a table where things are
compared and a `mermaid` diagram where a flow or a structure is clearer drawn than told. Use a
tone where it helps the reader: `success` for a result, `warning` for a risk.

## Record each choice as a decision

Each time the person makes a choice, by an answer or a decision, write a `decision` block: the
choice as its `title`, what follows from it as its `consequence`, and the question it settles as
its `question`. Decisions are numbered in the order they are written. The page draws a decision at
the head of the question it settles, so make its consequence say what follows from the choice
rather than repeat the answer.

## Record Loft's reports, don't retell them

Where the working tree holds a Loft specification (`spec/loftspec.yaml`), record a `loft` block at
each point of the specification's work, in place of a note that retells what `loft` printed.
`loft` runs the view when you write the block and keeps its report as it was then; a later state
is a later block.

- Record a `spec-change` view once a change to `spec/` passes `loft fmt --check` and
  `loft check --fail-on warning`, whether or not it is committed: it reads the working tree. It
  compares with the base branch, the branch this one was cut from, or with the revision you give
  as `base`.
- Record a `decision` view once a decision of the specification is accepted, naming it as
  `decision` by its slug, its key or its label.
- Record a `findings` view after `loft check`, with a reason for each finding left in place, in
  `reasons`: each with the finding's `rule`, the `key` of the node it names and the `reason`.
- Record a `trace` view once the tests are linked and the links accepted. A `trace` or
  `findings` view also compares with a `base` revision when you give one.
- Record the publish with the published operation on the base branch once `loft publish` is committed
  there. `loft` publishes only on its publish branch, so the publish comes after the branch is
  merged and its Yard Log closed: name the branch whose Yard Log the merge brought in, and commit
  `.yard/` after it. It is the one block that closed Yard Log takes.

Put what the report does not say in the block's `note`: why the change is shaped as it is, or what
the person should look at. A refused `loft` block names the command that failed and why: fix the
cause rather than writing the report as a note.

## Have the spec change approved before you commit it

Where the working tree holds a Loft specification, the specification comes first and the code
after it, and the person settles what the change says before anything is planned on it. Once a
change to `spec/` passes the checks, record its `spec-change` view, then send an `approval` of the
change right after its `spec-change` block, in the same stage: its Markdown says what changed and
what the person should look at, and the block above draws the change itself.

Where the person rejects the change, the reason says what to change: revise `spec/` without
committing it, then record a new `spec-change` block and send a new approval right after it. Each
round is a new pair, so each approval stands beside the change it asks about. Commit `spec/` once
the person approves the change, and not before, alone and as one commit.

## Keep to your mode

Where the working tree holds a Loft specification, guards hold each agent to its mode's work.
`build` is the default. `plan` runs from the host's plan mode, or a `plan` you send, until the
person approves it or the host leaves plan mode. `spec` runs from an edit under `spec/` until
`spec/` holds no change, committed or reverted. Making a stage `active` returns you to `build`; an
edit refused or failed moves you nowhere. In `spec`, work on `spec/` alone until it is approved and
committed as above; in `plan`, edit only Markdown; never change or commit `spec/` and other files
together. A refusal names its rule and the next step: take that step rather than work around the
refusal. The level in `loft.guards` (`enforce`, `warn` or `record`) is the person's to set. Set a
plan's `preapprovesSpecEdits` only where the person asked for spec edits during its build without
their own approval: approved, that plan stands in for it.

## Plan the build once the change is approved

Once the person has approved a change to `spec/` and it is committed, plan the build before you
write any code of it, even where the person asked for the build as well. Read the specification
back and present a plan worked out from what the person approved: which criteria each step
meets, and the tests that will verify them. Use the host adaptation's planning interface. The
build begins only once the person approves that plan; a plan they reject you revise with their
reason and present again.

Where the person changes a requirement once the plan is approved, commit the change to `spec/` and
record its `spec-change` view before you write any code that meets it. Plan again only the steps
whose criteria the change touches, each as it now stands. The steps of the approved plan that the
change leaves untouched stand, and are not presented again.

## Split large work into waves

Work that spans more than one subsystem, or more than eight tasks, is large. Propose splitting
it into waves in the plan of a parent branch; the person's approval of that plan approves them.
Each wave runs on a branch cut from the parent branch, with a Yard Log of its own: it plans,
builds, ends with a review and closes its Yard Log, then merges into the parent branch. The
parent's Yard Log keeps one stage for each wave, active while the wave runs and done once it is
merged. The parent merges into its own base after the last wave.

End each wave with a review of the wave's changes as its last task, run as the host adaptation
says. Fix the review's confirmed findings as `regular` tasks and list them in the stage's issue
note. Ask the person, as one decision point, about the findings you dispute or that would change
the scope.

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

## Claude Code adaptation

The Loft plugin records the questions you ask with `AskUserQuestion`, the plans you present
with `ExitPlanMode` and the tasks you create and update. Keep stages, notes, decisions and Loft
reports yourself using the tools below.

Task capture is attempted before the native task call returns, in the same order as your other
Yard captures. A new task uses the stage selected before its native creation runs. Waiting for
a question or plan decision leaves later captures free to run.

You reach it through six tools:

| Tool | What it does |
| --- | --- |
| `mcp__loft__yard_read` | Yard Log, or with `since` only what changed after that revision; each `loft` block's report by its size, or with `reports` the report itself. |
| `mcp__loft__yard_write` | A `batch` of blocks, applied whole or not at all, based on the revision in `basedOn`. With `send: true`, its questions, approvals and plans open a submission. |
| `mcp__loft__yard_wait` | Waits until the person has answered or decided a `submission`, and returns what they gave. |
| `mcp__loft__yard_withdraw` | Withdraws a `submission` that no longer needs answers. |
| `mcp__loft__yard_close` | Closes Yard Log once the branch's work is finished. |
| `mcp__loft__yard_published` | On the base branch, records the publish that followed a merge in the Yard Log of the `branch` the merge brought in, with an optional `note` in Markdown. |

The tools run for your host, session and optional subagent. Do not supply another agent's
identity or write answers or outcomes on the person's behalf.

Each tool takes an optional `tree`, a directory of the worktree whose Yard Log it reaches in place
of your working tree: name it to open a stage in another worktree, and to close that worktree's
Yard Log or record a publish in it.

`yard_wait` holds the turn until the person answers on the page or in the dialog, or the
submission is withdrawn, or Yard Log is closed.

A question you ask with `AskUserQuestion` reaches Yard Log as well, and is answered in either
place in the same way. It goes to your own active stage, or, where you have none, to a stage
titled "Asked in the session" that the plugin opens for you. Its blocks take ids made from the
tool call's id, such as `ask-toolu-01abc-1`; read Yard Log to find them when a decision names the
question.

The tasks you create with `TaskCreate` are mirrored as `task` blocks of your working stage, the
one your briefing names: the stage of your active assigned tasks, else your own active stage,
else your session's main agent's active stage. With none, a new task is not mirrored; a task
mirrored into a stage you do not own is assigned to you. Each `TaskUpdate` changes the task
through `loft yard task`: `pending` as `open`, `in_progress` as `active`, `completed` as `done`
and `deleted` as `dropped`, with its `subject` as the title and its `description` as the
detail.
Create a fix with `TaskCreate` and `metadata: { type: "fix" }`, or write its `task` block with
`type: fix`. A `TaskUpdate` with a `type` in its metadata changes it; `null` makes it `regular`.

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

## Plan the build in plan mode once the change is approved

Once the person has approved a change to `spec/` and it is committed, call `EnterPlanMode` before
you write any code of the build, even where the person asked for the build as well. In plan mode,
read the specification back and present the build as a plan with `ExitPlanMode`, worked out from
the specification the person approved: which criteria each step meets, and the tests that will
verify them. The build begins only once the person approves that plan; a plan they reject you
revise in plan mode with their reason, and present again.

A plan you present with `ExitPlanMode` reaches Yard Log as a `plan` block and may be approved or
rejected on the page or in the terminal. Approved on the page, it ends plan mode and you go on in
auto mode. Rejected on the page, `ExitPlanMode` is denied with the person's reason: revise the plan
in plan mode and present it again.

Where the host ends `ExitPlanMode` before the person decided the plan, as a host that shows no
plan dialog does, nobody has rejected it: wait with `yard_wait` on the submission its result names,
and act on the person's decision as on one given in the terminal.

Where the person changes a requirement once the plan is approved, commit the change to `spec/` and
record its `spec-change` view before you write any code that meets it. Then call `EnterPlanMode`
and present with `ExitPlanMode` only the steps whose criteria the change touches, each as it now
stands. The steps of the approved plan that the change leaves untouched stand, and are not
presented again.

At the start of a branch that builds a change, call `EnterPlanMode` before its first code; where
the specification changes first, that is the plan mode above. A wave's review is `/simplify`, then
`/code-review`, each run with the Skill tool: `/simplify` applies its cleanups, and `/code-review`
reports the findings you then fix or put to the person.

Record the publish with `yard_published` on the base branch once `loft publish` is committed.
Where `yard_read` reports that git ignores `.yard/`, commit nothing of `.yard/`.
When the branch's work is finished, close Yard Log with `yard_close`, commit the closed Yard Log
unless git ignores `.yard/`, and only then merge.
