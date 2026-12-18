---
kind: fixed
---
Yard can now count Codex requests in T3 and other local hosts whose conversations the Codex daemon cannot see.

After updating, review `PostModelRequest` in Codex `/hooks`, approve only the changes you trust and start a new session. Yard counts each request ID once. Older Codex versions that omit request IDs still need a working socket for token counts.
