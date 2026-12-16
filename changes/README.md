# Change files

Each change its readers will notice gets a change file here, written on the branch that makes it.
Only a release writes `CHANGELOG.md`: it gathers the files of this directory into its entry there
with `scripts/changelog.sh X.Y.Z`, and removes them. The branch check fails a commit that adds a
version heading other than the version `loft` has at it; any other edit of `CHANGELOG.md` outside
a release is for the review to catch. What this directory holds is what no release has carried
yet.

Name the file after the branch, such as `changes/fix-pull-token.md`, and write one file for each
unrelated change the branch makes.

```markdown
---
kind: security
---
A save's journal can no longer make `loft` write outside `spec/`.

The next command to open a tree checks a committed journal whole before any file moves, and
refuses one that names a path outside `spec/`, the lock, the trace or an importer's sidecar.
```

- **`kind`** is one of `breaking`, `security`, `added`, `changed` and `fixed`; the release's
  entry gives one heading to each, in that order.
  - `breaking`: an existing use stops working, and its readers must change something.
  - `security`: a repository, a remote or an input can no longer make `loft` act against the
    person who runs it.
  - `added`: a new command, option, field or capability.
  - `changed`: different behavior of what existed, including a new version of a schema.
  - `fixed`: what was wrong now works.
- **The lead** is one sentence of at most 160 characters: what changed, and for whom. The entry
  shows it in bold.
- **At most one paragraph** of at most 80 words follows it, or none. The exact behavior belongs to
  `spec/`, not here.
- **A breaking change** ends with a migration note of at most 80 words that opens `Migration:` and
  says what its readers change.

A guard of the gate, `crates/loft-cli/tests/guards/change_files.rs`, holds every file here to
these rules, and the American-English guard reads them as any other text.
