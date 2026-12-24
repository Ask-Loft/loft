### Read, then write on what you read

- Pass a write's JSON batch on standard input, or name a file in place of `-`. Add `--send` to open
  a submission of its questions, approvals and plans.
- Give `--based-on` the revision of your last read with `--mark-read`. A write is refused only where
  a block it writes again changed after that revision, by your own write included, so read again
  before you write such a block again.
- On a stale refusal, read again with `--mark-read` and rebuild the write from what Yard Log now
  says. `--since REVISION` returns only what changed after that revision, and `--reports` a Loft
  report in full where you need it.
- Run the commands in your own directory. `--tree DIR` names another worktree in its place. Add
  `--branch BRANCH`, the branch that worktree is to be on, and the command is refused where it is on
  another; for `published` alone, `--branch` is the branch merged. A read also says whether git
  ignores `.yard/`; where it does, leave `.yard/` out of commits.
- `loft` writes under `.yard/` and in the Yard home. Where the client's sandbox or permissions stop
  it, tell the person what it needs; never work around them.
