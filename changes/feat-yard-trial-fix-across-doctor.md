---
kind: added
---
`loft yard doctor` reports an MCP server named `loft` that hides the Loft mod's Yard tools, and with `--session` whether a Claude Code session sees them.

A server named `loft` in `.claude.json` or a `.mcp.json` is a fault, enabled or not, with its file
and a hint to rename it. The mod records in the Yard home, once a session, that it registered the
tools, and the command hooks keep the session's first call of one. The report then reads the tools
as seen, as registered with a tool search that loads them, or as unknown.
