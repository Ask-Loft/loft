---
kind: added
---
`loft yard hook --provider github-copilot` gives local GitHub Copilot sessions their Yard context.

It serves the Copilot CLI and VS Code's local Copilot target. A new or resumed session gets its
briefing. A prompt whose first line is `Use Yard` gives one it has yet to read, and asks for Yard
where `loft.yard` is `request`. In the agent's shell, `loft yard` refuses a `github-copilot` caller
that isn't the shell's own session. There is no Copilot plugin yet: `docs/yard.md` says how to
register the hook. Guards and activity are not covered.
