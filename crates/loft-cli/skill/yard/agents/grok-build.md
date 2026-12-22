## Grok Build adaptation: the Agents Window

Use the `loft` command line for Yard. The hooks that the person set up in `~/.cursor/hooks.json`
give the conversation its briefing, judge its tool calls by Yard's guards and record its turns. The
`loft-grok-build` plugin, which holds this skill, brings none itself. They run in local conversations
only, not in cloud agents.

### Your caller

The briefing at the start of the conversation ends with the line that names you:
`Yard caller: --host grok-build --session=SESSION`, with your own id for `SESSION`. Give exactly
those arguments to every operation below. The briefing is also your first marked read, whose
revision it states.

Without that line, leave Yard alone: run no `loft yard` command, and never take a session id from
another conversation, a file, the directory or the latest start. Where the person expected Yard,
tell them that no hook gave this conversation a caller, and that they can check for Loft's hooks in
`~/.cursor/hooks.json` and start a new conversation. A conversation that began before the hooks
were installed stays without one. Leave installing them to the person.

- "Yard is unavailable." above the line means that the briefing failed: read Yard Log with your
  caller, and run `loft yard doctor` where that fails too.
- "Yard's guards are unavailable in this conversation." means that nothing judges or records its
  calls: tell the person, and that a new conversation can have them.

| Operation | Command |
| --- | --- |
| Read | `loft yard read --host grok-build --session=SESSION --mark-read --format json` |
| Write | `loft yard write --host grok-build --session=SESSION --input - --based-on REVISION --format json` |
| Wait | `loft yard wait --host grok-build --session=SESSION --submission KEY --timeout 540 --heartbeat --format json` |
| Withdraw | `loft yard withdraw --host grok-build --session=SESSION --submission KEY --format json` |
| Close | `loft yard close --host grok-build --session=SESSION --format json` |
| Record a publish | `loft yard published --host grok-build --session=SESSION --branch BRANCH --format json` |

The client gives a command it moved to the background a shell ID and an output file. The file
starts with the command's `pid`, by which it can be stopped, and ends with its `exit_code` once
it has exited.

### Take up a task

Write the whole task with yourself as its assignee, as your `Yard caller` line names you:

```sh
loft yard write --host grok-build --session=SESSION \
  --input - --based-on REVISION --format json <<'JSON'
[{"id": "TASK-ID", "kind": "task", "stage": "STAGE-ID", "title": "TITLE", "state": "active",
  "assignee": {"host": "grok-build", "session": "SESSION"}}]
JSON
```

The quotes around the first `JSON` keep the shell from reading anything in the batch.
