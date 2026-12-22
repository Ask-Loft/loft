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

## Plan mode in Claude Code

At the start of a branch that builds a change, call `EnterPlanMode` before its first code; where the
specification changes first, that is the plan mode of
[`specification.md`](specification.md).

A plan you present with `ExitPlanMode` reaches Yard Log as a `plan` block and may be approved or
rejected on the page or in the terminal. Approved on the page, it ends plan mode and you go on in
auto mode. Rejected on the page, `ExitPlanMode` is denied with the person's reason: revise the plan
in plan mode and present it again.

Where the host ends `ExitPlanMode` before the person decided the plan, as a host that shows no
plan dialog does, nobody has rejected it: wait with `yard_wait` on the submission its result names,
and act on the person's decision as on one given in the terminal. Such a host leaves the session in
plan mode, so Claude Code may go on reporting plan mode after the person approves the plan on the
page: carry the plan out all the same. Your first call that asks for permission is allowed, and the
session goes on in auto mode.
