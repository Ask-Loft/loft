---
kind: fixed
---
At Build between two tasks, a pull, rebase or merge of the base whose move cannot be measured is refused.

The guard `follow-base-unasked` measures a move before it runs, so it now refuses, whatever the
person chose, a pull of the base, a rebase or a merge after a fetch in the same call, one named by
a word the shell expands, one bringing commits the base as fetched lacks, and one git cannot
measure, saying how to make it measurable. A later base commit named by `FETCH_HEAD` or its id
counts as the base at every station.
