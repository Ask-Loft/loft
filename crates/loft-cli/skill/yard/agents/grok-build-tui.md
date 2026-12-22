## Grok Build adaptation: the Terminal UI

Use the `loft` command line for Yard. The `loft-grok-build-tui` plugin's hooks judge the session's
tool calls by Yard's guards and record its turns. They cannot give you a briefing: you read Yard
Log yourself.

### Your caller

You are the session that your shell names in `GROK_SESSION_ID`. Before anything else of Yard, ask
whether the working tree uses Loft:

```sh
loft yard protocol --host grok-build-tui --session="${GROK_SESSION_ID:?}" --format json
```

Only if it succeeds, `workingTree.usesLoft` in its result is `true` and `workingTree.onRequest` is
absent, read your briefing, which is `context.text` in the result, and which marks its revision as
read:

```sh
loft yard read --host grok-build-tui --session="${GROK_SESSION_ID:?}" \
  --context --mark-read --format json
```

Otherwise leave Yard alone, since a read can write files in a repository that does not use Loft.

Where `workingTree.onRequest` is `true`, Yard Client waits here until the person asks for it: work as
you would without Yard, and keep no Yard Log. Your loading this skill asks for nothing. If the person
wants Yard, tell them that a prompt whose first line is exactly `Use Yard` asks for it in this session.
Once they sent one, ask `loft yard protocol` again and go on as above.

Keep the `:?` in every command: it stops the command before `loft` runs where the shell names no
session. Then you have no caller. Leave Yard alone, tell the person, and never use the id of
another session, one you find in a file or directory, or one you make up.

| Operation | Command |
| --- | --- |
| Read | `loft yard read --host grok-build-tui --session="${GROK_SESSION_ID:?}" --mark-read --format json` |
| Write | `loft yard write --host grok-build-tui --session="${GROK_SESSION_ID:?}" --input - --based-on REVISION --format json` |
| Wait | `loft yard wait --host grok-build-tui --session="${GROK_SESSION_ID:?}" --submission KEY --timeout 540 --heartbeat --format json` |
| Withdraw | `loft yard withdraw --host grok-build-tui --session="${GROK_SESSION_ID:?}" --submission KEY --format json` |
| Close | `loft yard close --host grok-build-tui --session="${GROK_SESSION_ID:?}" --format json` |
| Record a publish | `loft yard published --host grok-build-tui --session="${GROK_SESSION_ID:?}" --branch BRANCH --format json` |

A command in the background has a task ID. `get_command_or_subagent_output` waits for its end with
a `timeout_ms` and gives its output; `kill_command_or_subagent` stops it.

### Take up a task

Write the whole task with yourself as its assignee. Nothing expands a variable within a batch, so
let `sed` put your id where the batch says `@SESSION@`:

```sh
sed "s/@SESSION@/${GROK_SESSION_ID:?}/" <<'JSON' |
[{"id": "TASK-ID", "kind": "task", "stage": "STAGE-ID", "title": "TITLE", "state": "active",
  "assignee": {"host": "grok-build-tui", "session": "@SESSION@"}}]
JSON
  loft yard write --host grok-build-tui --session="${GROK_SESSION_ID:?}" \
    --input - --based-on REVISION --format json
```

Keep the quotes around the first `JSON`: without them the shell would run what a title or a detail
holds between backquotes or in `$(…)`.
