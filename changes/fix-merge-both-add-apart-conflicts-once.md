---
kind: fixed
---
A merge writes each conflict record once, even where an input already holds it.

A conflict the merge writes again beside the same conflict an input carries, such as merging a
conflicted file a second time, and identical conflicts one input holds twice, now leave one record.
The labels file's conflict over its bindings is held to the same rule.
