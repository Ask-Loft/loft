---
kind: added
---
Each station of an Assembly starts from its own inputs: `loft yard assembly brief` gathers them, and the Claude Code plugin starts the station from them.

Build takes the approved spec diff, QA the diff with Build's tasks and checks, and Ship QA's proof,
not the whole conversation that came before. When the Assembly moves on to a new cycle, the plugin
compacts the conversation and gives the agent the station's brief as its next prompt. The terminal
still shows the whole conversation. A session a program drives, through `claude -p` or the SDK,
cannot compact, so there the plugin gives the brief without compacting.
