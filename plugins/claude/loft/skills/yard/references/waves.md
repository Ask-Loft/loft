# Waves

## Split large work into waves

Work that spans more than one subsystem, or more than eight tasks, is large. Propose splitting
it into waves in the plan of a parent branch; the person's approval of that plan approves them.
Each wave runs on a branch cut from the parent branch, with a Yard Log of its own: it plans,
builds, ends with a review and closes its Yard Log, then merges into the parent branch. The
parent merges into its own base after the last wave.

## Open each wave under its parent's stage

The parent's Yard Log keeps one stage for each wave, written `planned` while the wave runs, and
never `active`, since an active stage is the agent's own working stage.

The agent that cuts a wave's branch opens the wave's Yard Log at once, before any work on the wave,
with a write in the wave's worktree that names the parent's branch and the parent's stage that
opens the wave, from the parent's plan; the write may hold no block. The wave takes the parent's
branch as its base, and a write in the wave that adds the parent's stage is refused, since that
stage belongs to the parent's Yard Log.

Where another write opened the wave's Yard Log first, such as a plan or a question recorded for
you, a later write can still name the parent, in the same way, if the base branch recorded is the
parent's branch. With another base branch, as for a branch cut from `HEAD`, the wave names no
parent, since no write changes the base.

Where a branch is cut from a branch whose Yard Log is open and no plan names that stage, as for a
branch cut by hand, ask the person which stage of the parent the branch is a wave of.

The agent that merges a wave into the parent's branch writes the parent's stage for it `done`.
Close the Yard Log of a wave given up, and write its stage in the parent's Yard Log `dropped`.
Write the parent's stage for a wave `done` or `dropped` while working in the parent's worktree,
rather than by naming that worktree from the wave's.

## End each wave with a review

End each wave with a review of the wave's changes as its last task, run as the host adaptation
says. Fix the review's confirmed findings as `regular` tasks and list them in the stage's issue
note. Ask the person, as one decision point, about the findings you dispute or that would change
the scope.

## A wave's parent in Claude Code

Open a wave's Yard Log with `yard_write`, its `parent` as `BRANCH:STAGE`, its `tree` set to the
wave's worktree and its `branch` to the wave's branch; its `batch` may be empty.

## The wave's review in Claude Code

A wave's review is `/simplify`, then `/code-review`, each run with the Skill tool: `/simplify`
applies its cleanups, and `/code-review` reports the findings you then fix or put to the person.
