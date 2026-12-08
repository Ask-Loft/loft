# Loft Specification Format agent guide

This repository is the open home of the Loft Specification Format and its reference
implementation: the `loftspec` library, the `loftspec-store` stores and the `loft` command line.
It is Apache-2.0 and public from release 2.0.0; nothing in it is confidential.

## Normative contract

The contract is this repository's own specification in `spec/`, written in the Format's text
form. When code and `spec/` disagree, `spec/` wins unless the task explicitly changes the
contract.

The normative state is the one `loft.lock.json` pins: the state root of `spec/` at the last
publish on `main`, which `loft verify` recomputes and CI checks there. Edits to `spec/` on
`develop` and on feature branches are candidates that the next publish makes normative.

- Change `spec/` in the same pull request as the code, in a commit of its own before the code that
  meets it; the branch check (`plant-branch-rules`) holds both.
- Write new nodes without keys and run `loft fmt`, which mints them. Labels (`RQ-12`, `AC-40`)
  are allocated only by `loft publish` on `main`; a node added since the last publish has a key
  and no label.
- Create a decision in the state that is true: `proposed` while the choice is open, `accepted`
  once it is made.
- Keep `loft fmt --check` and `loft check --fail-on warning` clean; CI runs both.
- `loft render` writes `docs/spec.md` and `docs/spec.json` on demand. They are never committed
  and never normative.
- Plans and authoring records are kept outside this repository.

## Agreement with v1

Loft v1 implements the same structural and language rules (`SH-*`, `LQ-*`), EARS forms and label
rules, and this repository leads them (the accepted decision ADR-19). Change shared behavior
through `spec/`. An intended difference from v1 is an entry of `testdata/v1/divergences.json` in
the same pull request, naming its rule, condition, direction and the criteria or decisions in
`decidedBy`. `crates/loftspec/tests/interop/v1/parity.rs` compares loftspec with `v1-lint.json`
and `v1-ears.json` beside each public v1 export under `testdata/v1/`. Only a v1 implementation
writes those files, and `outputs.rs` beside `parity.rs` holds each to its SHA-256 in
`testdata/v1/outputs.sha256`. When v1's output changes, the files are rewritten from v1 after
`spec/` adopts the change, or v1 reverts it, and their sums are recorded with them in a commit of
their own, which the branch check holds.

## Repository layout

- The crates stand in two columns over two shared layers. The Format is `loftspec` over
  `loftspec-store`; Yard Log is `yardlog` over `yardlog-store`. Neither model depends on the
  other model, and neither store on the other store. Beneath both models lies `loft-common`,
  which performs no I/O; beneath both stores lies `loft-ports`, which does.
- `crates/loft-common` owns what the formats share: the reader and writer of the strict YAML
  subset, the `Key` type and the UTC `Time`. It performs no I/O and depends on no other crate of
  the workspace. `loftspec` re-exports each of them, so that its callers never name
  `loft-common`: the reader and writer as `loftspec::base::yaml`, `Key` from `loftspec::identity`
  and the time as `loftspec::change::publish::PublishedAt`.
- `crates/loftspec` owns the document model, identity, the canonical byte form, hashing, the
  merge engine, the publisher and the conversion from the v1 export. It performs no I/O and
  depends on no store.
- `crates/loft-ports` owns the machinery both stores share and that knows no document: the
  journaled save over plain paths into a journal directory its caller names, the runner through
  which Loft reaches git, and the clock. It depends on no model and no store.
- `crates/loftspec-store` owns the `DocumentStore` trait, its memory and file implementations and
  the port to git. Every write of the tree, or of a file beside it, goes through one journaled
  save (`journal::save`), whose journal lives in `.loft/save/` beside `spec/` while it runs; a
  command opens the tree through `FileStore::open`, which first finishes or discards an
  interrupted save. Never write a file of the Format any other way. The trait holds only what the
  CLI needs: load, save and roots.
- `crates/yardlog` owns Yard Log's model: its records and keys, the rules a write is held to,
  its canonical YAML and the merge of two copies. It performs no I/O and depends neither on
  `loftspec` nor on a store.
- `crates/yardlog-store` reads and writes each branch's Yard Log under `.yard/<branch>/` through
  `loft-ports`' journaled save, one write at a time under a lock in git's own directory for the
  worktree, and keeps the machine's state in `~/.yard/`. It reaches git only through
  `loft-ports`.
- `crates/loft-cli` is the `loft` binary and owns nothing the library could own.
- `crates/software-plant` is the Software Plant: simulators of the external systems Loft depends
  on, for tests only. It is never published and never a dependency of a published crate.
- `crates/plant-quality-gate` is the quality gate, `cargo gate`, a part of the Software Plant: it
  runs the checks CI runs on every branch and pull request, in full or focused on a branch's
  changes. It reaches
  git through `loft-ports` and runs the developer's toolchain as CI does. It is never published
  and never a dependency of a published crate.
