---
kind: added
---
A setup command gives Grok Build's Agents Window its Yard hooks, which that client doesn't run from a plugin.

`python3 plugins/grok-build/user-hooks.py install` adds them to `~/.cursor/hooks.json`, and `remove` takes
them out. Every other hook and setting in the file stays as it was. The command installs nothing if it finds
another of Loft's hooks for that client, or if the client would drop the file. If your copy of the Agents
Window's plugin has a `hooks/` folder, replace the copy first.
