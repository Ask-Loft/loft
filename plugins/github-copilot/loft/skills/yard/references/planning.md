# Planning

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

## Planning in GitHub Copilot

Plan through Yard, not through Copilot's own plan mode, which Yard does not see. Explore the
repository first and settle what it can tell you. Send what only the person can decide as one
submission of questions, and wait for the answers.

Then write one complete `plan` block, with its steps, its tests and what it assumes, send it with
`--send` and wait for the decision as `SKILL.md` says. Leave the build's stages `planned` and edit
no code until the plan is approved: the guards hold you to Markdown while a plan you sent waits. A
rejected plan you revise whole, with the person's reason, and send in a new submission.
