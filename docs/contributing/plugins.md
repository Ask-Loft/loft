# Changing a plugin

What to know before a change to the Codex plugin, either Grok Build plugin or the GitHub Copilot plugin,
beside the rules of [`AGENTS.md`](../../AGENTS.md).

## What is packaged and what is installed

`loft skill package` writes the skills of each plugin in the `PLUGINS` of
`crates/loft-cli/src/project/skill/package.rs`. `loft skill install` and `loft init` write
`loft-spec` for two hosts, the `Host` of `compose.rs` beside it. A plugin added to the first is not
installed by the second.

The manifests, each `hooks/hooks.json` and `plugins/grok-build/user-hooks.json` are written by hand; `crates/loft-cli/tests/project/plugins/`
holds each manifest to the version of `loft` and each hooks file to its events and command.

Keep an unquoted frontmatter value of a skill free of `: ` and ` #`, which YAML gives a meaning: Grok
Build's Agents Window leaves out a skill whose frontmatter does not parse.

## Codex

- `loft yard doctor` checks `hooks/list` on an existing local app server independently of hook
  execution. Keep diagnosis read-only and preserve the person's trust choices.
- The root manifest uses Codex's native fields without `$schema`: Codex 0.164.0 ignores hooks in
  schema-declared Agent Plugins manifests. The installed-plugin contract verifies activation.

## Grok Build

- The Agents Window reads its manifest at `plugins/grok-build/loft/.cursor-plugin/plugin.json`. The
  Terminal UI reads `plugins/grok-build-tui/loft/plugin.json`.
- The Agents Window's plugin holds skills alone: that client lists a plugin's hooks, but its agent host
  runs only those of the hooks files on disk. Its hooks are in `plugins/grok-build/user-hooks.json`,
  beside the plugin so that no copy of the plugin carries them, and a person puts them into
  `~/.cursor/hooks.json` with `user-hooks.py`, also there.
- The Agents Window takes a hooks file whose `version` is any whole number of 1 or more, and drops one
  without it, with an event it doesn't know or with a single bad entry. It takes `//`, and `/*` up to
  `*/`, for comments even inside a string. `user-hooks.py` holds a file to the same rules before it
  writes, and `hooks_files` in `crates/loft-cli/tests/common/yard/grok_build.rs` lists files the client
  takes and drops: `executor.rs` holds that list to the client, and the tool's own tests hold the tool to
  it. Extend the list when a newer client changes a rule.
