## GitHub Copilot adaptation

Use the `loft` command line for Yard. The hooks of the `loft` plugin, which holds this skill, give the
session its briefing, judge its tool calls by Yard's guards and record its turns. They run in local
sessions of the Copilot CLI and of the Copilot harness in Visual Studio Code, but do nothing on
Windows. In the GitHub Copilot app they were seen to run only in 1.8.0 for macOS, in the current
checkout of a trusted project. Wherever you are, assume that none runs until this session has its
briefing.

### Your caller

The briefing at the start of the session ends with the line that names you:
`Yard caller: --host github-copilot --session=SESSION`, with your own id for `SESSION`. Give exactly
those arguments to every operation below. The briefing is also your first marked read, whose
revision it states.

Where Yard Client waits to be asked, the start says so, with no briefing and no such line. Work as
you would without Yard, and keep no Yard Log. Your loading this skill asks for nothing: only the
person asks, with a prompt whose first line is exactly `Use Yard`, for this session alone. If they
want Yard, tell them so. That prompt brings the briefing.

Without that line you have no caller: run no `loft yard` command, even where this skill was loaded
by hand. Never take a session id from another conversation, a file, the directory or the latest
start. The key of a stage, a task, a submission or Yard Log is no session. In your shell `loft` refuses
another `github-copilot` caller than your own session, and a refusal that says the caller is not this
shell's session is no reason to try another. Without `--host` a command acts for a session of another
host, and nothing refuses it: your work would go down as that session's. So leave neither argument out.

If the project uses Loft and the session began with neither the line nor the notice, tell the person,
and what they can do, in this order:

1. Check in Copilot that the `loft` plugin is enabled and that the folder is trusted, since a
   project's hooks and plugins can wait for that, and that `loft` is on the search path of the
   client. Leave installing, enabling and trusting to the person.
2. Send a prompt whose first line is exactly `Use Yard`: it brings the briefing where this session has
   yet to read Yard Log.
3. Where that brings no briefing, resume the session, which starts it again. Then start a new local
   session.

"Yard is unavailable." means that the briefing failed. Have the person run `loft yard doctor` in a
terminal, then send `Use Yard` again. Go on with work that needs no Yard, if they want it.

A start that says the plugin found no `loft` that serves GitHub Copilot means more than that: the hooks
judge and record nothing in this session. Do as it says, and hold yourself to the project's rules.

| Operation | Command |
| --- | --- |
| Read | `loft yard read --host github-copilot --session=SESSION --mark-read --format json` |
| Write | `loft yard write --host github-copilot --session=SESSION --input - --based-on REVISION --format json` |
| Wait | `loft yard wait --host github-copilot --session=SESSION --submission KEY --timeout 540 --heartbeat --format json` |
| Withdraw | `loft yard withdraw --host github-copilot --session=SESSION --submission KEY --format json` |
| Close | `loft yard close --host github-copilot --session=SESSION --format json` |
| Record a publish | `loft yard published --host github-copilot --session=SESSION --branch BRANCH --format json` |

Only the main agent keeps Yard Log. Your caller is yours alone: a subagent runs no `loft yard` command
and never acts under your caller, since it has none of its own.

### Questions and plans go to the page

Send questions, approvals and plans to the Yard page with `--send`. Before you send the person to the
page for a decision, run `loft yard page` in the intended worktree and give them the address it
verified, never one from memory. After a deliberate stop, run `loft yard start` only when the person
asks.

Do not ask through Copilot's own question dialog or plan mode: neither reaches Yard Log. Approval on
the page neither changes Copilot's mode nor grants a permission; both still govern what you may run.
Nor does it go the other way: a permission Copilot grants approves nothing in Yard Log.

Nothing tells you that the person has decided, so wait: run the wait with the submission key the
write gave. A wait that ends `pending` has no answer yet and has tried to tell Yard that you are still
there: run the same `loft yard wait --heartbeat` again, on the same submission, with nothing else
between, for as long as you need the decision. After 60 seconds without one, another session may take
the submission up.

Copilot moves a shell command to the background once its `initial_wait` is over: give the call an
`initial_wait` above the wait's `--timeout`, such as 600 seconds, or, where it refuses that,
`--timeout` fewer seconds. A wait in the background still runs and still holds the submission: check
it until it ends, and take its result. Only where that is `pending` do you run the wait again. To
give it up earlier, stop it and make sure that it has exited. Never run two waits on one submission:
the second is refused as `leased`. Where a result is lost, read Yard Log: its `submissions` are
those still open, and a wait on one already decided gives the decision at once.

Never take a `pending` result for an answer or an approval, and never write the person's answer
yourself. Do not end your turn while a decision you need is pending: no later message brings it.

### Tasks

Your to-do list is not mirrored, so write each `task` block yourself: `active` before its work
starts, `done` as its work ends. To take a task up, write it whole, every field it already has
included, with your own host and session as its `assignee`:

```sh
loft yard write --host github-copilot --session=SESSION \
  --input - --based-on REVISION --format json <<'JSON'
[{"id": "TASK-ID", "kind": "task", "stage": "STAGE-ID", "title": "TITLE", "state": "active",
  "assignee": {"host": "github-copilot", "session": "SESSION"}}]
JSON
```

The quotes around the first `JSON` keep the shell from reading anything in the batch. Neither
`loft yard task` nor a write without an `assignee` assigns it. Once it is yours,
`loft yard task TASK-ID --state STATE`, with your caller's arguments and `--format json`, changes
the state alone, and `--type fix` marks a fix.

The end of the session returns the active tasks assigned to you to open, still assigned to you. An
interruption of your turn does not: Copilot tells Yard of none. When you go on, read Yard Log and
make active those you take up again.

### Limits

- A guard's refusal denies the call with its reason: take the next step it names. A breach that is
  only warned of or recorded shows on the page, and you are not told.
- No refusal is no proof that a call was judged: a hook that runs out of time leaves the call to
  Copilot's own permissions, and an edit by a tool the guards don't know is let through. Hold yourself
  to your mode's work. A subagent's calls are not judged at all.
- Copilot reports a shell command that failed as a success and gives no exit code. So a run of a check
  your stage declares shows as running and then as interrupted, never as passed or failed. Say in your
  task what the check gave. A check that a gate needs passed has to be run by an agent of another host.
- While the person has the Assembly you work in paused, every tool call is denied except a command that
  only reads Yard Log or that resumes the Assembly as the person asked.
- Yard counts your tokens only where your client keeps each request's counts on this machine: the tested
  Copilot CLI does and the tested harness in Visual Studio Code doesn't. Where the page shows none they are
  unknown, not zero: tell the person so and give no estimate. Look for them in none of Copilot's own files.