- `crates/plant-fixture-cache` builds a costly test fixture once and shares it between test
  processes, on disk under the build's target directory; nextest runs each test in a process of
  its own, so a fixture kept in a `OnceLock` is built again by every test. Share such a fixture
  through `plant_fixture_cache::cached`, never a `OnceLock`. It is never published.
- `crates/plant-unused-exports` is the unused-exports check, `cargo run -p plant-unused-exports`:
  it reads rust-analyzer's indexes of the workspace for Linux, Windows and macOS, written under
  `target/unused-exports/`, and reports each item that `loft-common`, `loft-ports`, `yardlog`,
  `yardlog-store` or a Plant crate exports and no code, tests included, refers to. Use such an
  item or remove it. `loftspec` and `loftspec-store` are public libraries
  and stay out of it. It is never published.
- `crates/plant-branch-rules` is the branch check, `cargo run -p plant-branch-rules`: it reads,
  through git, the commits a branch adds since its merge base with `develop` (or
  `origin/develop` where no local `develop` exists), a pull request's base in CI, or `--base`,
  and reports each that breaks a rule of the history. It reads each branch the history merges on
  its own, so a pull request that integrates many branches is read as those branches. It is never
  published.
- None of these ever depends on a crate of the private Loft server. That boundary is the license
  boundary.
- Identifiers are typed domain IDs — `ProductId`, `FeatureGroupId`, `FeatureId`,
  `RequirementId`, `CriterionId`, `ComponentId`, `ConstraintId`, `QualityAttributeId`,
  `SectionId`, `DecisionId`, `OptionId`, `DriverId`, `ConsequenceId`, `TagId`, `CategoryId` — and
  references by name are typed (`TagName`, `CategoryName`); never a plain string or one shared
  key type. Every typed ID wraps the element's key and serializes as it, so the files, views and
  digests are unchanged by the types. A kind change keeps the key through an explicit
  conversion. Prose (names, bodies, statements) stays text.
- `crates/loft-cli/skill/loft-spec/` is the source of the `loft-spec` agent skill: `SKILL.md`,
  a router whose frontmatter holds only `name` and `description`; `references/`, one workflow
  each; and `agents/`, each host's adaptation (`openai.yaml` for Codex; a frontmatter fragment, a
  route bullet and a host reference under `claude/` for Claude Code). `loft` embeds it, and
  `crates/loft-cli/src/project/skill/` composes one package per host, which
  `loft skill install` and `loft init` write into a project.
