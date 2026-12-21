---
kind: added
---
A setup command gives Grok Build's Agents Window its Yard hooks, which that client doesn't run from a plugin.

`python3 plugins/grok-build/user-hooks.py install` adds them to `~/.cursor/hooks.json`, and `remove` takes
them out. Everything else in the file stays as it was. The command changes nothing if Loft's hooks would run
twice or if it can't read or safely replace the file. If your copy of the Agents Window's plugin has a
`hooks/` folder, replace the copy first.
