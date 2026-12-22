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
