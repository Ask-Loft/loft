---
kind: changed
---
A question an agent asks with `AskUserQuestion` in Claude Code goes to its working stage, so a subagent working an assigned task asks in that task's stage.

Before, it went to the agent's own active stage, and a subagent with none had a stage opened for
it. A stage the plugin opens on an Assembly's branch, for a question or a plan, belongs to the
station of the Assembly's current cycle. The `assembly` skill says that subagents may work Build's
tasks in parallel, each asking in its task's stage while the others go on.
