---
kind: fixed
---
An Assembly whose agent closed its Yard Log can now be dropped, and its open pull request recorded
as closed without a merge.

`loft yard close --drop` and `loft yard assembly pr --state closed` refused such a Yard Log, so an
Assembly whose pull request the forge closed without a merge never ended. Both now keep the
agent's close, and the drop records the idle time before it as a pause. The briefing asks for the
record of a merge only while one can still come, and otherwise says that the person can drop an
Assembly that has not ended.
