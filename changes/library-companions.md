---
kind: breaking
---
`loftspec` takes the texts of `spec/lint.yaml` and `spec/berth.yaml` together, as one `Companions`, wherever it took the lint configuration alone.

They are `hash::state_view`, `hash::state_root`, `render::render_tree`, `check::linted`,
`ReadTree::of_document` and `diff::Version`. `of_document` now refuses a lint configuration that
does not read, as reading its tree does. `paths::Role`, `diff::Part` and `canonical::Domain` each
gain a value for the monitoring declaration. The command line is unchanged.

Migration: call `codec::companions(&files)` in place of `codec::lint_configuration(&files)`, and
pass on all it gives: without the declaration, the state root of a tree that holds one is not its
lock's. Give `check::linted` the bytes of the two files instead of their texts. Pass
`Companions { lint, monitoring: None }` only for a document held in memory with no declaration.
