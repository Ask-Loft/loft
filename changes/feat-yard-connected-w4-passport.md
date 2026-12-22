---
kind: added
---
In connected mode, Yard Server also takes Yard Log's passport: its branch, base, title, opening and close times, a wave's parent and the Yard Logs merged in.

A write that changes the passport, as the writes that open and close Yard Log do, puts a version of it into the outbox as `record: root`, in the same batch format, beside the versions of blocks. The rest of the root, with the person's answers and the submissions, stays on the machine. A Yard Server that does not know the record yet takes it `later`.
