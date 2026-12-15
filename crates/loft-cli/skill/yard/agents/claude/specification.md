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
