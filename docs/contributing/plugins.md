# Changing a plugin

What to know before a change to the Codex plugin or either Grok Build plugin, beside the rules of
[`AGENTS.md`](../../AGENTS.md).

## What is packaged and what is installed

`loft skill package` writes the skills of four plugins, the `PLUGINS` of
`crates/loft-cli/src/project/skill/package.rs`. `loft skill install` and `loft init` write
`loft-spec` for two hosts, the `Host` of `compose.rs` beside it. A plugin added to the first is not
installed by the second.

The manifests and `hooks/hooks.json` are written by hand; `crates/loft-cli/tests/project/plugins/`
holds each manifest to the version of `loft` and each hooks file to its events and command.

Keep an unquoted frontmatter value of a skill free of `: ` and ` #`, which YAML gives a meaning: Grok
Build's Agents Window leaves out a skill whose frontmatter does not parse.

## Codex

- `loft yard doctor` checks `hooks/list` on an existing local app server independently of hook
  execution. Keep diagnosis read-only and preserve the person's trust choices.
- The root manifest uses Codex's native fields without `$schema`: Codex 0.164.0 ignores hooks in
  schema-declared Agent Plugins manifests. The installed-plugin contract verifies activation.

## Grok Build

- The Agents Window reads its manifest at `plugins/grok-build/loft/.cursor-plugin/plugin.json`, and
  drops the hooks of a `hooks.json` without `"version": 1`. The Terminal UI reads
  `plugins/grok-build-tui/loft/plugin.json`.
- Each `hooks.json` runs `loft yard hook --provider grok-build` once for each event of its client in the
  table of [`docs/yard.md`](../yard.md#grok-build). Nothing else installs that hook: add no `.cursor/` or
  `.grok/` file to the repository, and no Grok Build step to `loft init` or `loft skill install`.
- Both clients also load Claude Code's plugin `loft`, so neither plugin takes that name.
- Both carry the shared `loft-spec` as it is. Their `yard` skill is the shared one, then the client's
  own caller and commands (`agents/grok-build.md`, `agents/grok-build-tui.md`), then `agents/grok.md`,
  which both share with the references in `agents/grok/`.
- The contracts in `crates/loft-cli/tests/yard/grok_build/contract/` run the committed plugins on
  demand, on macOS. Run both after a change to either plugin or to a skill's frontmatter, and before a
  release that names a newer client:

  ```sh
  LOFT_GROK_CONTRACT_BINARY=/path/to/grok LOFT_GROK_CONTRACT_APP="/Applications/Grok Build.app" \
    cargo nextest run -p loft-cli --run-ignored only -E 'test(/yard::grok_build::contract::/)'
  ```

  `terminal.py` runs a real Terminal UI in a sandbox with a model on the loopback interface, and
  `plugin.py` installs, trusts, turns off and removes the plugin in it. `window.rs` reads the plugin
  through the loader of an installed Agents Window, which it never starts.
