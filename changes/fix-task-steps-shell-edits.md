---
kind: fixed
---
An Assembly's task steps now count edits made through shell commands, including inline scripts.

The Yard page server checks changed files in the background and credits the request that made the edit, even when it also ran a check. Earlier event logs keep their original steps.
