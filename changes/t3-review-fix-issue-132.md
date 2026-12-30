---
kind: fixed
---
Yard Client now tells a fast-forward from a merge commit by git's ancestry, so a branch rebased
during Ship is no longer taken for a merge commit.

Where the base branch took over the branch's own commits unchanged, the merge is the newest commit
both hold, even after a pull merged Yard Log in before Ship, unless the branch took in later base
commits first. A merge commit the base made stays the merge, even once the branch takes it in. A
publish from the base reads the Assembly's branch, not a tag of its name, or, once it is deleted,
the head its Ship cycle recorded.
