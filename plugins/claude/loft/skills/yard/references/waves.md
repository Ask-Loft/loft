# Waves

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

## The wave's review in Claude Code

A wave's review is `/simplify`, then `/code-review`, each run with the Skill tool: `/simplify`
applies its cleanups, and `/code-review` reports the findings you then fix or put to the person.
