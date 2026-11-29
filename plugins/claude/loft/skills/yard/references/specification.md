# The specification's work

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
what the person should look at, and the block above draws the change itself. Only the approval
placed directly after the view, in its stage, and sent after it counts for the gate: one in
another stage, placed above the view, or placed after another block that follows the view does
not.

Where the person rejects the change, the reason says what to change: revise `spec/` without
committing it, then record a new `spec-change` block and send a new approval right after it. Each
round is a new pair, so each approval stands beside the change it asks about. Commit `spec/` once
the person approves the change, and not before, alone and as one commit. Stage all of `spec/` with
`git add spec/` before that commit, so that it holds what the view showed: a commit that would
leave a file under `spec/` untracked, unstaged or outside its pathspecs is refused, and so is one
made while git ignores a file under `spec/`, which the view reads and no commit holds. Make it with
neither `--amend` nor `--pathspec-from-file`, which the guard cannot read before they run. These
steps are the spec gate.

## Plan the build once the change is approved

Once the person has approved a change to `spec/` and it is committed, plan the build before you
write any code of it, even where the person asked for the build as well. Read the specification back
and present a plan worked out from what the person approved: which criteria each step meets, and the
tests that will verify them. Use the host adaptation's planning interface, which
[`planning.md`](planning.md) gives. The build begins only once the person approves that plan; a plan
they reject you revise with their reason and present again.

Where the person changes a requirement once the plan is approved, have the change approved through
the spec gate above, then commit the change to `spec/` and record its `spec-change` view before you
write any code that meets it. Plan again only the steps whose criteria the change touches, each as
it now stands. The steps of the approved plan that the change leaves untouched stand, and are not
presented again.

## Plan the build in plan mode once the change is approved

Once the person has approved a change to `spec/` and it is committed, call `EnterPlanMode` before
you write any code of the build, even where the person asked for the build as well. In plan mode,
read the specification back and present the build as a plan with `ExitPlanMode`, worked out from
the specification the person approved: which criteria each step meets, and the tests that will
verify them. The build begins only once the person approves that plan; a plan they reject you
revise in plan mode with their reason, and present again.

Where the person changes a requirement once the plan is approved, have the change approved through
the spec gate, then commit the change to `spec/` and record its `spec-change` view before you write
any code that meets it. Then call `EnterPlanMode` and present with `ExitPlanMode` only the steps
whose criteria the change touches, each as it now stands. The steps of the approved plan that the
change leaves untouched stand, and are not presented again.
