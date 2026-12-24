---
name: stage-workflow
description: Set up, plan, run or resume a Loft stage in T3 with sequential waves in a single checkout, a persistent worker per wave and independent review. Use for requests to coordinate this staged workflow. Workers and reviewers follow their assignment without starting another stage.
---

# Stage workflow

The parent T3 thread is the user's point of contact. Own research, technical direction,
specification, planning, verification, review and integration. Give implementation and
corrections to one persistent worker per wave. Work in sequence. Wait for a handoff
before editing, testing, reviewing or changing branches. Only the repository's paired
read-only reviews may overlap, and only when the user allows parallel review.

Read the checkout's `AGENTS.md` and the installed Yard skill, including its planning,
delegation and waves references. Use the project `loft-spec` skill and Yard's specification
reference for changes to the contract. Keep stage records, prompts and review output
out of the public history. Git ignores `.yard/` here. Never force-add it.

## Set up or resume

Inspect the worktree path, current branch, HEAD, pending changes and active threads.
Preserve unrelated work. On resume, recover the stage baseline, integrated waves,
current wave base, worker link, task assignments, approvals, outstanding findings and
next action from Git, Yard and the conversation. Read the worker thread and reconcile
its status with the checkout before resuming. If work might still be running, wait.
Resolve conflicting state before making changes. Reuse decisions already made.

For **planning only**, establish the intended base, investigate and propose waves with
dependencies, acceptance criteria and checks. Defer staffing choices that do not affect
the plan. Stop before creating branches, editing the specification, committing or
launching workers unless separately requested.

For a new stage, settle the checkout in the T3 conversation **before writing to Yard**.
Show the current branch and ask for any missing branch choice. Offer to use a current
feature branch with an open or as yet unopened log, or create a stage branch from a
chosen branch, tag or commit. Start a new branch for a detached HEAD, a closed log or
an integration branch (`main`, `develop` or `develop-X.Y`). Get the new name and starting
ref, resolve the ref to a commit and create the branch in this checkout. Keep the final
destination separate from the starting ref. Confirm the selected branch and that its
log can take writes before opening the stage. If blocked, resolve the choice with the
user without writing to the starting branch's log.

Establish the intended merge destination before opening the log. On the first
`loft yard write` for the stage branch, pass `--base <destination-branch>`. For each
wave's first write, pass `--base <stage-branch>`. Record the worktree, branch and log
key. On reuse or resume, verify the recorded base. Later writes cannot change it.
If it differs, resolve the mismatch with the user before relying on reports.

Inspect T3's providers, models and reasoning options.
Show supported choices and group remaining questions in one Yard submission.

- Confirm any unclear goal or boundary.
- Confirm permission for a new persistent T3 thread per wave and the worker's provider,
  model and reasoning effort. Offer provider defaults and check actual option names.
  Respect the repository's pinned review models and minimum effort. Offer supported
  higher effort. On branches without pinned reviewers, agree on the independent
  reviewer's provider, model and reasoning effort. If a selection is unavailable, explain
  and ask before substituting.
- Establish which steps need individual approval and what the user preapproves for
  a wave or the stage. Ask explicitly about local wave merges. Track final integration,
  push, PR and release permissions separately.

Record the baseline, choices, authorization and roadmap. Give each wave a parent-log
stage. Propose the sequence for approval before execution. Maintain dependencies,
outcomes and remaining work there. Each wave branch has its own Yard Log.

The user can preapprove a whole stage. Record the scope once and carry it into each
handoff. Explain at setup which decisions Yard will still require. A plan approved
in the parent log cannot satisfy a wave's guards. Use the active adapter's mechanisms
and ask only for outstanding decisions or changes outside the grant. Send required
decisions through Yard and wait for the user's verdict. Never supply answers for them.

## Run one wave at a time

### 1. Prepare the wave

