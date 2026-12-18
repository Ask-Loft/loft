---
kind: fixed
---
Yard can now count Codex requests in T3 and other local hosts whose conversations the Codex daemon cannot see.

After updating, review `PostModelRequest` in Codex `/hooks`, approve only the changes you trust and start a new session. Yard uses the first source that reports valid usage per turn, even when a connected socket stays silent. Repeated request IDs count once. Older Codex versions that omit request IDs still need a working socket for token counts.
