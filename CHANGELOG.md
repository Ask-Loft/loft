# Changelog

Releases of the `loft` command line and the `loftspec` and `loftspec-store` libraries. The
Format and the hashing algorithm carry their own versions, which `loft --version` prints.

Each release lists its changes under Breaking, Security, Added, Changed and Fixed, each opening
with a lead in bold. What the next release will carry waits under [`changes/`](changes/), one file
for each change, until a release gathers it here with `scripts/changelog.sh`.

## 3.0.0-alpha.4 (2026-12-30)

The fourth prerelease of 3.0.0, a cumulative release of what was added and fixed since alpha.3:
`npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 3.0.0-alpha.4`. New to try are the Loft plugin for
GitHub Copilot, in the Copilot CLI and Visual Studio Code (`docs/yard.md` says how to install it;
on Windows it brings the skills alone), a monitoring declaration in `spec/berth.yaml`, and each
cycle's own tasks, plan and checks at an Assembly's Build. Among the fixes, an Assembly merged
without a recorded pull request ships and stops counting time where the repository commits
`.yard/`, a merge no longer drops a change of a record's kind without a word,
`loft pull --sequence` and `--branch` no longer overwrite a `spec/lint.yaml` you changed, and
`loft reconcile` no longer runs out of stack on Windows.

Before you upgrade:

- Delete each tab after a field's colon or an entry's dash in the YAML files `loft` keeps, or put
  the value in double quotes, and publish: this version refuses such a tab, in earlier commits and
  published states too.
- With the version you still have, run `loft pull` in each clone of a connected document, and
  `loft remote set` for a document you mean to connect whose history holds such a tab.
- Update the command line and every plugin together, for everyone who shares a branch: Yard Log is
  now written in `yardlog/4`, which an older `loft` refuses to write, and an older `loft` refuses a
  tree that holds `spec/berth.yaml`.
- A tool that reads the JSON of `loft yard` meets new schema versions: `loft-yard-hook/2`,
  `loft-yard-protocol/6`, `loft-yard-read/6`, `loft-yard-wait/3` and `loft-yard-write/4`.
- Code built on the libraries follows `docs/migrating-to-3.0.md`.
- From 2.4.4, follow the entries of alpha.1 to alpha.3 too, and set `LOFT_REMOTE_ENDPOINT`
  wherever you set `LOFT_REMOTE_TOKEN`.

## 3.0.0-alpha.3 (2026-12-22)

The third prerelease of 3.0.0, to try Assemblies (`/loft:assembly` in Claude Code, or
`loft yard assembly start`), Yard on request (`git config loft.yard request`) and the Loft
plugins for Grok Build's Agents Window and Terminal UI: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 3.0.0-alpha.3`. Yard Log is now written in
`yardlog/3`, which an older `loft` refuses to write, so update the command line and every plugin
together.

## 3.0.0-alpha.2 (2026-12-20)

The second prerelease of 3.0.0, to try a Yard page server that outlives the agents using it
(`loft yard start` and `loft yard stop`), `loft yard doctor` and a faster `loft check` on a large
specification: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 3.0.0-alpha.2`. Update the command line and both
plugins together, and replace a wildcard address in `yardListen` or `--listen` with specific IP
addresses.

## 3.0.0-alpha.1 (2026-12-16)

The first prerelease of 3.0.0, to try one sign-in over a remote's companion resources,
Interfaces shared between connected documents and a public document's pull:
`npm install @ask-loft/loft@alpha`, or `cargo install --locked loft-cli --version 3.0.0-alpha.1`.
The libraries' modules are regrouped, as `docs/migrating-to-3.0.md` lists.

## 2.4.4 (2026-12-02)

### Added

- **Yard Client keeps each agent's mode, `build`, `plan` or `spec`, on Claude Code and Codex
  alike.** Spec mode begins with an edit under `spec/` and ends once `spec/` holds no change;
  making a stage `active` returns its writer to `build`. The Yard page draws each agent's plan and
  spec stretches on a band of its own.
- **Guards hold each mode to its work.** Until the specification passes its gate (checks clean, a
  `spec-change` view recorded, its approval given), an agent is refused edits outside `spec/`, an
  active stage, a plan and the end of its turn. A commit that mixes `spec/` with code, or leaves
  part of `spec/` out, is refused, and code with no approved plan draws one warning per stage.
- **`git config --local loft.guards` chooses how strictly the guards act.** `enforce`, the
  default, refuses a breach; `warn` lets it through and tells the agent; `record` only keeps it
  for the page.
- **A build plan can pre-approve its specification's edits with `preapprovesSpecEdits`.** Once
  the person approves the plan, the spec gate takes its approval as given until another plan is
  approved.

### Changed

- **Yard Client acts only in a repository that uses Loft, so the plugin can stay enabled
  everywhere (#37).** A tree uses Loft when it holds `spec/loftspec.yaml`, `loft.lock.json` or a
  Yard Log under `.yard/`, or when `git config loft.yard true` is set (`--global` for every
  repository). Elsewhere the hooks answer nothing, write nothing and start no worker.
  `loft yard protocol` reports what decided it, under the schema `loft-yard-protocol/3`.
- **Yard Log's format is now `yardlog/2`.** An older `loft` says a newer one is needed instead of
  failing on an unknown field. An open `yardlog/1` log is upgraded at its next change; a closed one
  stays as it was written.
- **Three outputs gain the modes' and the guards' fields, each at a new schema version.**
  `loft yard read` writes `loft-yard-read/4`, `loft yard write` writes `loft-yard-write/2` with
  `warnings` and the error code `guard`, and `loft yard claude hook` writes
  `loft-yard-claude-hook/2`, which can deny a tool or block the end of a turn.
- **The `yard` skill teaches the modes and the spec gate.** It routes each step to a reference of
  its own.
- **A document's address on a Loft server names an organization rather than a tenant.** Help,
  errors, the `loft-spec` skill and the docs show
  `https://<host>/loft/t/<organization-slug>/api/v2/documents/<documentKey>/remote`; the address
  itself is unchanged. The docs give Claude Code's install as terminal commands.

### Fixed

- **The plugin step that `loft init` and `loft skill install` print no longer empties the
  project's Claude Code settings.** It named `claude plugin marketplace remove ask-loft`, which
  removes the marketplace from every scope and so uninstalled the plugin. It now names
  `--scope user`, and `loft skill install` restores the entries an earlier removal deleted.
