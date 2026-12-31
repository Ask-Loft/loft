---
kind: breaking
---
`loftspec`'s linter takes a document and the monitoring declaration beside it, as one `lint::Version`.

`lint::lint` and `check::lint_against` take it in place of a document and its sites. A
`lint::Finding` gains `site`, for one that stands at a line of `spec/berth.yaml`, and `RuleId` gains
`V2015` to `V2020`. `check::check`, `check::check_against` and `check::linted` take what they took.

Migration: pass `Version { document, sites, monitoring }`, with `monitoring` as
`codec::read_declaration_sited` reads `spec/berth.yaml`, or `None` for a tree without the file. Read
where a finding stands with `Finding::place`.
