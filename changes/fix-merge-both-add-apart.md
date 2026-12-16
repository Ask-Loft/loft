---
kind: fixed
---
A merge now writes a conflict where both sides add one tag right after different tags, instead of silently keeping ours' order.

Where both sides add the same value to a list in authored order, such as a node's tags, and each
puts it right after a different value, the merge driver writes one conflict over the whole list
holding each side's list, as for a value both sides move apart; the list keeps ours' order. A value
both sides add right after the same value merges with no conflict, the same whichever side is ours.
