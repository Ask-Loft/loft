---
kind: added
---
`loft yard hook --provider github-copilot` guards a Copilot session's tool calls and shows its activity on the page.

Shell commands, edits and new files are judged as any other agent's, and a refusal is denied with
its reason. The page shows the session's turns and tool calls, and its end returns its active tasks to open.
Copilot reports no exit code, so a declared check has no result there. Register the hook for the events
`docs/yard.md` lists. Subagents aren't guarded, and a hook that runs out of time leaves the call to
Copilot's own permissions.
