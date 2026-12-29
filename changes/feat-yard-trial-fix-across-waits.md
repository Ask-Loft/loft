---
kind: added
---
A sub-assembly of a split names in `waitsOn` the sub-assemblies before it that it waits on, and starts only once each of them has merged.

Once a main Assembly's plan is approved, a read of the main gives each sub-assembly not yet started
in `yardLog.assembly.starts` as ready, as waiting on one at work, or as blocked by one dropped, and
the page marks it so. Every sub-assembly that waits on none reads as ready at once. The start of one
that waits is refused and writes nothing, and a `waitsOn` that names no sub-assembly before it in
the split is refused.
