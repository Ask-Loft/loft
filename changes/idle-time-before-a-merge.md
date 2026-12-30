---
kind: fixed
---
An Assembly's idle time before its merge counts as paused, though an agent was heard again before
the merge was recorded.

Yard Client now keeps, in `unheard.json` of its home directory, each stretch of a minute or more for
which a session went unheard, so that the record of a merge reads who was heard by then. An
interruption starts no earlier than the person's last answer, so time that waited on the person no
longer counts as paused. A session heard again on a closed Yard Log no longer writes to it.
