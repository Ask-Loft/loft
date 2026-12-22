---
kind: changed
---
Claude Code's command hooks and the Loft mod now reach Yard through the same translator as Codex.

The command hooks judge edits, commits and turn ends, keep plan mode and the state of `spec/`
through the translator. Where `loft yard protocol` reports `claudeObservations: 1`, under the new
schema `loft-yard-protocol/5`, the mod sends what it observes to `loft yard claude hook
--observations`, which validates each batch whole, names each observation that no retry would mend
for the mod to drop, and posts the events it makes. A batch sent again gives the same events.
Earlier mods post theirs.
