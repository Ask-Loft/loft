# Agent review before a human

A change is reviewed by two agents before a person is asked to review it. This file is the how:
the sequence, the two reviewers and their models, what they are given, how each round is
recorded, and the commands. What a reviewer looks for is in
[`review-checklist.md`](review-checklist.md). The two rules behind both are in
[`AGENTS.md`](../../AGENTS.md#review): review before a human is asked, and reviews are read-only.

## When

At the end of each branch, and of each wave of a larger one, before its author asks a person to
review or merge it; and again on the fix commits, when the fixes go beyond mechanical ones (step 8).

## The sequence

1. **Self-review and gates.** Read the diff line by line and fix what you find. Ask the question
   of [silent acceptance](review-checklist.md#silent-acceptance) of each check the change adds or
   relies on that refuses input, and try the inputs it names. Run the gates the
   [Workflow](../../AGENTS.md#workflow) calls for on the paths the change touches, and note each
   as run, with its result, or not run, with the reason.
2. **`/simplify`** in the author's session. It applies its cleanups; commit them.
3. **Two reviews in parallel on that commit**: Claude Code's `/code-review` in a fresh
   `claude -p` session and Codex in a fresh `codex exec` run, both started by
   [`scripts/agent-review/review.py`](../../scripts/agent-review/review.py). Both are read-only:
   they report and change nothing, and run no build or test.
4. **Merge** the two reviews into one list: duplicates removed, each finding tagged with its
   source (`C` for Claude, `X` for Codex, `C+X` for both), disagreements between the reviewers
   flagged.
5. **Verify each finding.** A finding about behavior gets a focused test that reproduces it, run
   alone (`cargo nextest run -p <crate> -E 'test(/…/)'`, or the page's own suite), failing
   first. A finding no test can show (docs, naming, duplication, shape) gets evidence from
   reading: the file and line, or a search of the whole tree. Each finding ends confirmed,
   refuted with a reason, or not testable with its evidence. The findings and their verdicts go
   into the review stage's note of issues in Yard Log (below).
6. **The person sees the verified list and picks** which findings to act on.
7. **Fix.** A reproduction test becomes the regression test, and its trace link is added; the
   tests written for declined findings are deleted. Fix the kind of input, not the example: an
   input a check let through shows the check is fail-open, so make it refuse by default rather
   than teach it that one input.
8. **Re-review only the fix commits**, and only when the fixes go beyond mechanical ones, with the
   same two runs, against the commit last reviewed (`--base <commit>`). After two rounds on one
   change, one more form of an input kind a check already covers gets a test of its own only
   where a real input could take that form; an exotic form the check refuses goes into the pull
   request as a residual risk, and one it lets through goes back to step 7. Findings of other
   kinds are fixed as usual. The person decides whether another round runs.
9. **Record the round** in the pull request (below).

If a reviewer cannot run, say so in the pull request instead of quietly dropping it.

## Models and effort

Claude `claude-opus-5-5` and Codex `gpt-6.2-astra`, both at `high` effort, which is also the
floor: a person may ask for a higher effort on a run, never a lower one. The models are this
repository's choice, not whatever a command line calls newest; a newer model takes over only once
a person decides it does, by changing the constants at the top of `review.py`, the one place
that pins them. The effort is set on every call, since a machine's default may be anything, and
Codex runs with `--ignore-user-config` so that no personal configuration reaches it. Claude's
result names the models that ran, and the script records them; Codex prints no model, so its
task records the model asked for.

## What the reviewers are given

[`scripts/agent-review/prompt.md`](../../scripts/agent-review/prompt.md) is the prompt both
receive: that the review is read-only, the checklist to read first, the exact diff command, the
questions of duplication and silent acceptance, and the shape of the report. The author adds
what the reviewers cannot infer in a context file passed with `--context`:

- the gates already run and their results, so that no reviewer tries to build;
- the Feature, Requirement or decision the change serves, and what `spec/` changes;
- constraints the diff does not show, such as a schema version already released, a golden vector
  that must not move, or a file only a v1 implementation writes.

Never put a credential, a token or the contents of an `.env` file into a prompt. Sending a
diff of this public repository to both reviewers' providers is approved.

## Running the reviewers

From the root of the worktree whose branch is reviewed, with the branch and its base present
locally (the reviewers can neither fetch nor check out):

```sh
scripts/agent-review/review.py --context <file> --out <directory outside the tree> \
  [--branch <branch>] [--base develop] [--stage <Yard stage> --session <author session>]
```

- Both reviewers run at once; each review is saved under `--out` as
  `<commit>-claude.md` and `<commit>-codex.md`, beside the raw output of its run. The script
  refuses an `--out` inside the tree, and exits 1 when either review failed, naming the reason.
- `--only claude` or `--only codex` runs one alone; `--dry-run` prints both commands and the
  prompt and runs nothing.
- The Claude reviewer runs with `--permission-mode dontAsk`, the tools `Agent`, `Bash`, `Read`
  and `Skill`, no MCP server, project settings alone and
  [`reviewer-settings.json`](../../scripts/agent-review/reviewer-settings.json), which denies the
  edit and web tools and allows a short list of reading commands. `dontAsk` refuses everything
  else, so the prompt names the diff command exactly: a reviewer that composes its own refuses
  itself and reviews nothing. The list prevents accidents; it is not a sandbox. Keep it to these
  few reading commands rather than adding more and chasing their options.
- The Codex reviewer runs in Codex's `read-only` sandbox, with apps, the browser and computer use
  turned off. Do not use `codex review`: it takes neither a sandbox nor a prompt with a base.

**Check the setup** once on each machine, and after each upgrade of Claude Code or Codex:

```sh
scripts/agent-review/review.py --probe --out <directory outside the tree>
```

It passes when the Claude reviewer's session can call nothing but `Agent`, `Bash`, `Read` and
`Skill`, has no MCP server and has `/code-review`, and when the Codex reviewer's attempt to write a
file in the tree is refused.

## Recording a round

**In Yard Log.** With `--stage` and `--session` (in Claude Code the session defaults to the
author's own), the script writes each run as a task of that stage: `active` before it starts;
`done` once its review is saved, with the model, the effort, the commit, the session or thread
and the tokens in its detail; `open` with the reason when it fails. Without `loft` on the path it
records nothing and says so. The author keeps the round's findings in the stage's note of
issues, one table for the round:

| # | Src | Finding | Verdict | Evidence |
| --- | --- | --- | --- | --- |
| 1 | C+X | `path/to/file.rs:120`: an empty key is accepted as the root | Confirmed | `refuses_an_empty_key` fails before the fix |

This repository's git ignores `.yard/`, so that record stays on the machine.

**In the pull request.** The [pull request template](../../.github/pull_request_template.md) has
the Agent review table: one row each for `/simplify`, Claude's `/code-review` and Codex, with the
model, the effort, the commit reviewed and the result, and below it the findings refuted or
declined, with the reason, for the person reviewing to settle. A branch merged into `develop`
without a pull request carries the same table in the body of its merge commit.

## Review comments that state a general rule

When a review comment, from either reviewer or a person, states a rule that holds for code in
general and not only for its line, the author records it in the same pull request as the fix:

- the rule goes into the guidance that owns its topic (`AGENTS.md`, a skill reference, a crate's
  documentation), unless it is already there;
- one entry under [Rules learned from review](review-checklist.md#rules-learned-from-review)
  links to it, with what breaking it costs;
- the review thread gets a link to the rule.

A comment about one line, or about taste, is not a rule; when unclear, ask in the thread.
