---
kind: fixed
---
An Assembly whose agent closed its Yard Log before the merge now ships when the merge is recorded,
where `.yard/` is ignored too.

`loft yard assembly pr --state merged` takes the record of the merge into Yard Log the agent
closed while the Assembly awaited its merge, and keeps the agent's close; `open` and `closed`
records there are refused, as is any record into Yard Log closed before ship approval. The
briefing of such Yard Log tells the agent to record the merge, and the `yard` skill tells it to
leave an Assembly's Yard Log open for that record to close.
