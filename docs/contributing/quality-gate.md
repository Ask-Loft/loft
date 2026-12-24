# The quality gate

`cargo gate` runs on a developer's machine what CI runs, so that a commit is checked before it
is pushed. [Workflow](../../AGENTS.md#workflow) asks for it before every commit of code. This
page lists its steps, when CI runs, what to install for the steps and the gate's options.

## The steps

From the top directory and in CI's order, the gate runs the commands of CI's `rust`,
`architecture`, `page` and `plugin` jobs that run for a pull request:

```sh
cargo fmt --all -- --check
cargo run -q -p plant-branch-rules
cargo clippy --workspace --all-targets -- -D warnings
cargo run -q -p plant-unused-exports
scripts/deslop.sh
scripts/shear.sh
cargo nextest run --workspace
cargo nextest run --workspace --profile unused-exports-contract --run-ignored only
cargo doc --workspace --no-deps --document-private-items
python3 -m unittest discover -s scripts/agent-review
cargo run -q -p loft-cli -- fmt --check
cargo run -q -p loft-cli -- check --fail-on warning
cargo run -q -p loft-cli -- reconcile --fail-on warning
```

It then runs the page's tests and type check and the plugin's validation and tests. It runs every
step, then names each one that failed. `crates/plant-quality-gate/tests/ci/` keeps its steps
equal to `.github/workflows/ci.yml`, so a step added to CI joins the gate in the same change.
The docs build fails on a doc link that does not resolve or that a public item makes to a private
one: the workspace's lints in `Cargo.toml` deny each lint rustdoc warns on by default. nextest
runs no doctests, and the crates have none. A doctest added later brings
`cargo test --workspace --doc` into CI and the gate with it.

The branch check, `plant-branch-rules`, reads the commits the branch adds since its merge base
with `develop`. Where there is no local `develop` it reads against `origin/develop`; in CI it
reads against the pull request's base, and `--base` names another. It checks each branch that
the history merges on its own, so a pull request that brings in many branches is read as those
branches.

## When CI runs

CI checks each change once, on its pull request into `main`, `develop` or a minor line. It runs:

- for a pull request into `main`, into `develop` or into a
  [minor line](releasing.md#a-minor-line-beside-develop) `develop-X.Y`, when it is opened, reopened
  or pushed to;
- for a push to `main`, to `develop` or to a minor line;
- for every tag;
- when a person starts it by hand.

A push to any other branch starts no run of its own: with an open pull request into one of those
branches, the pull request's run checks it, and without one nothing does. A pull request into any
other branch, such as one stacked on another pull request's branch, starts no run either: its
change is checked once it reaches a pull request into `develop`, `main` or a minor line.

Once the pull request below a stacked one merges, GitHub moves the stacked one onto `develop` only
when the merged branch is deleted, which this repository does not do by itself; while that branch
is kept, change the stacked pull request's base to `develop` by hand. Either move is an edit of the
pull request, which starts no run, and leaves its branch behind `develop`, which a pull request
has to be up to date with to merge. Merge `develop` into the branch and push: that brings it up to
date and starts the run, with the branch check.

GitHub also starts no run for a pull request that conflicts with its base. To run CI on a branch
that gets no run, start it by hand:

```sh
gh workflow run ci.yml --ref <branch>
```

For a branch in your fork, start it there, with `-R <owner>/<fork>` added and Actions enabled in the
fork. A run started by hand leaves out the branch check, which needs a pull request's base. On `main`
alone, CI also verifies the published specification and packages the crates. Those steps are not
the gate's.

## What to install

The gate installs nothing. A missing tool fails its step with the command that installs it:

- the test runner: `cargo install cargo-nextest --locked`;
- the architecture checks: `scripts/deslop.sh install` and `scripts/shear.sh install`;
- the page's packages: `npm ci` in `crates/loft-cli/yard-page-tests`;
- `rust-analyzer`, for the unused-exports check: `rustup component add rust-analyzer`;
- Python 3 and Claude Code, for the agent review's tests and the plugin's steps.

## Options

- `--dry-run` prints the steps and runs none.
- `--focused` runs only the steps and tests that the branch's changes since its merge base with
  `develop` reach, and says why it skips each step it skips. `--base <branch>` names another
  base, which the branch check also takes.
- `--group in-process` narrows the test step to the tests that start no process: those of
  `loftspec`, `yardlog` and `loft-common`. `--group process` narrows it to the rest. The other
  steps run as before, and either group combines with `--focused`.

For the in-process tests alone, in seconds, run `cargo nextest run --profile in-process`. For
one test, run `cargo nextest run -p <crate> <test-name>`.

Only one gate's test step runs on a machine at a time. A second gate waits for the first one's
tests to end, and names the directory the first gate runs in.

## macOS

List the terminal or app you run the tests from under System Settings → Privacy & Security →
Developer Tools. Otherwise macOS assesses each new executable the first time it launches, which
takes about a second for `loft`. nextest launches every test in a fresh process, so without this
setting the suite spends more than twice the processor time it needs.
