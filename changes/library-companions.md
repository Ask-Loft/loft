---
kind: breaking
---
`loftspec` takes `spec/lint.yaml` and `spec/berth.yaml` together, as one `Companions`, wherever it took the lint configuration alone.

It takes their texts in `hash::state_view`, `hash::state_root`, `render::render_tree`,
`ReadTree::of_document` and `diff::Version`, and their bytes in `check::linted`. `of_document` now
refuses a lint configuration that does not read, as reading its tree does. `paths::Role`,
`diff::Part` and `canonical::Domain` each gain a value for the monitoring declaration. The command
line is unchanged.

Migration: call `codec::companions(&files)` in place of `codec::lint_configuration(&files)`, and
pass on all it gives: without the declaration, the state root of a tree that holds one is not its
lock's. Pass `check::linted` the bytes of both files as one `Companions` in place of the lint
configuration alone. `Companions { lint, monitoring: None }` is only for a document held in memory
with no declaration.