- `plugins/claude/loft/` and `plugins/codex/loft/` are the plugins, each holding its host's package
  under `skills/loft-spec/`; `.claude-plugin/marketplace.json` and
  `.agents/plugins/marketplace.json` list them. The Claude Code plugin also holds the Loft mod, one
  hooks module written by hand that runs Yard Client: `hooks/register.tsx` registers the hooks it
  records events with around Claude Code's own, `loft.ts` runs `loft` and the pure `model.ts` reads
  what it prints, and Yard Client lies in `hooks/adapter/`. Its state contract is `types/index.d.ts`
  and its tests are `tests/`, written with Claude Code's test kit. It learns of the tree and of Yard
  Log only from `loft … --format json` (the accepted decision "Yard Client is a mod over loft"), and
  reaches the page server only to post its events. Beside `skills/loft-spec/` it holds the composed
  `yard` skill, `skills/yard/`, for the Claude adapter. CI runs `claude plugin validate
  plugins/claude/loft` and `claude plugin test plugins/claude/loft` under a pinned Claude Code; run
  both after a change to the mod, and type-check it with TypeScript once a session has loaded the
  plugin and written its types. Where Claude Code's built-in guard loads (managed settings, or a
  Team or Enterprise login), it runs no hook of a user's mod on a `classic.` event,
  `session.compact` or the prompt's events, so the mod hooks none of them (the accepted decision
  "Claude Code's guarded events reach Yard Client through command hooks";
  `tests/project/plugins/mod.rs` fails on one). The plugin's `hooks/hooks.json` runs `loft yard
  claude hook`, in `crates/loft-cli/src/yard/hosts/claude/`, for those events instead: the session's
  and a subagent's context, the hand-off of a session after `/clear`, plan mode, compactions and the
  page's decision of a plan.
- The Codex plugin holds native command hooks in `plugins/codex/loft/hooks/hooks.json`, calling
  the adapter in `crates/loft-cli/src/yard/hosts/codex/`. It reaches Yard Log through JSON
  commands; its native hook command returns Codex wire output by default and a Loft envelope with
  `--format json`. Codex owns the background worker's lifetime. Test it with the focused
  `yard::codex` suites; the ignored `real_codex_hooks` contract uses Codex 0.164.0, Python 3 and
  a loopback model fixture, never a paid API. Its skill is composed beside `loft-spec` too.
  Its root manifest uses Codex's native fields without `$schema`: Codex 0.164.0 ignores hooks
  in schema-declared Agent Plugins manifests. The installed-plugin contract verifies activation.
- `crates/loft-cli/yard-page/` is the Yard page, browser-native modules and CSS with no build
  step, which `loft yard serve` embeds and serves; each file is also listed in `ASSETS` in
  `crates/loft-cli/src/yard/serve/assets.rs`. Mermaid is vendored there as
  `vendor/mermaid.min.js.gz` only, at the version its `README.md` pins;
  `scripts/vendor-mermaid.sh` refreshes it. Its tests are in `crates/loft-cli/yard-page-tests/`:
  after `npm ci` there, `npm test` runs them in a DOM emulator and `npm run types` type-checks
  the page, and CI runs both. The browser suite drives the page in a real browser and runs on
  demand only, after `npx playwright install chromium`:
  `cargo nextest run -p loft-cli --run-ignored only -E 'test(/yard::page::browser::/)'`. Run it
  after a change to the page or the page server, and before a release.
- Yard Log is kept under `.yard/<branch>/` in a tree, committed with the work unless the
  repository ignores `.yard/`, as this one does. What belongs to the machine, not the branch,
  lies in `~/.yard/`: the page server's `server.json`, its lock and stop request, the trees it
  serves, each session's events, when each session was last heard, the revision each agent last
  read, the sessions that continue others, the worktrees each session wrote Yard Log in and its
  main agent's directory, by which an agent's work follows its working stage into another
  worktree, the control token, and in `claude/` the Claude hook's hand-offs, each session's
  last permission mode and each agent's last answer to whether `spec/` holds a change.
  `LOFT_YARD_HOME`, an absolute directory, takes the place of `~/.yard/`;
  a relative or empty value is ignored.
- `scripts/yard-dogfood.sh` runs this worktree's `loft` and plugins beside the installed ones:
  `claude` and `codex` start a session on them, and `desktop <project>` (`--undo` to reverse)
  switches one project's Claude Code sessions, Claude Desktop's included, through
  `scripts/yard-dogfood-desktop.py`. Its `loft` keeps the machine's files in `~/.yard-dogfood/`
  through `LOFT_YARD_HOME`, with a page server of its own on port 7412.
- `npm/loft/` is the launcher of the npm package `@ask-loft/loft`, which runs the prebuilt `loft`
  of the platform it is installed on. A release packs it, and one package per platform, into
  tarballs with `scripts/npm-packages.sh`, and runs `loft` from them with `scripts/npm-smoke.sh`;
  `crates/loft-cli/tests/release/npm.rs` tests all three.
- `spec/` is the specification. `changes/` holds the change files of what no release has carried
  yet. `schemas/` holds the JSON schema of each command's output.
  `testdata/` holds synthetic fixtures, the golden vectors under `testdata/golden/` and the v1
  exports the converter is tested on.

## Commands and their output

Every command exits 0 on success, 1 on an error, a refusal or a failed check, and 2 on a usage
error. With `--format json` it prints one JSON document on standard output, and human-readable
text goes to standard error only.

- Every document carries `schema`, `outcome` and `errors`. `outcome` names the result in words,
  including each result that exits 1 without an error (`failed`, `drift`, `conflicted`,
  `mismatch`). A command that stops on an error has the outcome `error`, and its document then
  holds only those three fields. `crates/loft-cli/src/json.rs` builds both shapes (`result`,
  `failure`); build every document through it.
- Each command has one schema, `schemas/<command>.json`, that names its version and states the
  result shape and the error shape with `oneOf`. A change to a command's output changes its
  schema in the same commit; once released, that change is a new version of the schema.
- A new command needs its Feature in `spec/`, with the tag `reads-tree` if it reads the tree and
  `writes-tree` if it writes a file of the Format; an entry in
  `crates/loft-cli/tests/common/commands.rs`; and its schema. The suites `reads_tree`,
  `writes_tree` and `schemas` of `crates/loft-cli/tests/rules/` then hold it to every shared rule,
  and fail until each of those is in place.

## The agent skill

- Change the skill only in its source, then run `scripts/package-skill.sh` to rewrite the plugin
  packages; it runs the hidden `loft skill package`, which composes every package from the sources
  `loft` embeds, and `loft skill package --check` names each file that differs. Never edit a package
  under `plugins/` by hand: `crates/loft-cli/tests/project/plugins/mod.rs` fails while a package
  differs from the composition, or a manifest's version from the version of `loft`.
- This repository exposes that source to Codex through the relative link
  `.agents/skills/loft-spec` to `../../crates/loft-cli/skill/loft-spec`. Keep the link; never
  replace it with a copy. Before editing `spec/`, load the source skill's router and the
  references it selects. The installer preserves this link and the packager checks it.
- `SKILL.md` and the references name no host; whatever is particular to a host lies under
  `agents/`. A new source file is also listed in `SOURCE` in
  `crates/loft-cli/src/project/skill/mod.rs`, or in `YARD_SOURCE` for the `yard` skill.
- Every YAML block of a reference is marked: `path=` blocks form the reference's example tree, which
  passes `loft check --fail-on warning`; a `rule=` block is a wrong example that raises its rule and
  no other warning; a `fragment` is shown and not run. The lint guide describes every rule the
  linter defines. `crates/loft-cli/tests/project/skill/mod.rs` holds the source to these rules and
  to each reference's opening and contents.
- The `yard` skill's shared source under `crates/loft-cli/skill/yard/` names no host or native tool.
  Its `SKILL.md` holds what every session needs and links each file of `references/` with when to
  read it. Each host's adaptation lies at `agents/<host>.md`, and its situational text in
  `agents/<host>/`: a file named as a shared reference is appended to it, any other is a reference
  of the host's own. Change those sources and run `scripts/package-skill.sh`; never edit the plugin
  package by hand. `loft skill package` composes each plugin's `skills/yard/`, the shared `SKILL.md`
  followed by the adaptation with the references beside it, and refuses a package whose `SKILL.md`
  and references do not link one to one. `crates/loft-cli/tests/yard/agents/skill.rs` and
  `yard/codex/skill.rs` hold it to that composition, its `SKILL.md` to at most 500 lines, to naming
  exactly the adapter's tools and to each habit its Feature states. Only hosts with a Yard adapter
  receive a Yard package; `loft skill install` continues to install the specification skill alone.
- The Codex plugin also carries the `yard-page` skill, whose one source is
  `crates/loft-cli/skill/yard-page/SKILL.md`, listed in `YARD_PAGE_SOURCE`: it has the agent run
  `loft yard page` and relay its words, since Codex offers a plugin no command of its own. The
  packager writes it into the Codex plugin alone; change its source and run
  `scripts/package-skill.sh`.

## Software Plant

Loft depends on systems outside it: git, which tells the publisher the current branch, whether
`spec/` has uncommitted changes and whether a merge or rebase is stopped; the clock, which
dates a publish; a connected document's remote, with the authorization server that admits to it;
and the person's web browser, which a sign-in opens. Each is a root Component with the boundary `external` in `spec/`, and Loft
reaches it through one port with one real adapter; `loftspec-store` reaches git only through its
repository port. Tests never reach an external system directly and never through a hook in a
shipped binary. The only switches a shipped binary reads for a simulator are its standard and
named environment variables (`SOURCE_DATE_EPOCH`, `LOFT_CLOCK`, `LOFT_TELEMETRY_ENDPOINT`,
`LOFT_UPDATE_ENDPOINT`, `LOFT_REMOTE_ENDPOINT` with `LOFT_REMOTE_TOKEN`, and `BROWSER`), and each changes only where its port takes its answers. Tests put a
simulator from the Software Plant in front of the unchanged binary under test:

- **git**: `software_plant::GitScenario` scripts a repository: its prefix, its branch or a
  detached HEAD, its porcelain status, its local configuration (a `config` call sets it for the
  calls after it), a merge or rebase stopped on a conflict with the commit it merges or replays,
  the lock each revision holds and the unmerged index entries, and the version each launcher
  command prints when git runs it through the shell. It also scripts the failures Loft
  anticipates: outside a repository, and a scripted git error. `install` writes the scenario into
  the scratch directory, and `Installed::apply` gives a `Command` a search path whose only `git`
  is the simulator. Any call the simulator does not answer exits 2 naming the call, so Loft
  cannot come to depend on git behavior nobody modeled.
- **the clock**: the clock port tells the time and waits. `software_plant::Clock` sets
  `SOURCE_DATE_EPOCH`, which `loft publish` reads as its publish time and the command event as
  its hour, fixed or stepping between runs. `Clock::…().passing()` also sets `LOFT_CLOCK=passing`,
  under which a wait returns at once and moves the run's time on by its length, so a run that
  waits minutes ends in milliseconds; every other scenario clears it.
- **the telemetry collector**: `software_plant::Collector` serves the collector's wire contract
  on a loopback port (accepting, failing with a status, silent, or a refused port) and records
  the requests and the events it accepted.
- **GitHub's releases**: `software_plant::ReleaseFeed` answers the latest-release request on a
  loopback port with a release, a draft, a prerelease, an error, a rate limit or silence, and
  counts the requests.
- **the remote**: `software_plant::remote::Remote` serves a connected document's wire contract
  on a loopback port from a `RemoteScenario`: the states and drafts it holds, how it answers a
  create, an import or a publish, its problem documents and `Retry-After`, and silence or a
  refused port. The same server is the authorization server: its metadata, registration, an
  authorization endpoint that consents or refuses, and a token endpoint that exchanges a code
  under PKCE and rotates, refuses or lapses a refresh. It records every request. A test reaches
  it with `LOFT_REMOTE_ENDPOINT` and `LOFT_REMOTE_TOKEN`, which bypass the sign-in, or signs in
  to it as a person would; `tests/common/remote/signed_in.rs` and
  `tests/common/remote/connected.rs` hold the harness.
- **the web browser**: `software_plant::BrowserScenario` installs a program that a test names
  in `BROWSER`. Visiting, it requests the address it is given and follows each redirect, as a
  person who consents does; absent, it fails as a browser that cannot be opened. It records
  each address it was given.
- **the developer's toolchain**: the quality gate runs `cargo`, `npm`, `claude`, `deslop-please`,
  `scripts/deslop.sh` and `scripts/shear.sh`. `software_plant::ToolchainScenario` scripts each
  program's answer by the longest matching start of its arguments; `install` puts the simulator
  under each program's name first on a search path, and `place` puts it at a path such as
  `scripts/deslop.sh`. It
  records each call, and an unscripted call exits 2 naming itself. The gate's tests in
  `crates/plant-quality-gate/tests/` run the unchanged gate in front of it.

The command event, the update check and every request to a remote reach the network only
through the network client (`crates/loft-cli/src/machine/network.rs`), which accepts plain
`http` only on the loopback interface, so `LOFT_TELEMETRY_ENDPOINT`, `LOFT_UPDATE_ENDPOINT` and a remote's
address can point a run at a simulator and at nothing else unencrypted. The only sockets opened
elsewhere are the listen-only listeners of the Yard page server, on the loopback interface and on
the addresses `--listen` names, and of a sign-in's loopback redirect, which
`tests/guards/network_client.rs` admits by name. The remote's contract suites run their
real half on demand, against `LOFT_REMOTE_CONTRACT_ADDRESS` and `LOFT_REMOTE_CONTRACT_TOKEN`, and spend the sign-in that `LOFT_REMOTE_CONTRACT_SIGN_IN`, a `loft/remotes.json`, keeps for that address; the public half reads, with no token, the public document at `LOFT_REMOTE_CONTRACT_PUBLIC_ADDRESS`, which holds a published state. `.cargo/config.toml` starts every process Cargo runs with both off and
both addresses at a closed loopback port; a test that exercises either switches it on through
`tests/common/telemetry.rs` or `asking` in `tests/machine/update/mod.rs`. Run a gate's own `loft`
through `cargo run`, never `target/debug/loft` directly, or set `LOFT_TELEMETRY=internal`.
`.cargo/config.toml` also forces `LOFT_YARD_HOME` empty, so no test inherits a dogfood home; a
`loft yard` command checked by hand against a dogfood home therefore runs `target/debug/loft`
with `LOFT_TELEMETRY=internal`, not `cargo run`.

The rules:

- A new external system is specified first: a root Component with the boundary `external`, a
  port in the crate that uses it, and a Feature of the Software Plant Product that lists the tag
  `plant-simulator` and mentions that Component.
- Every simulator has a contract suite that runs the same scenarios against the simulator and
  against the real system and requires the same answers; the git suite runs real git in scratch
  repositories. A new anticipated failure joins the simulator's scenarios and its contract suite
  in the same change.
- Real git in a test runs through `software_plant::real_git`, which keeps it from the user's
  configuration, from any repository above the temporary directory and, through
  `forget_repository`, from any repository git's environment names: git sets `GIT_DIR` and its
  kin for a hook or `git rebase --exec`, and a test started that way must still find only its
  scratch repository. The command-line harness's `isolate` forgets them too.
- Only a contract suite touches a real external system. Every other test uses the simulator. A
  suite whose real system is a remote service runs its real half only on demand: the half is
  `#[ignore]`, and `--run-ignored only` runs it.
