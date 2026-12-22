---
kind: fixed
---
A plan approved on the Yard page now ends Claude Code's plan mode in Agent SDK hosts too.

A host that answers `ExitPlanMode` itself, such as T3 Code, left the session in plan mode after
the approval, so every edit of the build asked for permission. The plugin's PermissionRequest hook
now hears every tool: the main agent's first call that asks after the approval is allowed, and the
session goes on in auto mode.
