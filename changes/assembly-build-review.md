---
kind: added
---
An Assembly's agent reviews its change at Build with the project's own review skills and rules, and fixes the findings before QA.

The `assembly` skill looks for them in what the session offers, in the agent's configuration folder
and in the repository with its settings. Where none of them reviews the change, the agent runs the
`code-review` skill on the branch. A finding it judges wrong is recorded as a decision, with its
reason.
