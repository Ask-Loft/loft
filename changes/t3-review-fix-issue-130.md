---
kind: fixed
---
An Assembly merged without a recorded pull request no longer keeps its Ship cycle open, and one
whose Yard Log was closed before the merge reads as shipped.

Once the base branch holds an Assembly's Yard Log, a `loft yard` command or a read of the Yard
page, from the Assembly's branch or its base, records the merge: the commit that brought Yard Log
in, at its commit time, or for a fast-forward the checked-out commit at the last change. It ends
the Ship cycle there and closes Yard Log. `loft-yard-read/6` gives that merge the `source` `base`.
