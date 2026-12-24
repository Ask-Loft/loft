## Delegated work in GitHub Copilot

Keep the task yourself, since a subagent has no Yard caller: mark it `active`, give the subagent
what it needs in its prompt, tell it to run no `loft yard` command, and mark the task `done` once you
have checked its result. Give it no edit under `spec/` and no commit, which no guard would judge.

Take up a task another agent hands you by writing its block again with your own `assignee`, whole
and with its id and stage.
