---
kind: added
---
`loft yard assembly start` starts an Assembly on a branch, and Claude Code starts one with `/loft:assembly`.

The start opens the branch's Yard Log as the Assembly's, on the line `greenfield`, with a stage for
each of Intent, Specify, Build, QA and Ship and Intent active, and gives the Assembly's key, its
short form and the page's address. The yard protocol is 6; the Loft plugin offers the tool
`yard_assembly` only where `loft` speaks it, and shows the page on the started Assembly.
