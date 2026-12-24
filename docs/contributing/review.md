# Agent review before a human

How a change passes the agent review that [Review](../../AGENTS.md#review) asks for before a
person is asked to review it: the sequence, the reviewers, how they are run and how a round is
recorded. What a reviewer looks for is [`review-checklist.md`](review-checklist.md).

## When

At the end of each branch, and of each wave of a larger one, before its author asks a person to
review or merge it; and again on the fix commits, when the fixes go beyond mechanical ones (step 8).

## The sequence

1. **Self-review and gates.** Read the diff line by line and fix what you find. Ask the question
   of [silent acceptance](review-checklist.md#silent-acceptance) of each check the change adds or
   relies on, and try the inputs it names. Run the gates the [Workflow](../../AGENTS.md#workflow)
   calls for on the paths the change touches, and note each as run, with its result, or not run,
   with the reason.
2. **`/simplify`** in the author's session. It applies its cleanups; commit them.
3. **Two reviews in parallel on that commit**, Claude Code's `/code-review` in a fresh `claude -p`
   session and Codex in a fresh `codex exec` run, both started by
   [`scripts/agent-review/review.py`](../../scripts/agent-review/review.py) (below).
4. **Merge** the two reviews into one list: duplicates removed, each finding tagged with its
   source (`C` for Claude, `X` for Codex, `C+X` for both), disagreements between the reviewers
   flagged.
5. **Verify each finding.** A finding about behavior gets a focused test that reproduces it,
   failing first, run alone as the [Workflow](../../AGENTS.md#workflow)'s focused loop runs one.
   A finding no test can show (docs, naming, duplication, shape) gets evidence from reading: the
   file and line, or a search of the whole tree. Each finding ends confirmed, refuted with a
   reason, or not testable with its evidence.
6. **The person sees the verified list and picks** which findings to act on. Unlike the wave
   review of the `yard` skill, which fixes the confirmed findings at once, every finding here
   waits for that choice.
7. **Fix.** A reproduction test becomes the regression test, and its trace link is added; the
   tests written for declined findings are deleted. A check that let an input through is fixed
   for the whole kind of input, as [silent acceptance](review-checklist.md#silent-acceptance)
   says.
8. **Re-review only the fix commits**, and only when the fixes go beyond mechanical ones, with the
   same two runs, against the commit last reviewed (`--base <commit>`). After two rounds on one
   change, one more form of an input kind a check already covers gets a test of its own only
   where a real input could take that form; an exotic form the check refuses goes into the pull
   request as a residual risk, and one it lets through goes back to step 7. The person decides
   whether another round runs.
9. **Record the round** (below).

If a reviewer cannot run, say so in the pull request instead of quietly dropping it.

## The reviewers

The constants at the top of [`reviewers.py`](../../scripts/agent-review/reviewers.py) pin both
models and the effort, the floor for both reviewers and `/code-review`'s level; `--dry-run` prints
them. A person may ask for more effort on a run (`--effort`), never less. The models are this
repository's choice, not whatever a command line calls newest: a newer one takes over only once a
person decides it does, by changing those constants. Codex runs with `--ignore-user-config`, so
no personal configuration reaches it.

The [prompt](../../scripts/agent-review/prompt.md) points both at the checklist and names the
exact diff command. The author adds, in a file passed with `--context`, what they cannot infer:

- the gates already run and their results, so that no reviewer tries to build;
- the Feature, Requirement or decision the change serves, and what `spec/` changes;
- constraints the diff does not show, such as a schema version already released, a golden vector
  that must not move, or a file only a v1 implementation writes.

Never put a credential, a token or the contents of an `.env` file into a prompt.

## Running them

From the worktree whose branch is reviewed, clean and at the commit to review, with its base
present locally (the reviewers read the worktree's files, and can neither fetch nor check out):

```sh
scripts/agent-review/review.py --context <file> --out <directory outside the tree> \
  [--base develop] [--stage <Yard stage>] [--host claude-code|codex] [--session <id>]
```

Both reviewers run at once, told the diff of the two commits, and each review is saved under
`--out`, with the raw output of its run, under names of its own invocation. A run counts as a
review only when its output shows the reviewer ran exactly that diff with success, and when the
tree, checked again as the run ends, is where it began: the same branch, the same commit and
nothing uncommitted. The check sees the tree at the two ends of the run only, so leave the
worktree alone while the reviewers read it; a change made and undone in between goes unseen. A
failed run's text is kept as `-failed.md`, and the script exits 1 naming the reason. `--only`
runs one alone; `--dry-run` prints the commands and the prompt.

- The Claude reviewer runs under `--permission-mode dontAsk`, with the tools `CLAUDE_TOOLS` names
  in `reviewers.py`, no MCP server, project settings alone and
  [`reviewer-settings.json`](../../scripts/agent-review/reviewer-settings.json), whose deny list
  removes the edit and web tools even where the tool list names them. `dontAsk` refuses
  every command the allow list does not hold, so the prompt names the diff command exactly: a
  reviewer that composes its own refuses itself and reviews nothing. The list prevents accidents;
  it is not a sandbox. Keep it to a few reading commands rather than adding more and chasing
  their options.
- The Codex reviewer runs in Codex's `read-only` sandbox, with apps, the browser and computer use
  turned off. Do not use `codex review`: it takes neither a sandbox nor a prompt with a base.

**Check the setup** once on each machine, and after each upgrade of Claude Code or Codex, with
`scripts/agent-review/review.py --probe --out <directory outside the tree>`. It fails unless
`dontAsk` refuses a write the Claude reviewer tries, that session can call no more than it should
and has `/code-review`, Codex's read-only sandbox refuses a write and allows a read, and the
Codex reviewer answers.

## Recording a round

**In Yard Log.** Name the author's stage with `--stage` wherever the branch has an open Yard Log:
the reviewers write nothing to it, so without `--stage` neither the round nor its tokens are
recorded, as the script warns before it runs. With it, the script records each run as a task of that
stage, written as the author's session, which `--host` and `--session` name. They default to the
host the script runs under and its session; when both hosts' variables are set, as in one host
started from the other, name the host. The stage must be the author's own, since a task assigned to
a reviewer is written by its stage's owner alone; a session that continues the owner's, as after
`/clear`, owns it too, as loft's briefing of the author says. The task has the type `review`, which
names no spec node, so that Build of an Assembly takes it. A `loft` that knows no such type,
3.0.0-alpha.3 or older, is given the task without it, and refuses it at Build of an Assembly: run
the round there with a newer `loft`. The script refuses before any run a stage that is missing or
someone else's, an empty `--stage`, and `--stage` beside `--probe` or `--dry-run`, which record
nothing. It exits 1 when Yard Log does not take a task, `loft yard usage` does not count a run's
tokens, or the output that names those tokens names no session to count them for. It names each
record it could not make, as where `loft` cannot be started, and keeps the review all the same. A
run that ends with another branch checked out, or a tree git cannot read, writes nothing, so its
task stays as last written, `active`, or `open` where Codex's thread was not known by then: write it
`open` by hand with the reason. Each task's detail gives its run's tokens, and a failure's reason
names no directory of the machine. The reviewers run without the Loft plugin, so no hook sees their
tokens. Each task is assigned to its reviewer's session: Claude's from the start, Codex's once its
output names its thread, until when the task is `open`, since an active task with no assignee is the
author's own work. Once a run's end is recorded, the script counts the run's requests, one per
model, toward the stage with `loft yard usage`, which also shows the run as the reviewer session's
turn, from its start to its end. A failed run's tokens are counted too. A `loft` without that
command leaves the tokens in the task's detail alone and says so.

The author keeps the round's findings in the stage's note of issues, whose table gives how each
was found (`Src`), its verdict and evidence, and its fix:

| # | Src | Finding | Verdict | Evidence | Fix |
| --- | --- | --- | --- | --- | --- |
| 1 | C+X | `path/to/file.rs:120`: an empty key is accepted as the root | Confirmed | `refuses_an_empty_key` fails before the fix | Picked; fixed in `abc1234` |

This repository's git ignores `.yard/`, so that record stays on the machine.

**In the pull request.** The [template](../../.github/pull_request_template.md) has the Agent
review table: one row each for `/simplify`, Claude's `/code-review` and Codex, with the model, the
effort, the commit reviewed and the result, and below it the findings refuted or declined, with
the reason, for the person reviewing to settle. A branch merged into `develop` without a pull
request carries the same table in the body of its merge commit.

## Residual risks of the runner

What the runner does not catch, by choice, so that nobody counts on it:

- A change made in the worktree and undone before a run ends: the tree is checked at the run's
  two ends only.
- Files git hides from `git status --untracked-files=all`, by an exclude file or by
  `assume-unchanged` or `skip-worktree`: the reviewers read them while the check does not see
  them.
- A checkout in the moment between the tree's last check and the write of the run's end.
- Two runs of one commit with different `--out` drawing the same 48-bit suffix, and so one task.

## Review comments that state a general rule

When a review comment, from either reviewer or a person, states a rule that holds for code in
general and not only for its line, the author records it in the same pull request as the fix:

- the rule goes into the guidance that owns its topic (`AGENTS.md`, a skill reference, a crate's
  documentation), unless it is already there;
- one entry under [Rules learned from review](review-checklist.md#rules-learned-from-review)
  links to it, with what breaking it costs;
- the review thread gets a link to the rule.

A comment about one line, or about taste, is not a rule; when unclear, ask in the thread.
