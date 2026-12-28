---
kind: added
---
A specification can say in `spec/berth.yaml` which events a running system sends and how each monitored Quality Attribute is read from them.

The file lists the systems that send events, the kinds of event they send and the monitoring
bindings. Every command that reads `spec/` holds it to its shape, names and units, each lock pins
it, and `loft merge-driver` takes the one side that changed it and refuses where both did. What a
binding names is not looked up. The `loft-spec` skill describes the file. An older `loft` refuses a
tree that holds it.
