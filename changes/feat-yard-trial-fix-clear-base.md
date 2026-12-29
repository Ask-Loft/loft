---
kind: fixed
---
A branch cut from `HEAD` takes the branch it was checked out from as its base, and an Assembly's start refuses a base the repository lacks.

Where a branch's reflog says it was created from `HEAD`, Yard Log's opening write and
`loft yard assembly start` read the checkout that created it, even where a branch of that name was
deleted before. A start whose base names neither a local nor a remote-tracking branch is refused,
and the Loft mod's `yard_assembly` takes a `base` to start again with. A base only a remote holds,
such as `origin/develop`, is read as git last fetched it, guards included.
