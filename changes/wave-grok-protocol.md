---
kind: added
---
`loft yard hook --provider grok-build` gives Grok Build's local agents a Yard caller of their own.

A new conversation in the Agents Window gets its Yard context, read as `grok-build`. The Terminal
UI ignores what a session start hook prints, so its agent reads Yard Log as `grok-build-tui` with
the session id its shell holds in `GROK_SESSION_ID`. The hook refuses a session, event or
directory that is invalid or contradicts itself, and does nothing in a repository that does not
use Loft. Cloud agents are not supported.
