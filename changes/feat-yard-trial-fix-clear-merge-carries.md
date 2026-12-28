---
kind: fixed
---
A stopped merge of an Assembly's base can carry the fixes it needs to pass the checks.

While a rebase or a merge of the base is stopped, the guard `code-in-spec` lets an agent edit the
files outside `spec/` that the move changes against the commit checked out, though git holds them
as merged, and new files beside them, at any station. A test file both sides grew past a limit can
then be split before the move's commit, which passes the checks.
