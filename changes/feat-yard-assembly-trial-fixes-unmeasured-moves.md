---
kind: fixed
---
At Build between two tasks, a pull, rebase or merge of the base whose move cannot be measured is refused.

The guard `follow-base-unasked` measures a move before it runs, so it now refuses, whatever the
person chose, a pull of the base, a rebase or a merge after a fetch in the same call, one named by
a word the shell expands, one of a local base ahead of the base as fetched, and one git cannot
measure. Each refusal says how to make the move measurable, such as fetching the base in a call of
its own first.
