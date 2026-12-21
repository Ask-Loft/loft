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

Only if it succeeds and `workingTree.usesLoft` in its result is `true`, read your briefing, which
is `context.text` in the result, and which marks its revision as read:

```sh
loft yard read --host grok-build-tui --session="${GROK_SESSION_ID:?}" \
  --context --mark-read --format json
```

Otherwise leave Yard alone, since a read can write files in a repository that does not use Loft.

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
