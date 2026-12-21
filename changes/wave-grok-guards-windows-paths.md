---
kind: fixed
---
On Windows, Yard's guards follow an agent's commands onto another drive or into a network share.

A command that moves there with `cd` or `git -C`, or names a file by its whole path or from the
root of its drive or share, is now read from the directory it reaches.
