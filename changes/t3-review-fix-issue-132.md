---
kind: fixed
---
Yard Client now tells a fast-forward from a merge commit by git's ancestry, so a branch rebased
during Ship is no longer taken for a merge commit.

Where the base branch took over the branch's own commits unchanged, the recorded merge is the
newest commit both hold, never a later one, even after the branch pulled Yard Log in with a merge
before Ship. A merge the base branch made stays the merge, though the branch takes it in later. A
publish from the base branch reads the Assembly's branch, never a tag of its name, or, once it is
deleted, the head its Ship cycle recorded.
