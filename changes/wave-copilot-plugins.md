---
kind: added
---
GitHub Copilot has a local Loft plugin, which you install once for the Copilot CLI and Visual Studio Code.

It brings the `loft-spec` and `yard` skills and Yard's hooks to local sessions of both clients, and runs
the `loft` you have through a POSIX `sh`. Without one that serves Copilot it blocks nothing and tells the
agent. On Windows its hooks do nothing. `loft init` and `loft skill install` don't install it, but a project
you trust can turn it on through the settings it shares with Claude Code. `docs/yard.md` says how to install,
check and remove it.
