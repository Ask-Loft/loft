---
kind: breaking
---
`loftspec`'s review packer takes the texts of `spec/lint.yaml` and `spec/berth.yaml`, and names each that differs from the base's.

`review::Version` has a new field, `companions`, and `review::Page` a new field, `files`. The
comparison is `diff::file_changes`, for any two `Companions`.

Migration: fill `companions` with what `ReadTree::companions()` gives for a tree, or with
`Companions::default()` for a document held in memory with neither file, and `files` wherever you
make a `Page` of your own.
