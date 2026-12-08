---
kind: added
---
`loft yard usage` records the tokens of a run that no Loft hook saw, such as a reviewer a script starts.

It reads the run's host, session, task and requests as JSON, and counts each request toward the
stage of the task assigned to that session, through the page server while one runs or as it would
count them while none does. The run shows on the page as one turn of its session. Each request's
event id keeps a repeated record from counting twice.
