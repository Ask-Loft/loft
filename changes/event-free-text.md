---
kind: added
---
An event kind in `spec/berth.yaml` can say with `text: true` that each of its events may carry one free text, such as a request that came by email.

Leave the field out where the events carry none: any other value is an error. An event kind that
holds it has no dimension named `text`. No monitoring binding reads a free text or chooses events
by it, so whatever a reading needs stays a dimension or a measure. `EventKind` of
`loftspec::base::monitoring` gives the field as `free_text`.