- `user-hooks.json` and the Terminal UI plugin's `hooks.json` each run `loft yard hook --provider
  grok-build` once for each event of their client in the table of
  [`docs/yard.md`](../yard.md#grok-build). Nothing else installs that hook: add no `.cursor/` or
  `.grok/` file to the repository, and no Grok Build step to `loft init` or `loft skill install`.
- `loft yard` acts for a caller of the Agents Window only after its `sessionStart` was recorded, and until
  its `sessionEnd`. A test that runs a command as `--host grok-build` therefore starts the session through
  the hook first, as `begun` in `crates/loft-cli/tests/yard/grok_build/mod.rs` does. The session's state
  names the exact id in `foreground`, which only such a start writes: a state without it, as an earlier
  `loft` wrote, admits no one.
- Where Yard Client waits to be asked, the first line that asks is `ASKED_BY` in
  `crates/loft-cli/src/yard/hosts/native/mod.rs`, which GitHub Copilot's provider shares. Both `yard`
  skills, `docs/yard.md` and what `loft yard protocol` prints for a person quote it.
- The Agents Window 3.35.11 gives a shell command's exit code only in the `tool_output` of
  `postToolUse`. A command that fails comes as `postToolUseFailure`, whose words give no code, so the hook
  ends no run of a declared check by it. Never read a code out of those words.
- `user-hooks.py` edits the file's text and never writes the whole document anew, which would change the
  spelling of numbers and strings that aren't Loft's. It touches only the entries whose command is the
  one in `user-hooks.json`. If that command changes, have the tool still remove the old one, or people
  keep a hook nobody can take out. It runs on the Python 3.9 that macOS has and uses the standard library
  alone.
- Neither client tells a hook of a model request, only of what a turn took once it ends. The Agents Window gives
  its counts to `stop`, and the same ones to `afterAgentResponse`, for which no hook is registered: add none,
  or they come twice. The Terminal UI saves them by model in `agent-host/sessions/<session>/usage.json` in
  Grok's home, before it runs `Stop` or `StopFailure`. Its layout is no contract of Grok's:
  `crates/loft-cli/src/yard/hosts/grok_build/usage.rs` takes what it can't read as no counts and tells no one
  why, so only the contracts notice that a newer client changed it. A turn's `turnId` there is the hook's
  `promptId`; one that begins with `failed:` or `unfinished:` stands for no prompt.
- What a turn took is posted as a `request` event with a `group`, which holds the number of `calls` where the
  client gives it. Don't split one into requests, and never make up a count, a time or a model the client
  doesn't give. The tests of `activity/usage/` write their own `usage.json`; none may read a person's.
- The page server counts every event, such a group among them, toward the stage and the task that were active
  when it was made, a group's as its turn ended, which it reads from Yard Log's own records by the event's time,
  to the second. Where they can't tell, across a merge, the event counts as it arrives. Never have an event name
  a stage or a task.
- A prompt told of again begins no turn: Grok's provider keeps the id of every turn of the session but a
  placeholder's, which can come again for another turn.
- Both clients also load Claude Code's plugin `loft`, so neither plugin takes that name. The Terminal UI
  also reads `~/.cursor/hooks.json`, and runs its entries only where the person turned them on.
- Both carry the shared `loft-spec` as it is. Their `yard` skill is the shared one, then the client's
  own caller and commands (`agents/grok-build.md`, `agents/grok-build-tui.md`), then `agents/revisions.md`,
  which GitHub Copilot's shares, then `agents/grok.md`, which both share with the references in
  `agents/grok/`.
- The contracts in `crates/loft-cli/tests/yard/grok_build/contract/` run the committed plugins and
  hooks on demand, on macOS. Run them all after a change to either plugin, to the user hooks or their
  tool, or to a skill's frontmatter, and before a release that names a newer client:

  ```sh
  LOFT_GROK_CONTRACT_BINARY=/path/to/grok LOFT_GROK_CONTRACT_APP="/Applications/Grok Build.app" \
    cargo nextest run -p loft-cli --run-ignored only -E 'test(/yard::grok_build::contract::/)'
  ```

  `terminal.py` runs a real Terminal UI in a sandbox with a model on the loopback interface, and
  `plugin.py` installs, trusts, turns off and removes the plugin in it. `window.rs` reads the plugin
  through the loader of an installed Agents Window, and `executor.rs` runs the user hooks through the
  executor of its agent host, in a sandbox without a network. Neither starts the application. Take only
  what the executor ran as proof that a hook runs: the loader lists hooks the client never runs.

## GitHub Copilot

- One plugin, `plugins/github-copilot/loft/`, serves the Copilot CLI and the Copilot runtime that Visual
  Studio Code bundles. Its manifest is an Agent Plugins 1.0 `plugin.json` at the root, told by its
  `$schema`. That format defines no hooks and no path fields, so the hooks lie in Copilot's own namespace,
  `com.github.copilot/hooks/hooks.json`, and the manifest doesn't name them.
- Copilot looks for a marketplace in `marketplace.json`, `.plugin/`, `.github/plugin/` and `.claude-plugin/`,
  in that order, and takes the first. Keep `.github/plugin/marketplace.json`, or Copilot takes Claude Code's
  plugin, and add none of the earlier two.
- Keep the marketplace `ask-loft` and the plugin `loft`, the names of Claude Code's. Copilot reads the
  `.claude/settings.json` of a project, where `loft init` turns on `loft@ask-loft`. Under one name the two
  registrations are one; under another, such a project would run both plugins' hooks.
- Register each event once and by its `PascalCase` name. For a camelCase one Copilot sends an object that the
  hook refuses, and a refused `preToolUse` blocks every call. Set no `timeout`: Copilot lets a call go on
  whose hook ran out of time, so a shorter one only weakens the guards.
- State what a hook does on every platform its client runs on, those the plugin doesn't serve included: a
  project someone trusts can turn the plugin on there. On Windows Copilot runs a hook in PowerShell, and a
  `PreToolUse` hook that fails there blocks every tool call. So each hook here has a `bash` command, and a
  `powershell` one that reads its input, prints nothing and exits 0. It has no `command`, which Copilot would
  run on either platform. Give a new hook both. No test runs the PowerShell command: try a change of it by hand,
  with more input than a pipe holds.
- On macOS and Linux each hook runs `loft` through `run-loft.sh` beside `hooks.json`, by the
  `COPILOT_PLUGIN_ROOT` Copilot sets. A failed `PreToolUse` blocks the call in every project, so the launcher
  decides nothing where there is no `loft`, or where one exits 2, `loft`'s code for arguments it doesn't know, or
  126 or 127, a shell's codes for a program that can't be run. It hands on every other code and reply as they
  are. Keep it free of policy, and never let the provider exit with one of those three.
- The launcher sends the hook's input only to a `loft` whose `--version` succeeds and prints the line
  `format loftspec/1`, since other programs have that name too. Change the launcher with that line, or it takes
  the new `loft` for another program. A stand-in for `loft` in a test needs the line as well: `loft_that` in
  `crates/loft-cli/tests/common/yard/github_copilot.rs` gives it.
- Nothing else installs the hook: add no `.github/hooks/` file and no `.github/copilot/settings.json` to the
  repository, and no Copilot step to `loft init` or `loft skill install`. Your own
  `.github/copilot/settings.local.json` is ignored by git, and the plugin's tests take it as long as it holds
  no hook of Loft's.
- It carries the shared `loft-spec` as it is. Its `yard` skill is the shared one, then
  `agents/github-copilot.md` with the references in `agents/github-copilot/`, then `agents/revisions.md`.
- The contracts in `crates/loft-cli/tests/yard/github_copilot/plugin/contract/` run sessions on demand, each
  with a home of its own, where the committed plugin is installed or only the project's settings name it. Run
  them all after a change to the plugin, its hooks or a skill's frontmatter, and before a release that names a
  newer client:

  ```sh
  LOFT_COPILOT_CONTRACT_BINARY=/path/to/copilot \
    LOFT_COPILOT_CONTRACT_APP="/Applications/Visual Studio Code.app" \
    cargo nextest run -p loft-cli --run-ignored only \
    -E 'test(/yard::github_copilot::plugin::contract::/)'
  ```

  They need Python 3 and git, and for the bundled runtime Node.js and macOS. `session.py` serves the model on
  the loopback interface, signs in to no account and gives the client no token. On macOS the client runs in
  a sandbox that reaches no other address and can't read the person's own Copilot, Claude Code, Yard or git
  settings. Visual Studio Code itself isn't started: `runtime.mjs` drives its runtime through the SDK.
- `desktop_contract.rs`, beside that folder, runs the Copilot CLI as the SDK in the macOS GitHub Copilot app
  starts it, in a process of its own. It is a suite of its own, so that neither command needs the other's
  clients, and shares the sandbox, the model and the checks above. It needs macOS, Node.js, Python 3 and git:

  ```sh
  LOFT_COPILOT_CONTRACT_DESKTOP_APP="/Applications/GitHub Copilot.app" \
    LOFT_COPILOT_CONTRACT_DESKTOP_CLI="$HOME/Library/Caches/copilot-sdk/cli/1.0.126-4/copilot" \
    cargo nextest run -p loft-cli --run-ignored only \
    -E 'test(/yard::github_copilot::plugin::desktop_contract::/)'
  ```

  To run both suites, set all four variables and give the filter
  `test(/yard::github_copilot::plugin::(desktop_)?contract::/)`.
- That SDK declares the CLI it is made for in `Contents/Resources/copilot-sdk/cliVersion.d.ts`. Name a CLI of
  that very version, such as one under `~/Library/Caches/copilot-sdk/cli/`: the suite downloads nothing. It
  never opens the app, so it proves nothing of the window. What was seen there by hand, in which build and which
  kind of session, is in [the guide](../yard.md#try-the-github-copilot-app): claim no more than that, and try the
  window again before you name a newer build.
- `session.py` reports what it saw and judges nothing; `mod.rs` and `desktop_contract.rs` hold each claim to a
  session of its own. Take a listed skill, a hook that answered and a briefing in the model's input for three
  facts, none proof of another. Where the plugin is off or removed the same commit has to succeed, which shows
  that the plugin's guard, and no missing permission, refused it before.
- A session's end can run its hook after the client is gone, so `session.py` waits for it, and a session
  without one takes ten seconds longer. `recorder.rs` tests that without a client.
- Copilot tells no hook of a model request, so the provider reads `session-store.db` in Copilot's home, whose
  `assistant_usage_events` table some runtimes fill. Its layout is no contract of Copilot's:
  `crates/loft-cli/src/yard/hosts/github_copilot/usage.rs` takes what it can't read as no counts and tells no
  one why, so only the contracts in `contract/usage.rs` notice that a newer client changed it. Never read
  another table or a column with words in it there, never write to it, and fail no hook over it. The runtime
  numbers its turns and tells no hook the number, so `turns.rs` beside it says which turn a request is of, and
  leaves one out where it could be an interrupted turn's. How long a request took (`duration_ms`) only ever
  rules one out, a table may lack it, and no contract notices if a client stops keeping it. The tests of `activity/usage/` make their own
  database, and none may read a person's.
- The contract of a pinned project uses the settings `loft skill install` writes and local ones that name the
  checkout. None fetches a marketplace from GitHub, so claim nothing about that.
- The versions are pinned in `plugin/mod.rs` beside the contracts, which take no other build: the first line
  of `copilot --version` and the versions an application declares have to match whole. The guide's test holds
  `docs/yard.md` to the same ones.