- **A spec band on the Yard page no longer spills over the build that follows the approval.**

## 2.4.4-alpha.1 (2026-11-30)

The first prerelease of 2.4.4, to try each agent's mode and the guards that hold it to its work:
`npm install @ask-loft/loft@alpha`, or `cargo install --locked loft-cli --version 2.4.4-alpha.1`.
Update the plugins with `loft`: Yard Log's format is now `yardlog/2`.

## 2.4.3 (2026-11-27)

### Fixed

- **A Claude Code session whose `yardListen` setting is empty no longer narrows the Yard page
  server to the loopback interface (#38).** A session that loads only the project's settings, such
  as a reviewer started with `claude -p --setting-sources project`, now joins the running page
  server instead of replacing one that listens on, say, a tailnet address. Emptying `yardListen`
  therefore no longer closes the page to other devices at the next session: run `loft yard serve`
  to do so.
- **A Claude Code session's plan mode ends on the Yard page's Gantt chart once the person approves
  its plan, on the page or in the terminal (#41).** Under a host built on the Agent SDK, the work
  after the approval used to show as planning until the host's next run. A rejected plan keeps plan
  mode going, and `EnterPlanMode` always starts a new stretch of plan mode.

## 2.4.2 (2026-11-26)

### Added

- **The Yard page's sidebar can be widened by dragging its right edge, or with the arrow keys once
  it has focus.** It opens 248 pixels wide, stays between 200 and 480, and the width chosen is kept
  in this browser.

### Changed

- **The Yard page server keeps a session in about 3 KB of memory instead of about 13 KB.** With the
  256 sessions it keeps at most, that is about 3 MB less.
- **The Yard page renders a block's Markdown with comrak, a port of GitHub's renderer, so a bare
  `http://`, `https://` or `mailto:` address becomes a link.** An address in code, a `www.` address
  and a bare email address stay text.
- **A link to a web address in a block's Markdown or a node's name opens in a new tab; a link to a
  Yard Log's address opens that Yard Log in the same tab.** A link written to a file, or to an
  address that begins with `//`, is drawn as its text.

### Fixed

- **Yard Client finds a `loft` installed with `cargo install` when the app that starts Claude Code
  never read the shell's startup files (#39).** While the plugin's `loftCommand` setting is `loft`,
  the mod and the command hooks run the `loft` on the search path, else the one in
  `$CARGO_HOME/bin` or `~/.cargo/bin`, through a new launcher, `hooks/run-loft.sh`. Where none can
  be run, the session's start tells the agent that Yard Client is off and how to turn it on.
- **The Yard page keeps what waits on you within its sidebar, however long a branch's or
  worktree's name (#26).** Any name in the sidebar now breaks at its edge. Each waiting question,
  approval or plan takes at most three lines there and gives its whole text while the pointer rests
  on it.
- **A drag of an edge on the Yard page ends where the browser cancels it, and only the main button
  starts one.** Such a drag used to stay in hand, so the edge followed a pointer that merely passed
  over it.
- **A footnote, a link to a heading or another link within the Yard page brings its place into
  view and moves the focus to it.** It used to replace the Yard Log shown.
- **A table column that a block's Markdown aligns to the right or to the center stays so aligned.**

## 2.4.1 (2026-11-22)

### Breaking

- **`loftspec::review::Fact` is now `#[non_exhaustive]` and gains `mentions`, `realizes` and
  `scoped_to`, so code outside `loftspec` can no longer build one.**

  Migration: only read a `Fact` outside `loftspec`; code that built one must stop. Later fields
  will not break code that reads it.

### Security

- **`loft remote set` and `loft remote login` refuse a remote whose protected resource or its
  metadata lies on another origin than the remote's address.** A sign-in used to follow the
  challenge to any `https` address, so an address committed to a manifest could lead you to
  consent at another remote's authorization server. The refusal comes before anything is asked of
  that origin. It also refuses a remote reached by another name, such as a port forward or
  `localhost` for `127.0.0.1`: name the remote with `loft remote set` by an address on the origin
  the refusal names.
- **A sign-in that an earlier `loft` kept for a protected resource on another origin is no longer
  sent or refreshed.** `loft publish` and `loft pull` refuse with an error that names the address
  and the resource; `loft remote set` with an address on that resource's origin signs you in anew.
  A kept sign-in whose resource is not an `https` or `http` address counts as none too.

### Added

- **The Yard page can open from another device, such as a phone in your tailnet, with
  `loft yard serve --listen` or the plugin's new `yardListen` setting.** By default the
  page server still listens on `127.0.0.1` alone; `0.0.0.0` names every address. Anyone who
  reaches a named address can read the page and answer for you, so leave a public network unnamed.
  A changed `yardListen` takes effect with the next session, and other starts pass `--join` to join
  the running page server. `--listen ::` and `::ffff:0.0.0.0` are refused.

### Changed

- **The yard protocol is now 4, so update the Claude Code plugin with `loft` alongside this
  release.** A plugin from before it leaves Yard Client off with this `loft`; the plugin passes
  `--listen` and `--join` only to a `loft` that speaks protocol 4.
- **`loft review --base` writes `loft-review/2` and `loft status --base` writes `loft-status/3`.**
  Each node of the review packet carries `mentions`, a Feature also `realizes` and a Component
  `scopedTo`, each as keys in the order of their keys. `loft status --base` lists decisions with
  the kind `decision` and the title as the name.
- **`loft remote set` explains an address that is not a document's remote.** When the first call
  gets no sign-in challenge back, the error names the request, `GET <address>/head`, and the
  status; for an answer such as 404 it gives the form
  `https://<host>/loft/t/<tenant-slug>/api/v2/documents/<documentKey>/remote` with the manifest's
  `documentKey`. `--help`, the docs and the `loft-spec` skill state the form, and the skill asks
  for the host and tenant slug rather than guess them.
- **`loft skill install --server` reads its origin as `loft`'s requests do, and a text that is
  not an address is now a usage error that exits 2.** Some such texts used to exit 1. The origin
  is written in lower case, without user information or the scheme's default port.
- **Yard Log's session files no longer change the working tree between an agent's commands.** The
  page server keeps each session's token totals, activity and consultation counts in git's own
  directory for the worktree, under `yard/<branch>.sessions/`, and a write of Yard Log saves them
  into `.yard/<branch>/`. An agent can commit, switch branches, pull or stash without first
  clearing Yard's files.

### Fixed

- **`loft review --base` reviews an assertion whose `mentions` alone changed as `changed`, as
  `loft status --base` already lists it.** It used to leave one out, and call one that moved and
  changed its `mentions` `moved`. A node is `changed` where its content, `mentions`, `realizes` or
  `scopedTo` differ from the base's.
- **`loft status --base` lists the decisions added, changed and removed, and counts a change to
  `realizes`, `scopedTo` or `mentions` entries.** In `loftspec`, `content_changes`,
  `node_changes` and `decision_changes` count those entries too, `diff::decision_changes` reads a
  former label as the node it names, and `Bindings::former` finds the node a departed label named.
- **The `spec-change` view on the Yard page draws changes it used to miss or misplace.** A changed
  Constraint, Quality Attribute or Section gets a box of its own; a decision whose only change is
  a subject added or removed, and a node or decision whose `realizes`, `scopedTo` or `mentions`
  entries changed, is drawn as changed; a moved node is drawn once, in its new place; a retired or
  superseded decision is no longer drawn as changed only because `loft fmt` names a removed node
  by its former label. A report recorded before keeps its drawing.
- **The Yard page opens its panel of what waits whenever you open a branch's Yard Log where
  something still waits, including one seen earlier in the visit.** Moving to another worktree's
  Yard Log and back used to leave the panel closed.
- **A plan that a host such as T3 Code ends by answering `ExitPlanMode` itself stays open on the
  Yard page, and the agent is told to wait on it with `yard_wait`.** Such a plan used to be
  recorded as rejected by the person. Only Claude Code's own rejection counts as the person's, and
  a call an interrupt stopped is withdrawn. The plugin's PermissionRequest hook no longer holds
  the plan's lease, so the person's decision on the page reaches the agent.
- **A `loft` block records the whole report its view gives, however long.** A list of more than
  1,000 items used to be cut to its first 1,000.

## 2.4.1-alpha.3 (2026-11-20)

The third prerelease of 2.4.1, to try the Yard page from another device with
`loft yard serve --listen` or the plugin's `yardListen` setting, and connecting a document at the
address a Loft server gives it: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.1-alpha.3`. Update the plugin with `loft`: the yard
protocol is now 4.

## 2.4.1-alpha.2 (2026-11-18)

The second prerelease of 2.4.1, to try a plan that a host such as T3 Code ends being decided on
the Yard page and answered to the agent: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.1-alpha.2`.

## 2.4.1-alpha.1 (2026-11-17)

The first prerelease of 2.4.1, to try Yard Log that no longer changes the working tree under an
agent's git commands, a plan that a host such as T3 Code ends staying open on the Yard page, and
the `spec-change` view's new drawing: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.1-alpha.1`.

## 2.4.0 (2026-11-17)

### Added

- **Yard measures how far an agent's work is led by the specification.** The Claude Code mod and
  the Codex hook class each tool call that reads or edits files as `spec`, `code` or `other`, and
  name the `loft` subcommands a shell command runs; an adapter declares `consults` to be counted.
  The page server keeps the counts by stage and by agent, whether a stage's specification was
  consulted before its code was first edited, and an estimate of the context tokens each class
  brought in.
- **`loft yard consultation` reports the consultation sums as a table or as JSON.** The Yard page
  shows a line beside each stage, in the timeline and the Gantt chart, and a Consultation view
  that charts them.
- **`LOFT_YARD_HOME`, given an absolute directory, takes the place of `~/.yard/`.** A `loft` under
  development then runs a page server and session records of its own beside an installed one.
- **`/yard-pane` in Claude Code opens a pane on the branch's Yard Log, where you can answer what
  waits on you.** It shows the stage in hand with its active tasks, and what waits as option cards;
  answers are recorded on the channel `terminal`. In Claude Code Desktop the command also opens
  the Yard page in Desktop's browser pane at the session's branch; elsewhere the pane links the
  page. The pane's colors follow each surface's light or dark.
- **`loft yard page` prints the Yard page's address for the worktree and its branch, or says that
  no page server runs or that it does not serve the tree yet.** In Codex, the skill
  `$loft:yard-page` has the agent run it and relay its words.

### Changed

- **The yard protocol is now 3, and `loft yard protocol` reports the machine's directory as
  `home` under the schema `loft-yard-protocol/2`.**
- **The specification, the code, the skill and the plugins are written in American English, and a
  guard keeps them so.** The Codex notification ledger now writes `canceled` and still reads the
  British spelling an older `loft` wrote. In `loftspec`, `ElementId::labeled` replaces the British
  spelling, which stays as a deprecated alias.
- **Every `loft yard` command gives the page's address where the run may not write the machine's
  home, as in Codex's sandbox, once the page server serves the tree.**

## 2.4.0-alpha.2 (2026-11-13)

The second prerelease of 2.4.0, to try following Yard Log beside the session with `/yard-pane` in
Claude Code and `loft yard page`, and running a `loft` under development beside an installed one
with `LOFT_YARD_HOME`: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.0-alpha.2`.

## 2.4.0-alpha.1 (2026-11-10)

The first prerelease of 2.4.0, to try measuring how far an agent's work is led by the
specification, with `loft yard consultation` and the Yard page's Consultation view:
`npm install @ask-loft/loft@alpha`, or `cargo install --locked loft-cli --version 2.4.0-alpha.1`.

## 2.3.0 (2026-11-05)

### Breaking

- **The Claude Code plugin no longer shows the Loft status pane, its status-line entry or
  `/loft-status`.** No session runs `loft` every 10 seconds to draw them any more. `loft status`
  stays a command, and the `baseBranch` and `loftCommand` settings stay for Yard Client.

  Migration: run `loft status` yourself, or follow the work on a specification in Yard Log and on
  the Yard page.

### Security

- **`loft skill install --server` checks a server's skill package before it writes anything.** It
  compares the package's SHA-256 digest and length with the server's manifest, and refuses an
  entry that is a link, holds an absolute path or a `..` segment, or is neither a file nor a
  directory.

### Added

- **Yard Client keeps each branch's Yard Log under `.yard/<branch>/`: what agents planned, asked,
  decided and did on it.** `loft yard` reads and writes it with `read`, `write` (`--send` sends
  questions, approvals and plans), `wait`, `withdraw`, `close`, `published`, `answer`,
  `continue`, `task`, `protocol`, `upgrade` and `serve`. A write is applied whole or not at all,
  and `loft merge-driver --install` merges the files under `.yard/` record by record.
- **`loft yard serve` serves the Yard page on the loopback interface, to follow every Yard Log on
  the machine live and answer what waits.** It shows each Yard Log's stages and blocks on a
  timeline, a Gantt chart, a Tokens view and Loft's views, in Loft Web's design, and draws
  `spec-change` views and Markdown flowcharts itself. Every question ends with a free-form "In your
  own words" option. `--replace` stops the running page server and serves in its place.
- **The Loft plugin for Claude Code runs Yard Client and its `yard` skill.** It adds the `yard_*`
  tools, puts `AskUserQuestion` and `ExitPlanMode` on the page beside Claude Code's own dialog,
  mirrors tasks, records each session's events and tokens and keeps one page server for the
  machine; the new setting `yardPort` names the page's port. Command hooks that run
  `loft yard claude hook` make it work under a Team or Enterprise login and managed settings.
- **The Codex plugin runs Yard Client too, with its own `yard` skill and native hooks for local
  sessions.** Questions and plans go to the Yard page while Codex's own modes and permissions still
  decide; review and trust the hooks once the plugin is installed. `loft yard codex watch` reads
  token usage from a Codex app server on the machine (`--app-server-socket` names one of your own)
  and tells a session once its submission is answered.
- **The `yard` skill teaches an agent to keep Yard Log, and agents follow it without being
  asked.** The person approves a change to the specification on the page before it is committed;
  the agent plans at the start of each branch, keeps one note of the issues met in each stage that
  builds, and splits large work into waves that each end with a review.
- **`loft yard read --context` gives an agent its briefing: its working stage, its tasks, the open
  submissions and what was answered since it last read.** Both plugins give it at session start.
  After `/clear` or a resume, the new session continues the one that ended, with its stages, tasks
  and submissions.
- **An agent's work follows its working stage into another worktree, of the same repository or
  another.** Every Yard command takes `--tree` and each Yard tool a `tree`, to open a stage in
  another worktree; the agent's events, tasks and submissions are then filed there.
- **A task can be assigned apart from who owns its stage, and has a type, `regular` or `fix`.**
  Parallel subagents can each work a task of their main agent's stage, and a main agent's tasks
  stay active across its turns. `loft yard task` changes a task in place, and `--release` returns
  an agent's active tasks to open. The page marks each fix.
- **`loft remote set <address>` connects a document to a remote that publishes it for everyone who
  works on it.** It signs you in with standard OAuth and PKCE in your browser (`--no-browser` only
  prints the address), creates the document on the remote, imports the states already published
  and records `remote` and `connected: true` in the manifest. The sign-in is yours alone, kept in
  `loft/remotes.json` in your configuration directory, mode `0600`. `loft remote login` signs in
  again; `loft remote remove` disconnects.
- **`loft publish` of a connected document publishes through its remote, and `loft pull` brings
  the tree to the remote's head.** A publish whose answer was lost is replayed, and one the remote
  has moved past points to `loft pull`. `loft pull` merges three ways, writing a conflict as a
  conflict record; `--sequence` and `--branch` write a published state or a branch's draft over a
  tree still at its lock.
- **`LOFT_REMOTE_ENDPOINT`, `LOFT_REMOTE_TOKEN`, `LOFT_REMOTE_TIMEOUT` and `LOFT_REMOTE_WAIT` set
  how a connected command reaches its remote.** The first two name a remote and a token of its
  own, bypassing the sign-in; the timeout is 30 seconds by default; the wait lets a command wait
  that many seconds, once, for a remote that asks it to try again later.
- **`loft review` gathers the context each assertion is read against, and judges nothing.** Each
  Requirement, criterion, Constraint or Quality Attribute lands in the unit of its scope with the
  nodes above it, the Components realized, the decisions that bear on it and the terms it uses.
  `--base <revision>` reviews only what the branch changed and `--node` narrows to a subtree. The
  JSON packet is paged at 50000 characters (`--max-chars`, `--page`) under `loft-review/1`.
- **`loft check --baseline <revision>` marks each finding `introduced` or `preexisting` and lists
  those the branch `resolved`.** `--fail-on` then gates on introduced findings only. The output
  follows `loft-check/2`, and a base it cannot read is an error of the kind `base`.
- **Two lint warnings, `V2-010` and `V2-011`, report changes to a published decision's history.**
  `V2-010` reports a resolved decision whose meaning changed since it was published; `V2-011` a
  change of state its published state does not allow, or a resolved decision deleted rather than
  retired. Neither refuses a publish.
- **A Feature Group may hold Quality Attributes, for a quality its Features share.** The Format
  stays `loftspec/1` and every existing tree hashes as before, but an older `loft` refuses a tree
  that uses this. The v1 converter carries such a Quality Attribute across.
- **`loft skill install --server <origin>` installs the skill package a server publishes, beside
  `loft-spec`.** It reads `<origin>/.well-known/loft-skill.json` and writes
  `.claude/skills/<name>/` and `.agents/skills/<name>/`, or only those of the hosts `--host`
  selects.
- **`loft skill install --host codex|claude-code|all` chooses the hosts to install for, both by
  default.** Installing for Codex alone leaves Claude Code's files and settings untouched.
- **`--no-plugin` on `loft init` and `loft skill install` writes the skill and leaves
  `.claude/settings.json` alone.** It suits a project that runs a skill built from source rather
  than the released plugin.
- **`loft init` and `loft skill install` end with a setup report, as `next:` lines and as `setup`
  in JSON.** It says whether the project is in a git repository, whether Loft's merge driver is
  registered, whether the `loft` the hooks find is the running version, and how to bring the
  Claude Code plugin to it. The `loft-spec` skill tells the agent to act on it.
- **`loftspec` can edit, check, compare and review a document held in memory, without writing its
  files.** New: `edit` (`find`, `detach`, `insert`, `move_node`), `check::validated`,
  `check::linted`, `check::lint_against`, `diff::compare`, `diff::content_changes`,
  `review::page`, `conflict::settle` and `publish::ReadTree::of_document`; `publish::publish`
  takes the repository state as an option, so it publishes without git.
- **`loftspec::merge::merge_tree` merges three whole `spec/` trees, pairing records by key across
  files.** A record moved on one side and changed on the other comes out once, with the change,
  and every result reads. Each conflict record is named by a derived `ConflictId`. The git merge
  driver still merges one file at a time.
- **`loftspec::codec::own_records` and `own_record` give each record's own view and digest, a
  stable identity of its content.** The digest's domain is `loftspec/own-record/1`; no content
  root, state root or golden vector changes.
- **`loftspec` adds smaller helpers for tools that read, convert or compare many documents.**
  `convert::v1::convert_keyed` converts an export under a document key you name, and
  `ConvertError::kind`, `ExportError::kind` and `Problem::kind` name each error by a stable kind.
  Also new: `bindings::Bindings::record`, `ext::from_json`, `canonical::Digest::from_bytes`,
  `hash::decision_history_hash`, `query`, `Finding::identity` and `DecisionState::outcome`.
- **Four crates are new: `yardlog` and `yardlog-store` for Yard Log, and `loft-common` and
  `loft-ports` beneath the existing ones.** `loftspec` re-exports what moved to `loft-common` where
  it always had it, and the API of `loftspec-store` is unchanged.

### Changed

- **With `--format json`, a read error names the reader's problem in `problem`, and the commands
  that read the tree move to new schema versions.** `problem` is a stable kind such as `syntax`,
  `unknown-field` or `duplicate-key`, beside the `kind` `read`. The new versions are
  `loft-find/2`, `loft-fmt/2`, `loft-reconcile/3`, `loft-render/3`, `loft-status/2`,
  `loft-terms/2` and `loft-verify/2`.
- **A key that leaves the tree keeps its binding, so its labels are never given to another key.**
  `loft fmt` and `loft publish` mark it `departed`; when the key comes back, the publish gives its
  label back and lists it in `givenBack` of the new schema `loft-publish/2`. A retired or
  superseded decision names such a node by its former label. None of this enters a root.
- **A lock may name its `stateView`, and view 2 adds `spec/lint.yaml` to the state root.** A lock
  then proves which lint configuration a state was published with. `loft publish` writes view 2
  for a tree that has the file, so its first publish after upgrading advances the publish sequence
  once. `loft verify` checks each lock under the view it names, so every earlier lock still
  verifies.
- **`loft init` and `loft skill install` write `loft-init/2` and `loft-skill/2`, and pin the plugin
  marketplace to the running `loft`'s release.** The marketplace in `.claude/settings.json` names
  `ref: v<version>`, so a fresh machine installs the plugin of the same version; a rerun after an
  upgrade moves the pin.
- **The `loft-spec` skill asks for fewer approvals, and covers reviews and connected documents.**
  Within a task you asked for, edits of `spec/`, the `loft` checks and commits on the working
  branch need none; a push, a merge into a shared branch, a publish or superseding an accepted
  decision is asked each time. Reviews start from `loft check --baseline` and `loft review --base`,
  and a new reference, "Choosing the next change", plans what to build next.

### Fixed

- **A command event's `time` is the hour of the system clock, so a build or test that fixes
  `SOURCE_DATE_EPOCH` no longer sends events dated to it.**

## 2.3.0-alpha.5 (2026-11-04)

The fifth prerelease of 2.3.0, to try the Yard page in Loft Web's design, the `yard` skill
followed without being asked, `loft skill install --server` and the Yard page on Windows:
`npm install @ask-loft/loft@alpha`, or `cargo install --locked loft-cli --version 2.3.0-alpha.5`.

## 2.3.0-alpha.4 (2026-11-01)

The fourth prerelease of 2.3.0, to try the client side of connected documents (`loft remote`,
a connected `loft publish` and `loft pull`) against a remote you run yourself:
`npm install @ask-loft/loft@alpha`, or `cargo install --locked loft-cli --version 2.3.0-alpha.4`.
No public remote accepts a connected document yet.

## 2.3.0-alpha.3 (2026-10-30)

The third prerelease of 2.3.0, to try an agent's work following its working stage into another
worktree, and the Loft plugin reaching a page server another `loft` started on another port:
`npm install @ask-loft/loft@alpha`, or `cargo install --locked loft-cli --version 2.3.0-alpha.3`.

## 2.3.0-alpha.2 (2026-10-29)

The second prerelease of 2.3.0, to try sessions without the mod on the Yard page, a free-form
answer to every question, and the setup report that ends `loft init` and `loft skill install`:
`npm install @ask-loft/loft@alpha`, or `cargo install --locked loft-cli --version 2.3.0-alpha.2`.

## 2.3.0-alpha.1 (2026-10-28)

The first prerelease of 2.3.0, to try Yard Client under a Team or Enterprise login or managed
settings, a session that continues another after `/clear`, and a main agent's tasks staying
active across its turns: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.3.0-alpha.1`.

## 2.2.1 (2026-10-21)

### Added

- **`loft reconcile` locates a linked test in a `.java` file in its syntax tree, so a Java test
  rewritten after its link was accepted is reported.** It finds a method or a class at any depth of
  classes, interfaces, enums and records, with the annotations and modifiers before it. A Java test
  that was found only as a word before can now report `TR-010` where a part of its file the grammar
  does not parse may cut it short.

## 2.2.0 (2026-10-18)

### Breaking

- **Library: `loftspec`'s document model gains a term list, and its enums gain variants for terms
  and the new rules.** `Document` and `Roots` gain `terms`, `Role` gains `Terms`, `ConflictOwner`
  gains `Term`, `Order` gains `ByText`, and `RuleId` gains `Sh011`, `Lq010` and `Td001` to `Td003`.
  `loftspec::lint::report` holds the term report.

  Migration: set `terms` where you build a `Document` or `Roots`, and handle the new variants where
  you match on these enums.
- **Library: `loftspec::trace` records each test's body and what was found of it.** `Test` gains
  `body` and is built with `Test::new`; `Reconciled` gains `found`; `TraceRule` gains `Tr006` to
  `Tr010`; `FILE_FIELDS`, `LINK_FIELDS` and `TEST_FIELDS` are slices; `TestFiles` gains `tests`,
  which gives a `ParsedFile`. `TraceRule`, `Test`, `Reconciled` and the new `ParsedFile`,
  `LocatedTest`, `Lines`, `ParseError`, `Found` and `Untracked` are `#[non_exhaustive]`.

  Migration: build a `Test` with `Test::new`, use `FILE_FIELDS`, `LINK_FIELDS` and `TEST_FIELDS`
  as slices, and add a wildcard arm where you match on `TraceRule`, `Found` or `Untracked`.

### Added

- **`loft status [--base <revision>]` reports where the tree stands, for an agent host that may
  run it every few seconds.** It gives the lock's publish sequence, time and state root, the
  first root of the tree that differs, the branch, uncommitted paths under `spec/` and a stopped
  merge or rebase; with `--base`, the nodes added, changed and removed since that revision. It
  writes nothing, exits 0 whatever it finds and sends no command event. Its output follows the
  schema `loft-status/1`.
- **The Claude Code plugin shows a Loft status pane in a project that holds `spec/`.** It shows the
  checks with the next step, the nodes the branch changed, the criteria it touched that still lack a
  reviewed test, the file the agent is writing, and a status-line entry. `/loft-status
  [<revision>|auto]` opens it; the settings `baseBranch` and `loftCommand` choose the base and the
  command that runs `loft`, which must have `loft status`.
- **`loft reconcile` locates each linked test in its file's syntax tree for Rust, TypeScript, TSX,
  JavaScript, Python and Go.** It records each located test's digest, the SHA-256 of its tokens
  without comments, as the test's `body` in the trace file, so a test rewritten after its link was
  accepted is reported. What a formatter changes, such as whitespace, a trailing comma or a comment,
  does not count. Accepting a link records its tests' bodies, and any accept records the bodies
  still missing, so `--accept-stale` adopts them in a reviewed project.
- **`loft reconcile` gains five rules, `TR-006` to `TR-010`, about how each linked test now reads.**
  `TR-006` (warning) reports a test whose digest differs from its `body`; `TR-007` (info) a test
  found only as a word; `TR-008` (info) a backticked literal in a node's name that none of its tests
  holds; `TR-009` (warning) a test with a recorded body now found only as a word, as after a rename;
  `TR-010` (warning) a test the grammar may have cut short, whose link cannot be accepted until the
  file parses there.
- **A specification can define its concepts in an optional term list, `spec/terms.yaml`.** Each term
  has a `name`, a `definition` and the `aliases` the prose should not use for it. The content view,
  the JSON export (`terms`) and the Markdown projection (a Glossary) show it; a document without
  terms keeps its roots. An older `loft` refuses a tree with `spec/terms.yaml`, so everyone on a
  project needs this release once it adds one.
- **`LQ-010` and `SH-011` (warnings) hold the prose and the term list to each other.** `LQ-010`
  reports an alias of a term in a node's name, statement or body; `SH-011` reports a name or alias
  that two terms carry, or an alias equal to its own term's name. A project without terms sees
  neither.
- **`loft terms [--format json]` prints groups of names that may denote one concept, for the user to
  settle in the term list.** `TD-001` finds one qualifier before nouns of one noun group ("audit
  entry", "audit row"), `TD-002` one name written as one word and as two, and `TD-003` a phrase with
  an abbreviation and in full. It also lists the subjects of each Product's statements. It writes
  nothing, exits 0, and `loft check` never runs these rules. Its output follows the schema
  `loft-terms/1`.
- **`spec/lint.yaml` configures `TD-001` to `TD-003` like the lint rules.** Its new options
  `nounGroups` and `pairs` are named groups of words, edited by `replace`, or by `extend` and
  `remove`.

### Changed

- **`loft init` and `loft skill install` enable the Claude Code plugin `loft@ask-loft` in the
  project's `.claude/settings.json`.** Claude Code then offers the plugin to whoever trusts the
  project. Every other entry is kept, an entry the file already sets wins (an opt-out included), and
  a file that is not a JSON object is left alone with the entries to add by hand. `--no-skill`
  leaves the file out.
- **Both plugin marketplaces are now named `ask-loft`.** Install with `/plugin install
  loft@ask-loft` in Claude Code and `codex plugin add loft@ask-loft` in Codex.
- **The trace file's format is now `loft-trace/2`, which adds each test's `body`.** A `loft-trace/1`
  file is still read and is rewritten at the next accept. An older `loft` refuses `loft-trace/2`, so
  everyone who reconciles a project needs this release.
- **`loft reconcile --format json` writes the schema `loft-reconcile/2`.** It adds the rules
  `TR-006` to `TR-010`, `recorded`, the number of bodies recorded, and `tests`, each linked test's
  node, file and name, whether it was located and the lines of each location.
- **The `loft-spec` skill reads the term list before writing and runs `loft terms` after.** It puts
  each group to the user and records the answer.

### Fixed

- **`loft reconcile` finds a test file whose path steps up and back inside the project, such as
  `tests/../tests/a.rs`.** A test name is found as a whole word where it overlaps part of a word,
  and a path that names something other than a regular file, such as a named pipe, is `TR-004` at
  once instead of waiting on it.

## 2.1.0 (2026-10-15)

### Breaking

- **Library: a conversion's sidecar is now a `loftspec::convert::SidecarFile`, its name with its
  bytes.** `Imported::sidecar` is one and `FileStore::import` takes one; the v1 sidecar's name moves
  from `loftspec_store::fs::SIDECAR` to `loftspec::convert::v1::SIDECAR`.

  Migration: pass a `SidecarFile` to `FileStore::import`, and import `SIDECAR` from
  `loftspec::convert::v1`.
- **Library: node records gain `ext`, and the state roots an extensions root.** `Details` and
  `Section` gain `ext`, `Roots` gains `extensions` and `Domain` gains `Extensions`; `loftspec::ext`
  holds the value model and `loftspec::names::Namespace` the namespace.

  Migration: set `ext` where you build a `Details` or `Section` and `extensions` where you build
  `Roots`, and handle `Domain::Extensions` where you match on `Domain`.
- **Library: `loftspec_store::fs`'s file functions return and take new types.** `write_outputs`
  returns a `WrittenOutputs`, the paths it wrote and those it left unchanged; `read_project` fails
  with a `StoreError`, which gains `NotText`; `write_projection` takes the projection by value. The
  OpenSpec conversion and render findings are each a `loftspec::report::InfoFinding` of their own
  rule.

  Migration: read the paths from `WrittenOutputs`, handle `StoreError::NotText`, and pass the
  projection to `write_projection` by value.

### Added

- **`loft import openspec [<dir>]` converts an OpenSpec project's main specs into `spec/`.** It
  reads `openspec/` by default, names the Product after the directory that holds it or `--product`,
  keeps OpenSpec names and metadata under `ext.openspec`, and writes `openspec-sidecar.json` with
  each node's source. Changes, `config.yaml`'s `context` and departures from OpenSpec's grammar are
  reported as `OS-001` to `OS-015`, with how many `V2-007` warnings `loft check` will give and the
  `spec/lint.yaml` entry that lowers them. Its output follows the schema `loft-import-openspec/1`.
- **`loft render --openspec <dir>` writes the specification as an OpenSpec directory's main specs.**
  It writes `loft-render-map.json` beside them, naming the node of each requirement and scenario,
  and prints the findings `OR-001` to `OR-012`. It refuses a directory that already holds files
  unless `--force` is given, a symbolic link on the way to a file it writes, and a directory under
  `spec/`. An imported project renders back to the specs it was read from.
- **Every node record may hold `ext`, the data a tool keeps on a node under its own namespace.** It
  holds text, integers, `true` and `false`, lists and mappings. No lint rule reads it, only the JSON
  export shows it, a merge treats it as one value, and it never makes a trace link stale. A document
  in which no node carries `ext` keeps its state root; `loft` 2.0.4 or earlier refuses a tree that
  uses it.
- **Library: `loftspec` and `loftspec-store` gain OpenSpec reading and rendering, and a count of one
  rule's findings.** `loftspec_store::openspec::read_project` reads an OpenSpec directory,
  `loftspec::convert::openspec::layout` names its parts, `loftspec::render::openspec::openspec`
  renders the projection with its render map and findings, `EarsForm::render_with_modal` writes a
  statement with another modal word, and `loftspec::lint::count_body_rule` counts the findings of
  one lexical rule that reads bodies only, such as `V2-007`.

### Changed

- **The `loft-spec` skill has a workflow for adopting an OpenSpec project.** It covers the import
  findings that ask for work, the `V2-007` entry for the adoption period, Components, criteria
  rewritten as checkable sentences, placeholder Purposes, Decisions and Constraints lifted from the
  project, and a projection kept with `loft render --openspec`.
- **`loft render` writes the schema `loft-render/2`, and the command event is now
  `loft-telemetry-event/2`.** `loft-render/2` adds `removed` and `findings`; the event's `command`
  may be `import openspec`.
- **A `V2-002` finding names the EARS form that a statement stored as text follows.** A sentence
  such as "The writer SHALL write keys." follows the ubiquitous form by its words, so `LQ-007`
  accepts it, but it is stored as text; its finding now carries the form's name. A sentence that
  follows no form keeps the finding without one.

### Fixed

- **The JSON output of `loft import v1` names each file of the tree at its path from the root.** It
  used to name `spec/` twice, as `spec/spec/categories.yaml`.
- **`loft render` refuses a projection under `spec/` given as an absolute path or in another letter
  case.** It used to refuse only a relative path in the tree's letter case.

## 2.0.4 (2026-10-14)

### Breaking

- **Library: `loftspec`'s API changes for tag conversion, merging and the new lint rule.** `RuleId`
  gains `V2009`; `ConvertError::Tag` gives way to `UnderivableTag` and `TagCollision`;
  `Problem::ListedByTwoGroups` names its groups; `VocabularyEntry.name` is a `String`; `V1Sidecar`
  gains `tag_names`; `write_sites` is new; `MergeError` gains `Unplaced` and `Problem` gains
  `MovedAndChanged`.

  Migration: match `UnderivableTag` and `TagCollision` instead of `ConvertError::Tag`, handle the
  new variants of `RuleId`, `MergeError` and `Problem`, and read `VocabularyEntry.name` as a
  `String`.

### Added

- **`loft reconcile` checks `loft.trace.yaml`, which links each criterion, and each `proved`
  Constraint and Quality Attribute, to its tests.** Each link names tests by file and name, with the
  content hash its node had at its last review. `TR-001` to `TR-005` report an unlinked node, a link
  never reviewed, a link reviewed before its node changed, a test not found in its file, and a link
  whose node is gone or out of scope. No test is run. `--fail-on` gates CI; `--accept <key|label>`
  and `--accept-stale` record a review. No publish writes the trace file.
- **`V2-009` (info) reports Markdown in a body outside the Format's subset.** The subset is
  paragraphs, lists, code spans, fenced code blocks, emphasis and links; raw HTML, a block quote, a
  table, an image and the like are reported at their first body line.
- **`loft` sends one pseudonymous command event per run of its main commands, on by default.** The
  commands are `check`, `find`, `fmt`, `import v1`, `init`, `publish`, `reconcile`, `render`, `skill
  install` and `verify`; the event goes to `https://askloft.ai/api/telemetry` after the output,
  within 500 milliseconds. A notice before the first event says what is sent. `loft telemetry
  off|on|status` or `LOFT_TELEMETRY=off` switches it off; `schemas/telemetry-event.json` lists every
  field.
- **`loft` checks for a newer release at most once a day and tells of it, with the way to update, on
  a later run.** `loft update-check off|on|status` and `LOFT_UPDATE_CHECK=off` switch it off.
- **`loft record-install npm|cargo|release-binary` records how `loft` was installed.** The npm
  package runs it from a `postinstall` script that never fails an install; without a record, `loft`
  infers the way from where it lies.

### Changed

- **`loft import v1` converts a v1 tag whose name is not a v2 tag name, such as "MCP tool", to one
  that is, `mcp-tool`.** A name that derives nothing, or two names that derive one, stop the
  conversion naming them. The sidecar keeps each changed name under `tagNames`.
- **`loft merge-driver` writes a new `parent` conflict where the two branches put a record at
  different parents.** The record stays at its base parent, or where `ours` put it, with each side
  naming the parent's key; so does each record of a cycle the two branches' moves would make.
  `parent` is reserved beside `conflicts`, `position` and `record`.
- **An error or finding that names two sites in one file names the file once, and a Feature listed
  by two Feature Groups is one error naming both.**
- **The `loft-spec` skill gains the reference `reconciling.md` and ends a change by linking its
  tests.** Its format reference describes every record kind with its fields and names every command
  that writes each file. `loft skill install`'s listing-budget refusal names the combined length and
  the limit.
- **This repository traces its own criteria, CI and the release check run `loft reconcile --fail-on
  warning`, and CI builds `loftspec` with its `rust-version`.**

### Fixed

- **A command whose standard output is closed early, as by `loft reconcile | head -1`, no longer
  panics and exits 101.** It skips the rest of its output and exits as it would have; any other
  failure to write standard output exits 1 with its message on standard error.
- **`loft merge-driver` merges each record by its key wherever each branch holds it, so a moved
  record is written once, with the other branch's edits.** It used to stay at its old parent with a
  `record` conflict, appear twice, or lose a deletion made in the other branch. Renaming a tag next
  to one the other branch deleted no longer keeps the deleted tag.
- **A merge keeps a record or an assessment that one branch deleted and the other changed, with a
  conflict.** A record is kept as the other branch wrote it, with a `record` conflict, also when the
  other branch moved it or the merge keeps a record beneath it. An assessment keeps its base value
  with a conflict over `assessments`; it used to be dropped silently.
- **A merge in which one branch changed a record's kind no longer panics in a debug build.** The
  record takes the new kind and the fields both kinds define merge; an edit to a field the new kind
  lacks is dropped, and where the new kind cannot hold a record kept beneath it, the change of kind
  is dropped instead.
- **A merge input that carries a key twice is refused as unreadable, naming both sites, and a merge
  whose result would carry one twice writes nothing.** A key carried twice because one branch moved
  a record to another file and the other changed it is reported as a record moved in one branch and
  changed in the other.
- **A publish that settles a key which lost its live label never gives out one of its withdrawn
  labels again.**
- **A failed `loft skill install` leaves the skill directory as it was, with no temporary directory
  beside it.**

## 2.0.3 (2026-10-14)

### Changed

- **`loft init` and `loft skill install` ask for the skill directories they wrote to be committed,
  so every clone's coding agents have the skill.** The `loft-spec` skill commits them with
  `.gitattributes` when it starts a document.
- **The `loft-spec` skill keeps what the product leaves out of scope out of Constraints and
  criteria.** It records it in a decision or in the body of the node it bounds.

### Fixed

- **The npm packages run again: on 2.0.2, `npx loft` failed with `EACCES` because the binaries
  lacked their execute bit.** The release now runs `loft` from the packed tarballs and publishes
  those tarballs. npm 2.0.2 is deprecated.

## 2.0.2 (2026-10-14)

### Breaking

- **Library: `loftspec`'s `Product` gains `constraints`, and three enums gain variants and become
  `#[non_exhaustive]`.** The record kinds, scalar shapes and read problems gain variants, and a
  reference scalar names its `Target`. `loft-cli` 2.0.1 still builds against this release.

  Migration: set `constraints` where you build a `Product`, and add a wildcard arm where you match
  on the record kinds, scalar shapes or read problems.

### Added

- **A Product may hold Constraints, for a rule the whole product keeps.** The v1 converter carries a
  Constraint under a Product across. An older `loft` refuses a document that uses this.
- **`loft fmt` turns a reference written by name (`name: "…"`) into its target's key, so an accepted
  decision can be written in one pass.** It finds an option by title, a driver by label, a decision
  by title, a Requirement by its statement and any other node by its name.
- **`loft find <query>` prints the key, label, kind, file and name of each matching node or
  decision.** It matches a label, slug or key equal to the query, or a name that contains it.

### Changed

- **`loft fmt` drops the label binding of a deleted node, which `loft check` refused before, and
  reports each binding it drops.** The counters keep the label from being allocated again, and a
  retired or superseded decision's reference to the deleted node becomes its former label.
- **`LQ-009` matches a hyphenated tag such as `event-details` only in its hyphenated form, a
  recorded divergence from v1.**
- **`loft init` suggests `loft merge-driver --install` in a git repository that has not registered
  the driver, and putting the project under git outside one.** `loft merge-driver --install` asks to
  commit `.gitattributes` when it writes it.
- **The `loft-spec` skill finds `loft` through npm's runners, asks before `git init` and installs
  the merge driver.** It keeps interviewing until no answer would change the outline, keeps open
  questions out of `spec/`, writes decisions in one pass by name, corrects an unpublished decision
  in place and supersedes a published one only after asking.
- **The README describes how to work, writing the specification with an agent and reading what it
  wrote.** It installs from crates.io with `--locked`, so that the dependencies are the ones
  released together.

## 2.0.1 (2026-10-13)

### Added

- **`@ask-loft/loft` on npm runs prebuilt `loft` binaries for macOS, Linux and Windows on x64 and
  arm64.** Its launcher has no install script.
- **Each release is published from its tag to crates.io and npm, with the binaries attached to a
  GitHub release.** It publishes after the maintainer's approval, by Trusted Publishing.

## 2.0.0 (2026-10-13)

The first public release. Version 2 because it succeeds the format of Loft v1, whose exports `loft
import v1` converts.

### Added

- **The Loft Specification Format, `loftspec/1`, writes a specification as a `spec/` tree of YAML
  files in a git repository.** It holds Products, Feature Groups, Features, Requirements in EARS
  forms with their acceptance criteria, Components, Constraints, Quality Attributes and architecture
  decisions.
- **Every node carries a key, and publishing gives nodes labels such as `RQ-12`.** Aliases and
  withdrawn labels are kept in `spec/labels.yaml`.
- **Canonical hashing, `sha256-jcs/1`, gives content, binding and state roots, which
  `loft.lock.json` pins.**
- **Structural, language and writing rules, a three-way merge over keys, and the settling of two
  publishes that meet.** The rules include a compound criterion (`V2-005`), an oversized Requirement
  (`V2-006`), an obligation in a body (`V2-007`) and an article before a proper name (`V2-008`); the
  merge writes typed conflict records.
- **The `loft` command line: `init`, `fmt`, `check`, `render`, `import v1`, `publish`, `verify`,
  `merge-driver` and `skill install`.** `merge-driver` takes `--install`, and `--command` for a
  `loft` started by a dev-dependency launcher.
- **`--format json` on every command, each document described by a schema under `schemas/` at
  version 1.** Every document carries `schema`, `outcome` and `errors`; on an error it holds only
  those. Exit codes are 0 on success, 1 on an error, a refusal or a failed check, and 2 on a usage
  error.
- **The `loft-spec` agent skill teaches a coding agent to write, change and review a specification
  with `loft`.** It is a short router with a reference for each workflow, whose examples run as
  tests. `loft init` writes it for Claude Code and Codex beside `spec/` unless `--no-skill` is
  given, and `loft skill install` writes it into any project.
- **A `loft` plugin for each host, in this repository's own marketplaces.**
