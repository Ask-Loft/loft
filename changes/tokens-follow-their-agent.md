---
kind: fixed
---
A request made where no Yard Log is open now counts in the Yard Log that kept its agent's last event, and each subagent's tokens show apart.

Requests made before a session's first kept event are counted apart under `before` in that Yard
Log's totals and shown beneath the table, outside every sum. The Loft mod gives each event an id,
so a reposted batch counts once, and counts the model requests it drops, which the page shows as
not counted. The tokens view and an Assembly's costs give each subagent its own row, by its id and
type.