- A system that calls Loft, rather than one Loft calls, gets no simulator: Loft never calls it,
  so there is nothing for a simulator to answer. Its contract suite runs Loft under the real
  system instead. git's merge machinery calls `loft merge-driver`, so
  `crates/loft-cli/tests/project/merge_contract.rs` runs the parallel-work scenarios under a real
  `git merge` with the driver registered, and every other merge test calls the engine or the
  driver directly.
- `software-plant` holds simulators only. Fixtures and conformance harnesses stay in the crates
  they test.

In the command-line tests, `Scratch::loft` runs `loft` with no `git` on its search path and a
fixed clock, as every command but a publish needs; a test that needs a repository or another
time passes its own `GitScenario` and `Clock` to `Scratch::loft_with`.
`crates/loft-cli/tests/connect/publish/mod.rs` is the worked example.

The thinking behind the Software Plant is at <https://askloft.ai/vision>.

## Workflow

- Work test-first: add a focused failing test, implement the smallest correct behavior, then
  refactor. Check each key behavior negatively too: break it and see a test fail.
- Test names say what they prove in words and cite no label: a publish can withdraw a label and give
  its node a new one, and a guard (`crates/loft-cli/tests/guards/citations.rs`) fails on a label in
  a test name.
- Write in American English: `spec/`, code, comments, identifiers, test names, the skill and the
  docs. Each Product carries a Constraint that says so, and a guard
  (`crates/loft-cli/tests/guards/american_english.rs`) fails on a British spelling, naming its file,
  its line and the American form. Decisions published as resolved, `testdata/`, vendored files and
  `CHANGELOG.md`, whose entries are all released, keep their spelling. A British form that a
  standard or a persisted file fixes goes on the guard's allow list, with its reason, and is never
  renamed.
