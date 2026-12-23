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

Where Yard Client waits to be asked, the start gives the line below a notice that says so, with no
briefing. Work as you would without Yard, and keep no Yard Log. Your loading this skill asks for
nothing: only the person asks, with a prompt whose first line is exactly `Use Yard`, for this
conversation alone. If they want Yard, tell them so. Once they sent one, read your briefing as the
caller that the line names, which is `context.text` in the result:

```sh
loft yard read --host grok-build --session=SESSION --context --mark-read --format json
```

Without that line, leave Yard alone: run no `loft yard` command, even where this skill was loaded by
hand. Nothing replaces the line, so don't look for a substitute: open no file under `.yard/` or
`~/.yard/` to find an id, and never take a session id from another conversation, a file, the
directory or the latest start. The key of a stage, a task, a submission or Yard Log is no session.

Tell the person that this conversation has no Yard caller, and how to get one:

1. Check that `~/.cursor/hooks.json` holds Loft's hooks, and that `sessionStart` ran and succeeded
   in the client's Execution Log. Leave installing or changing hooks to the person.
2. Then open a new local conversation in the Agents Window. The editor's sidebar can leave the start
   out, and a conversation that began before the hooks were installed had none. One that began before
   `loft` was updated can need the same.

Go on with work that needs no Yard, if the person wants it. Use Yard only if a briefing with that
line reaches this conversation after all.

`loft` refuses a caller whose start no hook recorded, or whose conversation has ended or gone to
the background, also while a command waits. If it says `no recorded start`, stop using Yard and tell
the person the same. The start of a subagent leaves your caller as it is.

- "Yard is unavailable." above the line means that the briefing failed: read Yard Log with your
  caller, and run `loft yard doctor` where that fails too.
- "Yard's guards are unavailable in this conversation" means that nothing judges or records its
  calls, and that `loft yard` can refuse your caller: tell the person, and that a new conversation
  can have both once the Yard home can be written.

| Operation | Command |
| --- | --- |
| Read | `loft yard read --host grok-build --session=SESSION --mark-read --format json` |
| Write | `loft yard write --host grok-build --session=SESSION --input - --based-on REVISION --format json` |
| Wait | `loft yard wait --host grok-build --session=SESSION --submission KEY --timeout 540 --heartbeat --format json` |
| Withdraw | `loft yard withdraw --host grok-build --session=SESSION --submission KEY --format json` |
| Close | `loft yard close --host grok-build --session=SESSION --format json` |
| Record a publish | `loft yard published --host grok-build --session=SESSION --branch BRANCH --format json` |

Yard records the runs of the checks that your stage declares from your shell calls, by the exit code
the client reports of each. The Agents Window reports none for a command that fails, so that run has no
end: it shows as running or interrupted, never as failed. Say in your task what failed.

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
