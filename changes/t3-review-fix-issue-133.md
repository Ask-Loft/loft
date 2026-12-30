---
kind: fixed
---
An Assembly whose agent closed its Yard Log before the merge now ships when the merge is recorded,
where `.yard/` is ignored too.

`loft yard assembly pr --state merged` takes the record of the merge into Yard Log the agent
closed while the Assembly awaited its merge, and keeps the agent's close. It refuses `open` and
`closed` there, and any record into Yard Log closed before ship approval but the merge of a pull
request recorded as open. The briefing tells the agent to record the merge, and the `yard` skill to
leave an Assembly's Yard Log open for it.
