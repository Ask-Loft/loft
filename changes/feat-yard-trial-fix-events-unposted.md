---
kind: fixed
---
Yard says when a Claude Code session's events are not recorded: how many, how many model requests among them, since when and why.

Events that waited for long, or were lost as the session ended, went unsaid, so its tokens read as
complete. After a minute of failed tries, a notice in the session tells of them, the Yard page
shows them above the Yard Log, and `loft yard doctor --session` reports them. A session that goes
on in a new process counts what the last one lost.
