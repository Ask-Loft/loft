---
kind: fixed
---
At Build, a rebase or a merge of the base that changes what was agreed is asked about before it runs.

Between two tasks, the guard `follow-base-unasked` now measures the move the branch lacks, as git
last fetched the base, and refuses a rebase or a merge whose move changes a spec node the intent or
the approved spec diff agreed, naming the nodes, until the person answers a base-move question
with a rebase. The question then offers a rebase, as a move not yet taken.