- Describe each change its readers will notice in a change file, `changes/<branch>.md` (one for
  each unrelated change), as `changes/README.md` describes: a kind, a lead of one sentence and at
  most a short paragraph, with a migration note closing a breaking change. Only a release adds
  an entry to `CHANGELOG.md`, gathered from the change files; the branch check fails a commit
  that adds one for a version other than the one `loft` has at it. A guard
  (`crates/loft-cli/tests/guards/change_files.rs`) holds each file to its rules.
- Link each test to the criterion it verifies in `loft.trace.yaml`, by the criterion's key
  (`loft find <label>` prints it), and run `loft reconcile --accept <label>` once the test is
  read against the criterion as it now reads. When a criterion changes, its link turns stale
  (`TR-003`) until the test is reviewed and the link accepted again; when a linked test's tokens
  change, it is reported as changed (`TR-006`), so accept its link in the same commit as the
  change, after `cargo fmt`; a renamed test whose old name still occurs is `TR-009`, so correct
  its link. A test that a part of its file the grammar does not parse may cut short is `TR-010`
  and cannot be accepted: make the file parse there. A criterion that no test can
  verify is linked `unverified` with the reason. Nodes no link names yet are reported as
  `TR-001`; link them as their tests are touched.
- Each crate's integration tests are one binary, `tests/main.rs`, whose modules group the files
  of `tests/` by subject, each group a directory whose `mod.rs` declares its files, beside the
  modules they share; one binary links once, where a binary per file linked dozens of times.
  Declare a new test file in its group's module file as `mod <file>;`: Cargo no longer finds it by
  itself, and a guard (`crates/loft-cli/tests/guards/test_modules.rs`) fails on a file left out,
  at any depth. Keep each directory of `tests/` to 15 entries or fewer, as `src/`.
