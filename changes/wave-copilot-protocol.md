---
kind: added
---
`loft yard hook --provider github-copilot` gives local GitHub Copilot sessions their Yard context.

It serves the Copilot CLI and the Copilot target of a local VS Code workspace. A new or resumed session
gets its briefing, and where `loft.yard` is `request`, a prompt whose first line is `Use Yard` gets it. In
the agent's shell, `loft yard` refuses a `github-copilot` caller that isn't the shell's own session. There is
no Copilot plugin yet: `docs/yard.md` says how to register the hook. Guards and activity are not covered.
