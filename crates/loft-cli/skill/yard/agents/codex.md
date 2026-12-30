## Codex adaptation

Use the `loft` command line for Yard. Native hooks supply session context, record supported
activity and keep the local page server running. The plugin and a `loft` with the Codex adapter
must be installed, and the plugin's hooks enabled and trusted in Codex.

After a plugin update, run `loft yard doctor` to check hook approval even when no hook ran.
If a hook is modified or untrusted, have the person inspect its source in Codex `/hooks`,
trust only intended changes and start a new session. Leave disabled hooks alone. If Codex
cannot report approval, suggest checking `/hooks` directly. Never change or bypass trust.
A missing worker alone cannot tell you whether Codex skipped a hook.

### Caller and operations

Use the identity supplied by the session hook: `--host codex --session SESSION`, plus
`--agent AGENT --agent-type TYPE` for a subagent. Keep that identity when working in another
worktree. Do not supply another caller's identity. Give that identity and `--format json` to the
six operations below; they are not for every `loft yard` command.

| Operation | Command |
| --- | --- |
| Read | `loft yard read --host codex --session SESSION --mark-read --format json` |
| Write | `loft yard write --host codex --session SESSION --input - --based-on REVISION --format json` |
| Wait | `loft yard wait --host codex --session SESSION --submission KEY --timeout 540 --format json` |
| Withdraw | `loft yard withdraw --host codex --session SESSION --submission KEY --format json` |
| Close | `loft yard close --host codex --session SESSION --format json` |
| Record a publish | `loft yard published --host codex --session SESSION --branch BRANCH --format json` |

Add your subagent arguments to each command where applicable. Pass a write's JSON batch on stdin
or through an input file; use argument arrays or correct shell quoting for values. A write's
`--based-on` is the revision you last read. On a stale refusal, read again and rebuild the write
from the new revision. Read with `--since REVISION` for changes since your last read, and add
`--reports` only when you need a Loft report in full.

The startup context is your briefing, from `loft yard read --context --mark-read`: its read is
recorded as your last, so a later read with `--since` starts from what it showed. A later prompt's
context says only whether decision notifications reach you. Read with `--mark-read` before your
first write, then base your write on that result's revision. Run the commands in your own
directory: each acts on your working tree, and `--tree DIR` names another worktree in its place,
to open a stage there or to close its Yard Log or record a publish in it. Add `--branch BRANCH`, the
branch that worktree is to be on, and the command is refused where it is on another; for `published`
alone, `--branch` is the branch merged. Each result reports the tree and the page's address, and a
read also reports whether git ignores `.yard/`; where it is ignored, leave it out of commits.

### Questions and plan approval use the Yard page

Send a decision point's batch with `--send`, give the person the page address, then await the
decision by automatic monitoring or explicit waiting, below. Never treat a timeout as approval,
and never write the person's answers yourself.

Yard submissions use the page rather than native questions. Native question dialogs and native
plan approvals are not synchronized with the page. Page approval does not switch Codex out of
plan mode or grant permissions: Codex's mode and permissions still govern what you may execute.
When the host prevents a required write, explain the constraint and keep the plan in the
conversation until the host permits that write.

### Automatic decisions and explicit waiting

Session context reports whether decision notifications are available, unavailable or uncertain.
When decision notifications are available, you may end your turn after sending the submission.
The adapter's worker monitors fully resolved submissions and notifies your already loaded
native thread when a decision arrives; automatic monitoring fulfills the shared workflow's wait.
Do not keep the agent polling or keep a turn alive just to await the person.

When availability is unavailable, uncertain or not reported, wait with `--submission` set to the
returned submission key. A wait that returns `pending` after 540 seconds has no answer yet:
read what changed, then wait again while the decision is needed. If automatic monitoring becomes
unavailable while you are active and a decision is still needed, use this explicit waiting
fallback. Neither availability nor the end of a turn is an approval.

An adapter notification identifies the Yard Log, tree, branch, submission and resolution revision;
it is not a new approval. Before acting, read with `--mark-read` using your supplied caller identity
in the named tree and take the authoritative counted answers and outcomes from Yard. A retry
after uncertain delivery may produce an exceptional duplicate notification: make a fresh Yard read,
check what work is already done, and do not repeat completed work because another ping arrived.

Interruption or session end disarms automatic continuation. A later genuine user prompt can rearm
monitoring; an adapter-generated notification cannot. Normal turn completion leaves monitoring armed.

### Plan steps

The adapter mirrors successful `update_plan` calls into your working stage, the one your briefing
names: the stage of your active assigned tasks, else your own active stage, else your session's
main agent's active stage. Open your active stage before using `update_plan` where you have none
of these. It maps pending steps to open tasks, in_progress to active, and completed to done.
It identifies steps by exact text and duplicate occurrence: reordering retains their identities;
renaming creates a new task and drops the old unfinished task. Removed completed tasks stay done.
Do not duplicate these tasks in explicit writes.

When Codex does not offer `update_plan`, write Yard task blocks yourself. For a fix, run
`loft yard task TASK-ID --type fix` with your caller arguments, which changes that field alone,
or read the mirrored task and write its whole block with `type: fix`; later mirrors retain that
classification.
Unbound steps need a working stage: none is mirrored while your active assigned tasks lie in more
than one stage. A step mirrored into a stage you do not own is assigned to you. Keep stages,
notes, decisions and Loft reports yourself.

An identified end or interruption returns your still-active assignments to open, retaining their
assignee and execution history; it never implies completion. A subagent's stop, an interruption
and the session's end each count. The main agent's `Stop` at the end of an uninterrupted turn
does not, and leaves them active. A new start permits progress again; late native updates from an
ended worker are ignored. Ambiguous actor identity changes no task. A new Codex session does not
continue an earlier one: it needs an explicit assignment or stage handoff.
Startup context lists your assigned task IDs and original stages separately from your own stage;
read Yard Log for any assignments omitted from that bounded context.

### Usage and reporting limits

Read [`references/usage.md`](references/usage.md) when the person asks what the token counts Yard
shows for a Codex session measure, or why they are missing or partial, or what native activity Yard
records.
