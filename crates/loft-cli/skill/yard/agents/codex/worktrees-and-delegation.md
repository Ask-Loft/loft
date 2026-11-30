## Delegated work on Codex

For delegated work, claim or assign the existing task through a normal Yard write first. Use
its exact ID as the prefix of every bound native step: `[yard:TASK-ID] Local checklist wording`.
The adapter updates that task in its original stage without creating another task or requiring
a worker-owned stage. The prefix binds identity; the wording does not rename the task. Retain
the prefix on every update. Unknown, malformed or duplicate bindings create no replacement;
removing a bound step leaves the task unchanged. Another assignee's progress and terminal
delegated tasks are preserved.
