---
kind: fixed
---
An Assembly whose agent closed its Yard Log before the merge now ships when the merge is recorded,
where `.yard/` is ignored too.

`loft yard assembly pr --state merged` takes the record of the merge into Yard Log the agent
closed while the Assembly awaited its merge, and keeps the agent's close. A pull request recorded
as `open` or `closed` there is refused, saying that closed Yard Log takes only the record of the
merge. The `yard` skill now tells the agent to leave an Assembly's Yard Log open for that record
to close.