- Treat `clippy::too_many_lines` as a hard refactoring gate: never allow, expect, or suppress it.
  When it fires, complete the necessary refactoring within the same turn before continuing or
  handing work off.
- Keep the complexity thresholds in `clippy.toml` enabled. Rust source files have a 500-line
  ceiling. Crossing either gate requires same-turn refactoring, never a raised threshold or budget.
  Guards in `crates/loft-cli/tests/guards/source_limits.rs` hold the ceiling, the thresholds and the
  ban on suppressing `clippy::too_many_lines`.
- Keep the architecture `deslop-please` holds: no module cycle or tangle, no field leak, no shallow
  module, no directory of more than 15 entries and no long file. It reads the Rust, TypeScript,
  JavaScript and Python: it reads a language only where the repository root holds that language's
  manifest, and the root `jsconfig.json` and `pyproject.toml` exist for this alone.
  `scripts/deslop.sh` reads every language, then the Rust again for Windows and for macOS, since a
  run sees only the code its target compiles; it runs every check before it fails. CI's
  `architecture` job and the release run it. Fix a finding at its cause, from first principles: cut
  the cycle, deepen or merge the module, narrow the interface, group the directory. Never list a
  finding in an allow file. The version is pinned in the script alone, which
  `scripts/deslop.sh install` installs from crates.io; raise it in a change of its own that fixes
  whatever the new release reports. A guard (`crates/loft-cli/tests/guards/pinned_tools.rs`) fails
  on a version named anywhere else.
- Keep no dependency that nothing uses. `scripts/shear.sh` runs cargo-shear, which reports each
  dependency a crate declares and never names and each workspace dependency no crate takes. CI's
  `architecture` job and the release run it. Remove the dependency; never list it as ignored. Its
  version is pinned in the script as deslop-please's is, and `scripts/shear.sh install` installs it.
