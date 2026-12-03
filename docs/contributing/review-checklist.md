# Review checklist

What a reviewer of a change to this repository checks, and how it reports. Both reviewers that
[`review.md`](review.md) runs are told to read this file first, since Claude Code's
`/code-review` has angles of its own and opens no file of the repository unless told; anyone else
reviewing a pull request, a branch or a local diff reaches it through
[`AGENTS.md`](../../AGENTS.md#review).

Each item names what to look for; the rule, its exceptions and its procedure stay with the section
of `AGENTS.md` it links. Read that section before you report against it.

## Reviews are read-only

A reviewer reads and reports. It makes no edit, commit or push, runs no build or test, no
`loft fmt`, `loft publish` or `loft reconcile --accept`, writes nothing to Yard Log and creates no
worktree. A gate not run or a check not made is a finding, not something to go and run.

## Define the target

- What is reviewed: a pull request, a branch, a commit range or a local diff, and against which
  base (`develop` unless stated).
- Read the list of changed files first (`git diff --stat`), then the patch by area: `spec/`,
  `loft.trace.yaml` and `changes/`; each crate under `crates/`; the Yard page and its tests;
  `plugins/` and the skill sources; `schemas/` and `testdata/`; `scripts/`, `.github/` and
  `docs/`.
- Read the guidance of each area touched: the section of `AGENTS.md` that owns it, and the skill
  references it names.

## Inspect in this order

1. **The specification first.** Behavior the change adds or changes without `spec/` stating it,
   or the commit of the specification coming after the code; a node given a key or a label by
   hand instead of by `loft fmt` and `loft publish`; a decision `accepted` while its choice is
   still open, or `proposed` once it is made; `loft fmt --check` or
   `loft check --fail-on warning` that would not be clean
   ([Normative contract](../../AGENTS.md#normative-contract)). A shared rule changed without an
   entry in `testdata/v1/divergences.json`
   ([Agreement with v1](../../AGENTS.md#agreement-with-v1)).
2. **Correctness.** Wrong results; an exit code other than 0, 1 and 2 as
   [Commands and their output](../../AGENTS.md#commands-and-their-output) assigns them, or a JSON
   document not built through `crates/loft-cli/src/json.rs` or not matching its schema; an
   output change without a new schema version; a file of the Format written other than through
   the journaled save ([Repository layout](../../AGENTS.md#repository-layout)); a race between
   two writers of Yard Log or the tree. And the question of silent acceptance below.
3. **Boundaries.** A model crate that performs I/O, a model that depends on the other model or on
   a store, a store that depends on the other store, or any crate that depends on a crate of the
   private server ([Repository layout](../../AGENTS.md#repository-layout)); a test that reaches a
   real external system other than through a contract suite, a request that bypasses the network
   client, or a new external system without its Component, port and simulator
   ([Software Plant](../../AGENTS.md#software-plant)); anything confidential in a file, a commit
   message, a comment or a test name ([Public hygiene](../../AGENTS.md#public-hygiene)); a golden
   vector, or a file under `testdata/v1/` written by a v1 implementation, changed to make a
   failure disappear.
4. **Gates and shape.** A gate of the [Workflow](../../AGENTS.md#workflow) list that the paths
   touched call for and that the author does not report as run; a lint suppressed, a threshold
   in `clippy.toml` raised, a source file over 500 lines, a directory over 15 entries, or a
   `deslop-please` finding put on an allow list or moved out of sight instead of fixed at its
   cause; code compressed or moved only to pass a limit. A new command without its Feature and
   tags, its entry in `crates/loft-cli/tests/common/commands.rs` or its schema.
5. **Tests and trace.** A behavior without a test, or a test that would still pass without the
   change; a label in a test name; a test file not declared in its group's `mod.rs`; a
   simulator scenario without its contract case. A test added, renamed or removed without its
   link in `loft.trace.yaml`, a link accepted before the test was read against its criterion, or
   a changed test whose link was not accepted in the same commit
   ([Workflow](../../AGENTS.md#workflow)).
6. **Duplication.** Logic, a test, a fixture or a contract copied instead of reused, or the diff
   repeating itself; a cleanup that says "no other users" without a search of the whole tree
   behind it.
7. **Docs and names.** Guidance in `AGENTS.md`, `docs/` or a skill reference left stale by the
   change; a British spelling; a change its readers will notice without a change file under
   `changes/`, or `CHANGELOG.md` edited on a branch ([Workflow](../../AGENTS.md#workflow)); a
   package under `plugins/` edited by hand, or a manifest version that disagrees with `loft`'s
   ([The agent skill](../../AGENTS.md#the-agent-skill)); a typed ID replaced by a plain string.
8. **Rules learned from review**, below.

### Silent acceptance

For each check the change adds or relies on that refuses input (a parser, a validator, a guard, a
merge rule), ask which input it would let through without a word: another valid spelling of the
same thing, an empty or missing value, a duplicate, a value from a newer version, a path that
leaves the tree. Such an input is a finding, and so is a refusal with no test.

The fix belongs to the kind of input, not the example: a check that let one form through is
fail-open, so it is made to refuse by default (parse fail-closed) rather than taught that one
form.

### Rules learned from review

Entries are added as [review.md](review.md#review-comments-that-state-a-general-rule) describes:
each links the guidance that owns its rule and says what breaking it costs.

None yet.

## Each finding

- Point at the exact changed lines.
- Name the concrete failure: the input or state, and what goes wrong. "Differs from how I would
  write it" is not a finding.
- Say what is missing when that is the gap: a test, a trace link, a gate run, a change file.

## Report

- Findings first, ordered by severity; a short summary of the change after, if any.
- No findings: say so explicitly, and name the residual risks and the checks a read-only review
  could not make.
- Post comments on a pull request only when the person asked for that; then inline, short, and
  with enough context for the author to act.
