---
kind: added
---
`loft check` warns of a monitoring binding in `spec/berth.yaml` that does not apply, and so reads no events.

`V2-015` to `V2-019` report a Quality Attribute that takes no binding, a name that the file does not
declare, a reading or a unit that does not fit the target, and bindings of one Quality Attribute that
do not go together. `V2-020` reports a listed value such as `5XX` that looks like a pattern and is
none. Each finding stands at its line of the file and names the binding and the field at fault. None
refuses a publish.
