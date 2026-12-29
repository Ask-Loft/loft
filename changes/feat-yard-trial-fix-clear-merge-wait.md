---
kind: fixed
---
An Assembly waiting for its pull request's merge reads as waiting on the person, not as interrupted.

At Ship, with its pull request recorded `open` and no task of Ship active, an Assembly reads as
waiting on the person however long its agents go unheard, and its read gives the pull request's
address and number in `awaitsMerge`. The time it waits for the merge counts toward its cycle's time
waiting on the person.
