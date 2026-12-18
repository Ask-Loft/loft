---
kind: breaking
---
The shared Yard page stays available when Claude Code, Codex or a subagent exits, and Yard refuses wildcard listening addresses.

Run `loft yard start` or `loft yard stop` to control the shared server. A new main session resumes automatic starts. The page command can recover a crash. Protocol 5 adapters verify the server before sending activity and report startup failures.

Migration: Replace wildcards in `yardListen` and `--listen` with specific IP addresses. To restore loopback alone, clear the setting and run `loft yard serve` without flags. Update both plugins and the CLI together.