Research the architecture, alternatives and constraints. Establish a reproducible
baseline, regression cases and evidence for each acceptance criterion. Resolve design
choices with the user where needed. Activate the wave in the parent log. With the
checkout clean and idle, save the latest integrated stage commit as the **wave base**.
Create the wave branch there in this checkout and open its log. Review from this base
so the diff includes the specification.

For behavior changes, follow the Loft specification workflow on the wave branch.
If the user explicitly preapproves specification edits, secure that approval in
**this wave's log before the first spec edit**. Check the latest plan approval there.
If it does not already cover this work, submit a plan for the wave's specification
work with `preapprovesSpecEdits: true` and wait for approval. Once editing starts,
Yard blocks new plans until the spec gate passes. Only the latest plan approval
counts, while still valid and flagged. Never fall back to an older approval.
Without an explicit grant, leave the flag unset and use the ordinary spec gate.

Run formatting and lint checks and record Yard's findings and spec change against
the wave base. Unless the wave's preapproval still applies, place an approval directly
after the spec change in the same stage, submit it and wait for approval.
Commit the specification separately before code. If existing criteria cover the work,
identify them. For documentation alone, scope checks to the affected documents.

Read back the contract and plan the implementation and verification against it.
Specification approval alone does not authorize implementation. When the grant also
covers spec corrections during the build, set the flag on the wave's build plan too.
Approving an unflagged plan ends the earlier preapproval. Obtain build plan approval,
then register bounded tasks before work starts. Assign one owner for each build,
test run and commit. Keep a single issue note per build stage.

### 2. Hand off and wait

When the user has asked for new worker threads, use `t3_thread_launch` for a dedicated
persistent worker. Bind `workspaceStrategy` to `existing_worktree` with the exact current
`worktreePath` for a linked checkout, or `root` only when working in the project root.
Supply the selected instance and model in `modelSelection` and effort in `modelSelection.options`. Launch
idle, verify the thread's checkout and settings with `t3_thread_read`, and save its ID
and link in Yard. Use `t3_thread_send` for the assignment and later fixes. If persistent
threads are unavailable, bring the limitation to the user before changing the workflow.

Give the worker a self-contained handoff.

- Include the worktree, branch, expected HEAD, wave base, goal, exclusions, approved
  decisions, criteria, sources, relevant files, design and constraints.
- Name the Yard stage and task IDs. Have the worker verify the checkout and branch
  before editing, read the log under its own caller identity and claim or confirm its
  assignments before starting. Keep those IDs through handoffs.
- Describe baseline measurements, failure cases, required tests, docs, trace links,
  commit ownership and evidence to return. Require a failing focused test first for
  code, the smallest correct implementation and negative checks. Follow `AGENTS.md`
  for Software Plant boundaries, source limits, change files and generated packages.
- After self-review and the assigned checks, the Claude worker must run `/simplify`
  in its own Claude Code session before handing the implementation back. The worker
  inspects the cleanups, reruns affected checks and formats before reviewing and
  accepting affected links in `loft.trace.yaml`. Require the worker to report what
  changed or confirm that `/simplify` made no changes. If the command cannot run
  in that session, the worker reports the blocker to the parent.
- Report blockers and proposed deviations to the parent. Leave user decisions,
  branch switches, merges and publication to the parent. Return the commit or pending
  diff, checks and results, remaining risks and open tasks. Leave the wave log open.

Wait for the worker to finish its turn and release the checkout. After interruption,
check for pending work and inspect the actual diff before continuing the same thread.
An ended run alone does not complete a task.

### 3. Verify and review

Before verification, confirm the worker reported the result of `/simplify`. If it
is missing, return the step to the same worker. A manual pass by the parent cannot
substitute for the worker's run, even if the parent's session lacks the command.

Inspect the entire change against the wave base. Verify acceptance and regressions
against matched inputs with focused checks. Use previews or demos only when relevant
and authorized. Identify the exact revision or file hashes tested. Recheck evidence
whose inputs changed. Follow the checkout's commit gates before each code commit
(`cargo gate` where prescribed). Run the workspace suite at most once per commit,
with no competing runs. Preserve separate green commits for completed steps.