- Keep every commit green. Do not update golden vectors merely to make a failure disappear.
- Commit each completed step separately; do not combine unrelated steps in one commit.
- Open pull requests against `develop`. `main` carries released, published states only.
- Publish on `main` only, as part of a release (see Releasing).
- Preserve unrelated worktree changes.
- Before every commit of code, run what CI runs, `cargo gate`, and fix any failure before
  committing. It runs, from the top directory and in CI's order, the commands of CI's `rust`,
  `architecture`, `page` and `plugin` jobs that run on every branch or for every pull request:

  ```sh
  cargo fmt --all -- --check
  cargo run -q -p plant-branch-rules
  cargo clippy --workspace --all-targets -- -D warnings
  cargo run -q -p plant-unused-exports
  scripts/deslop.sh
  scripts/shear.sh
  cargo nextest run --workspace
  cargo run -q -p loft-cli -- fmt --check
  cargo run -q -p loft-cli -- check --fail-on warning
  cargo run -q -p loft-cli -- reconcile --fail-on warning
  ```

  then the page's tests and type check and the plugin's validation and tests. It runs every step,
  then names each that failed; `cargo gate --dry-run` prints the steps and runs none. The gate
  installs nothing: a missing tool fails its step with the command that installs it. Install the
  runner with `cargo install cargo-nextest --locked`, the architecture checks with
  `scripts/deslop.sh install` and `scripts/shear.sh install`, and the page's packages with
  `npm ci` in `crates/loft-cli/yard-page-tests`. `crates/plant-quality-gate/tests/ci.rs` holds its
  steps to `.github/workflows/ci.yml`: a step added to CI joins the gate in the same change.
  nextest runs no doctests, and the crates have none; one added later brings
  `cargo test --workspace --doc` into CI and the gate with it.
- For docs-only work, run only the checks relevant to the changed documents.
- For a focused loop, use `cargo gate --focused`: it runs only the steps and tests the branch's
  changes since its merge base with `develop` reach (`--base <branch>` names another), and
  prints why it skips each step it skips. `--group in-process` narrows the test step to the
  tests that start no process, those of `loftspec`, `yardlog` and `loft-common`, and
  `--group process` to the rest; the other steps run as before. Both combine with `--focused`.
  For the in-process tests alone, in seconds, use `cargo nextest run --profile in-process`; for
  one test, `cargo nextest run -p <crate> <test-name>`.
- On macOS, list the terminal or app you run the tests from under System Settings → Privacy &
  Security → Developer Tools. Otherwise macOS assesses each new executable on its first launch,
  about a second for `loft`, and nextest launches every test in a fresh process: the suite then
  spends more than twice the processor time it needs.
- Run the workspace suite at most once per commit, never in a loop, and through `cargo gate`,
  whose test step waits while another gate's runs on the machine: a branch's commits are not
  re-tested one by one. A review reads the diff; it builds and tests nothing and creates no worktree.

## Releasing

A release happens only with the maintainer's approval, and in this order:

0. Run `.github/workflows/build.yml` on `develop` ("Run workflow" on its page, or
   `gh workflow run build.yml --ref develop`) and wait for every platform to build. Ordinary CI
   builds only the host platform, so a change that breaks a cross-build, such as a dependency
   with C code, shows here first.
1. On a branch from `develop`, set the new version in every crate's `Cargo.toml`, in the workspace
   dependencies, in both plugin manifests and in `PLUGIN_VERSION` of the Claude Code plugin's
   `hooks/adapter/index.tsx` (`tests/project/plugins/mod.rs` fails until they agree), and run
   `scripts/changelog.sh X.Y.Z`, which writes the version's dated entry in `CHANGELOG.md` from the
   change files under `changes/`, above the entries of that version's prereleases, which stay as
   they are, and removes the files. Read the entry it wrote before you commit it. Merge the branch
   into `develop`, then `develop` into `main`.
2. On `main`, run `loft publish` over the committed `spec/`, commit `spec/labels.yaml` and
   `loft.lock.json` together as the publish commit, and check that `loft verify` passes. A second
   `loft publish` with nothing changed writes nothing; CI checks both on `main` only, since
   `develop` carries unpublished candidates. Push `main`.
3. On `main`, run `scripts/release-check.sh vX.Y.Z`; it checks `HEAD` while the tag does not
   exist, and refuses it while `changes/` still holds a change file. Then tag `vX.Y.Z` on `main`
   and push the tag.
4. The tag starts `.github/workflows/release.yml`. It runs the release check and the gate, builds
   `loft` for each supported platform through `build.yml`, packs the npm packages into tarballs,
   runs `loft` through the launcher from them (`scripts/npm-smoke.sh`) and checks them with a dry
   run, then waits for the maintainer to approve: on the run's page, "Review deployments", tick
   `release`, "Approve and deploy". Once approved, the publish job runs the tarballs it downloaded
   once more, `scripts/publish-crates.sh` publishes the crates to crates.io in dependency order,
   without building them again (the check job's dry run built each from its package on the same
   commit), `scripts/publish-npm.sh` publishes the platform packages and then `@ask-loft/loft`, and
   the tag gets a GitHub release with the binaries, whose notes are the version's changelog entry.
   Both registries trust the workflow through Trusted Publishing; no registry token is stored
   anywhere.
5. Merge `main` back into `develop`, so the allocated labels and the release reach it.

When `develop` holds work that is not ready to go out, a release is cut from `main` instead:
branch from `main`, run step 0 on that branch (`gh workflow run build.yml --ref <branch>`), make
the version change of step 1 on it and merge it into `main` alone, then go on from step 2. Step 5
brings the release into `develop` and removes there the change files the release gathered; those
of the work that was not ready stay under `changes/` for the next release.

