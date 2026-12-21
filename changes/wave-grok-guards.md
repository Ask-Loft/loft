---
kind: added
---
Yard's guards judge the tool calls of Grok Build's local agents, whose activity reaches the Yard page.

`loft yard hook --provider grok-build` now serves turns and tool calls. A refused edit or commit is
denied in the client's own words, and a session start joins the page server unless you stopped it.
A session's end or an interrupted turn returns the agent's active tasks to open.
`loft yard wait --heartbeat` keeps a question or a plan with the session that waits on it for 60
seconds after a `pending` result, for a host that sends no heartbeat.
