---
kind: fixed
---
An Assembly whose agent closed its Yard Log can now be dropped, and its open pull request recorded
as closed without a merge.

Closed Yard Log refused both, so an Assembly whose pull request the forge closed without a merge
never ended. It now takes them and keeps the agent's close, and the drop records the idle time
before it as a pause. A pull request recorded as closed can still be recorded as merged there. The
briefing asks for a merge only while the Assembly waits for one, and says that the person can
still drop an Assembly that has not ended.