If a step of the publish job fails, fix its cause and choose "Re-run failed jobs" on the run.
Each step skips what its registry or GitHub already holds, so the run publishes only the rest.

`software-plant` is never published (`publish = false`). CI on `main` runs
`cargo publish --workspace --dry-run`, so a crate that would not package fails before a release.

### Prerelease from `develop`

A prerelease, `vX.Y.Z-alpha.N`, `-beta.N` or `-rc.N`, lets people try what `develop` holds before
the release `X.Y.Z`. It too happens only with the maintainer's approval:

1. Run step 0 on `develop`.
2. On a branch from `develop`, set the version `X.Y.Z-alpha.N` everywhere step 1 sets one, and
   add by hand a dated entry `## X.Y.Z-alpha.N (YYYY-MM-DD)` above the newest entry in
   `CHANGELOG.md`: one short paragraph that says how to install it and what it lets people try.
   The change files stay under `changes/` for the release. Merge it into `develop` and push
   `develop`.
3. On `develop`, run `scripts/release-check.sh vX.Y.Z-alpha.N`, then tag `vX.Y.Z-alpha.N` there
   and push the tag. There is no `loft publish`: `develop`'s specification is published by the
   release that follows, so the workflow skips `loft verify`.
4. Approve the run as in step 4. npm publishes the packages under the dist-tag `alpha` (`beta`,
   `rc`), so `npm install @ask-loft/loft@alpha` installs it and `latest` stays the last release;
   the GitHub release is marked a prerelease; crates.io serves it only to those who name it.

### A minor line beside `develop`

When the next minor version, `X.Y`, needs to be tried for longer while `develop` goes on
releasing the version before it, it lives on its own line, the branch `develop-X.Y`, cut from
`develop` (git refuses `develop/X.Y` beside `develop`). Feature branches for `X.Y` are cut from
the line and merge into it.

- After each release or prerelease of `develop`, merge `develop` into the line, so the line holds
  everything `develop` has released. A command's schema that `develop` moved to a new version
  meanwhile and the line changed too takes the next version on the line, since `develop`'s is
  released first.
- The line's change files lie under `changes/` as `develop`'s do. A merge carries them as
  files in either direction, and a release gathers only the files its branch holds, so a release
  of `develop` merged into the line removes only its own.
- A prerelease of the line follows the steps of a prerelease from `develop` on the line instead:
  step 0 on the line (`gh workflow run build.yml --ref develop-X.Y`), the version
  `X.Y.0-alpha.N` set and its dated entry added above the newest entry in `CHANGELOG.md`, then
  `scripts/release-check.sh vX.Y.0-alpha.N` and the tag on the line. The release check accepts a
  prerelease on the line of its own major and minor numbers, and npm publishes it under the
  dist-tag `next`, so `npm install @ask-loft/loft@next` installs it while `alpha`, `beta` and
  `rc` stay with `develop`'s prereleases.
- Once `X.Y` is ready, and `develop`'s last release before it is out, merge the line into
  `develop` and delete the line; `X.Y.0` is then released from `develop` and `main` as any
  release is.

### Release setup

Set up once, and kept as it is:

- The GitHub environment `release` requires the maintainer's approval, and only tags matching
  `v*` may deploy to it.
- On crates.io, each published crate names the trusted publisher `Ask-Loft/loft`, workflow
  `release.yml`, environment `release`.
- On npmjs.com, each of `@ask-loft/loft` and its platform packages names the same trusted
  publisher, with "Allow npm publish" ticked and "Allow npm dist-tag" left off.

A registry names a trusted publisher only for a package that already exists, and npm requires
2FA for a publish with a token. So a new crate or npm package, such as one for a new platform, is
published by hand the first time, from what the release run built:

- A crate: `cargo publish -p <crate>` from a checkout of the tag, logged in with `cargo login`.
- An npm package: `gh run download <run> -n release`, then
  `scripts/publish-npm.sh release/npm` logged in with `npm login`; npm asks for 2FA for each
  package it publishes and skips those it holds.

Then register its trusted publisher as above, and choose "Re-run failed jobs" on the run, which
completes the release.

## Public hygiene

Nothing confidential enters this repository, in any commit: no export of the private server's
documents, no plans or strategy documents, no authoring records, no secrets, no `.loft/` or
`.env` files, no customer data. The git history is public with the repository. Commit messages,
code comments and test names are public too: they never name the private server's documents,
states or repositories. Describe such sources generically, as "a large converted document" or "a
local v1 export".

## Definition of done

Behavior is complete only when `spec/` states it and `loft check --fail-on warning` is clean,
the same conformance scenario passes against the memory and file stores, the golden vectors under
`testdata/golden/` still match, every command's JSON matches its schema, and formatting and
Clippy are clean.
