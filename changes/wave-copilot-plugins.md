---
kind: added
---
GitHub Copilot has a local Loft plugin, which you install once for the Copilot CLI and Visual Studio Code.

It brings the `loft-spec` and `yard` skills and Yard's hooks to local sessions of both, and runs the `loft`
you have through a POSIX `sh`. If that can't serve Copilot or is another program, it blocks nothing and tells
the agent. On Windows its hooks do nothing. `loft init` and `loft skill install` don't install it, but a
project you trust can turn it on through settings it shares with Claude Code. See `docs/yard.md`.
