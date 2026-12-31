---
kind: added
---
`loftspec` says which readings a target's aggregation takes and which of its units agree with them.

`ReadingName::taken_by` gives the readings of an aggregation in a band, and `Unit::target_units` the
units of a target that agree with a measure. `Reading::agrees_with` and `Unit::agrees_with` judge one
unit. `codec::read_declaration_sited` reads `spec/berth.yaml` with the place of each part of its
bindings, which the linter takes, and `SitedDeclaration::declaration` gives what it holds.
