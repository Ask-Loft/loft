---
kind: fixed
---
An Assembly's task steps now count edits made through shell commands, including inline scripts.

The Yard page server checks changed files in the background and credits the request that made the edit, even when it also ran a check. The `loft-yard-protocol/6` schema adds `claudeToolDenials` so the Claude Code mod can tell Yard when a call was denied. Earlier event logs keep their original steps.