Follow `docs/contributing/review.md` and its checklist where present. They supersede
Yard's default closing review here. Freeze a clean candidate that includes the
worker's verified cleanups. Give reviewers the scope, constraints, base, candidate
and checks already run. Keep prompts and output outside the checkout.

- Use the repository review runner with the explicit wave base, author stage and
  caller, following its setup checks. For a user-directed sequential run, invoke
  `scripts/agent-review/review.py` first with `--only claude`, then with `--only codex`
  on the same clean commit. Otherwise follow the repository's review scheduling.
  Check the branch, HEAD and status between runs and afterward. Record failures or
  missing reviews explicitly. A failed run cannot count as a review.
- Reviewers read and report only. No builds, tests, edits, Yard writes, worktrees,
  commits or pushes. The author records the round through the runner and Yard.
- On a checkout without that guide, follow its review rules and Yard's closing review.
  Arrange a fresh independent reviewer with the agreed settings under the host's
  delegation rules. Request read-only analysis of correctness and simplification.
  If a review command would edit or delegate without permission, have the reviewer
  apply its criteria manually and say so.

### 4. Resolve findings

Combine findings with source attribution, flag disagreements and remove duplicates.
Verify each with a focused reproduction or file and line evidence. Record verdicts and
reasons in the issue note. Rank by impact from P0 (critical failure), P1 (significant
behavior, design or performance), P2 (maintainability or coverage) to P3 (polish).
Present the verified list together for the user to select fixes under Loft's review
rules. Keep disputed and out-of-scope decisions visible.

Register correction tasks in Yard. Return the selected fixes as one ranked list to the
**original worker thread** with the new task IDs. Include locations, evidence,
implementation guidance, regression cases and acceptance criteria. For fixes that
require another review round, include the same worker-side `/simplify` step in the
handoff and limit it to the fixes.
Verify each correction after handoff. Retain the selected regression tests and their
trace links. Follow the review guide for declined tests, nonmechanical fixes reviewed
against the last reviewed commit and the user's decision on further rounds. Record
review results and outstanding limitations as the guide requires.

### 5. Integrate and continue

Record the final verified candidate SHA after corrections and any required reviews.
Keep the last reviewed SHA separately. For a mechanical fix that needs no further
review, record the author's verification of the fix and use the corrected commit as
the candidate. If local merge permission is missing, report readiness and leave the
wave log open.

Before **any** log close, read Yard again. Match the worktree path, checked-out
branch name and log key to the recorded wave or stage. Stop on a mismatch even if
HEAD is correct. Closing the wrong log also withdraws its open submissions.

Once authorized, confirm the worker is idle, the wave tree is clean, HEAD equals
the verified candidate and the stage branch still points to the wave base. If either
tip moved, reconcile and reverify the result, including any required review, before
closing the log. After the identity check, close the wave log, switch to the stage
branch and recheck its name and tip. Merge the verified SHA with
`git merge --no-ff <candidate>`. This keeps each wave on its own line for Loft's
check that specification changes precede code.
Compare the integrated tree with the tested result. Record the merge and any follow-up
in the parent log. Mark the wave done only after integration. Then start the next
authorized wave.

## Finish the stage

Verify the combined result against the stage baseline and earlier regressions. Complete
the branch review and outstanding checks without repeating a workspace run for the same
commit. Report the tested revision, findings, evidence, limitations and integration
status. Before final integration, confirm authorization, destination and the complete
diff including inherited changes. Target PRs at `develop` or the designated
`develop-X.Y` for work on a minor line. Verify the stage branch and log identity
as above before closing the stage log for merge. Skip a self-merge and verify the
resulting revision. Leave publication to an explicitly approved release on `main`.
Report only actions actually taken.
