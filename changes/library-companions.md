---
kind: breaking
---
`loftspec` takes the texts of `spec/lint.yaml` and `spec/berth.yaml` together, as one `Companions`, wherever it took the lint configuration alone.

They are `hash::state_view`, `hash::state_root`, `render::render_tree`, `check::linted`,
`ReadTree::of_document` and `diff::Version`. `of_document` now refuses a lint configuration that does
not read, as reading its tree does. `paths::Role` and `diff::Part` each gain a value for the
monitoring declaration. The command line is unchanged.

Migration: pass `Companions { lint, monitoring: None }` where a document has no monitoring
declaration. In place of `codec::lint_configuration(&files)`, call `codec::companions(&files)` and
take its `lint`.
