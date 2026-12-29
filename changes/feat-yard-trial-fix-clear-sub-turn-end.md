---
kind: fixed
---
A sub-assembly's agent at Specify can end its turn without the approval it may not send.

The guard `turn-end-in-spec` keeps a sub-assembly's turn going once, until its gate spec approved
passes, the agent sends the person a submission after its latest `spec-change` view, or the main is
sent back after it. Its steps name the view to record, or each node the view found differing from
the part and the main's Specify, and never an approval. The assembly skill says so.
