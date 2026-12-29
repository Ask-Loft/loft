---
kind: fixed
---
A merge the forge reports is recorded at whichever station the Assembly stands, once the person approved a ship request.

Where the person sent an Assembly back from Ship and then merged its pull request, `loft yard
assembly pr --state merged` no longer refuses the merge: it records it with the station it found
the Assembly at, ends that cycle as merged and ships the Assembly. A merge of an Assembly whose ship
request was never approved is still refused, naming the gate ship approved.
