# Changelog

Releases of the `loft` command line and the `loftspec` and `loftspec-store` libraries. The
Format and the hashing algorithm carry their own versions, which `loft --version` prints.

## Unreleased in 3.0.0

What 3.0.0 will hold beyond the releases of 2.4, which it holds as well: the entries under
Unreleased below, and those of each 2.4 release still to come. It is a major release because the
libraries' modules are reshaped, as an entry below says; the command line is unchanged.

- `loft pull` reads a document its remote serves to anyone, a public document, without a sign-in.
  Where it has no sign-in it can send to the remote's address (none is kept, there is no
  configuration directory, the one kept is for another origin, or its refresh is refused) and
  `LOFT_REMOTE_TOKEN` is unset, it asks without a token. Where the remote answers `401`, the pull
  stops with the remote's status and code beside the error for that sign-in. A live sign-in kept
  for the address is still sent, and `loft publish` still needs one.
- A sign-in to the remote of a public document, whose head answers without a challenge, reads the
  challenge from `GET <address>/drafts/main`; a private document's sign-in asks its head alone, as
  before.
- `loft publish`, before a document's first publish to its remote, and `loft remote set`, before it
  imports the published states, say on standard error to whom the remote serves the document, as
  the `visibility` of its head answer names it; nothing is said where the remote names none.
  Where `loft remote set` cannot read the head, it says so, with the error, and imports. The JSON
  output is unchanged.
- The error for a lapsed sign-in to a document's own remote names `LOFT_REMOTE_TOKEN`, as the
  errors for a missing sign-in do.
- The Software Plant's remote simulator can serve its document to anyone, and names the
  visibility its scenario sets in its head answer. A scenario can forbid reading the head, as it
  can forbid a create or an import. The remote contract suite holds a real remote's answers for a
  public document to the simulator's, on demand, at `LOFT_REMOTE_CONTRACT_PUBLIC_ADDRESS`.
- A save's journal is checked whole before any file moves. The next command to open the tree
  finishes a committed journal only where each path it names is a plain path under `spec/`, or the
  lock, the trace or an importer's sidecar beside it, with no part a file system may read as
  `.git` and behind no link that leads out of `spec/`, and each staged file is a regular file
  under the number the journal gave it. A journal that names anything else, or whose own
  directory lies behind a link, is refused with exit 1, naming its directory, and no file changes.
  Until now `loft` moved whatever a `.loft/save/plan.json` named, so a repository that carried
  one could write and delete files anywhere the person could, on the first `loft` command run in
  it. A save refuses the same paths before it stages a file, so a tree whose `spec/` is a link
  out of its directory is no longer saved.
- `LOFT_REMOTE_TOKEN` without `LOFT_REMOTE_ENDPOINT` is refused, with exit 1, before any
  connection: a token from the environment goes only to an address from the environment. Until now
  it went to the address the manifest's `remote` names, which the repository chooses. A run that
  sets the token alone, in CI or by hand, now sets the address too. `loft remote set` and
  `loft remote login`, which send no such token, are unchanged.
- A remote's address that holds a query, a fragment or user information is refused, by
  `loft remote set` and by every command that reaches the remote, and an error that names an
  address leaves out its user information. `loft publish` refuses what names its remote, the
  token rule above included, before it asks another document's remote about an Interface copy.
- Standard error holds no control character but line feeds and tabs: each other one, in U+0000 to
  U+001F, U+007F or U+0080 to U+009F, is written as U+FFFD, so that an escape sequence in text a
  line quotes no longer reaches the terminal. An error of reaching a remote or of signing in to
  one writes such a character escaped instead, as an entry below says. A carriage return before a
  line feed is left out.
- `loft` reads at most 64 MiB of a remote's answer, where it read 256 MiB, and at most 1 MiB of an
  answer to a sign-in's request for metadata, a registration or tokens. A longer answer is refused
  with exit 1, naming the address and the limit.
- The reader refuses a file whose block mappings and block sequences nest more than 64 deep, with
  an error at the line and column of the one too deep. Until now a file nested a few thousand deep
  overflowed the reader's stack and ended `loft` with no error.

- An Interface is a new kind of node: a promise made at a boundary, at the root of the tree in
  `spec/interfaces/<slug>.yaml`, holding Requirements, Constraints and Quality Attributes of its
  own. A Component `provides` the Interfaces whose promise it keeps and `requires` those it relies
  on, each written by key or, for `loft fmt` to resolve, by name. A publish labels Interfaces `IF`
  after the root Components, and `spec/labels.yaml` gains the `IF` counter only once one is
  labeled, so a document without an Interface hashes, labels and renders as before.
- `loft check` reports an Interface that holds no Requirement (`V2-012`, warning) and one that no
  Component provides or requires (`V2-013`, info). `loft render` gives Interfaces their own
  section and lists each Component's `provides` and `requires`; `loft find`, `loft status`,
  `loft review` and a `spec-change` view on the Yard page take them as they take every other kind.
- `loft review --format json` follows the schema `loft-review/3`, whose node kinds add
  `interface` to those of `loft-review/2` and whose Component carries `provides` and
  `requires`, the keys of the Interfaces it provides and requires, a change to which alone marks
  it `changed`; and `loft check --format json` follows `loft-check/3`, whose rules add `V2-012`,
  `V2-013` and `V2-014`. The output is otherwise as it was.
- A connected document can link to an Interface of another connected document. The manifest's
  `documents` lists the other document under a handle of the document's own choosing, with the
  address of its remote, and a copy of the Interface, as that document published it at one
  publish sequence, is committed under `spec/documents/<handle>/`. The copy is the pin: a
  Component's `provides` and `requires`, a node's `mentions` and a decision's subjects may name
  one of its nodes as `{document: <handle>, key: <key>}`, or by label or name for `loft fmt` to
  resolve, and the hash of the node's content enters the edges root. The state view gains a
  trailing `pins` member only in a tree that holds a copy, so a tree without one hashes as before.
- `loft interface add <handle>:<label>` takes a copy from the other document's remote at its head,
  or `--at` a publish sequence, listing the other document the first time with `--remote`;
  `loft interface update` moves pins and reports each node of each promise added, changed or
  removed, a withdrawn Interface and each reference left dangling; `loft interface status`
  compares each copy with its remote; `loft interface remove` deletes a copy nothing references;
  and `loft interface login` signs in to another document's remote. Each reaches the other
  document's remote with the person's sign-in to that address, never `LOFT_REMOTE_ENDPOINT` or
  `LOFT_REMOTE_TOKEN`. The output follows the schema `loft-interface/1`.
- A connected `loft publish` confirms each copy against the state its pin names at the other
  document's remote before it sends anything, `loft remote remove` refuses while `documents`
  lists another document, `loft reconcile` takes in the criteria of a copied Interface that a
  Component provides, named and accepted as `<handle>:<label>`, and `V2-003` checks a citation
  `<handle>:<label>` against the copies.
- When another document's remote refuses `loft interface`, the error says what mends it in
  `loft interface`'s own words, never a `loft remote` command: an address that may not be a
  document's remote gives that document's address form and points at its entry of `documents`,
  or at `--remote` before it is listed, and a refused, lapsed or misplaced sign-in names
  `loft interface login <handle>`. `loft interface add` and `loft interface update` sign the
  person in afresh, once, where the remote refuses the sign-in kept for its address.
- A sign-in covers, with one consent, every companion resource that a remote lists beside the
  document: other protected resources on the remote's origin, under its authorization server, which
  its protected resource metadata names in `companion_resources`. `loft remote set` and
  `loft remote login` make such a sign-in, and so do `loft interface login`, `add` and `update`
  where they sign you in to another document's remote. One authorization request names the remote's
  own resource and each companion resource kept, with the scopes of each, so you consent once. A
  companion resource on another origin than the remote's address is left out before anything is
  asked of it, and one whose own metadata does not name it, name the remote's authorization server
  and list its scopes is left out too; each is named in a warning, and the sign-in goes on. Where
  a companion resource's metadata cannot be reached, it and each one listed after it are left out
  unasked, with one warning, so that a stalled origin holds the sign-in back for one time limit at
  most. A remote that lists none is signed in to, and its sign-in kept and refreshed, as before.
- `loft/remotes.json` keeps a sign-in over companion resources with `issuer` and `resources` beside
  the members an earlier `loft` reads, which keep their meaning for the remote's own resource. No
  command calls a companion resource yet: `loft publish`, `loft pull` and `loft interface` use each
  remote's own access token, as before. Each refresh names one resource, runs under the lock beside
  `loft/remotes.json` and keeps every other member of the sign-in. For a sign-in over companion
  resources, the resource of a refresh whose answer is lost, or does not read, is recorded as
  `refreshing` and refreshed again first, since presenting the rotated refresh token for another
  resource may end the whole sign-in. Where the authorization server refuses with
  `invalid_target` the repeat of a refresh recorded for a companion resource, the sign-in reads as
  lapsed, since every command of the sign-in would repeat it first: `loft remote login` signs you
  in again. An earlier `loft` that refreshes such a sign-in keeps it for the remote's own resource
  alone: sign in again to cover the companion resources. An entry that is not a JSON object, such
  as a list of a sign-in's values, which an earlier `loft` read as a sign-in, is no sign-in for its
  address: it is neither refreshed nor sent. A `resources` that lists anything but objects does not
  read either, and the sign-in then covers the remote's own resource alone.
- A refresh for the remote's own resource that the authorization server refuses with
  `invalid_target` no longer reads as a lapsed sign-in: `loft` says that the sign-in was made for a
  former resource of the remote and that `loft remote login` signs you in again, or
  `loft interface login <handle>` at another document's remote, and names `LOFT_REMOTE_TOKEN` at
  the document's own remote, as the error for a lapsed sign-in does; `loft remote set`,
  `loft interface add` and `loft interface update` sign you in anew in its place. `loft pull` treats such a sign-in as a lapsed one: it pulls a document that its
  remote serves to anyone without a token, and where the remote refuses, it names the sign-in made
  for a former resource.
- The `loft-spec` skill tells the agent to ask you to run `loft remote login`, or
  `loft interface login <handle>` at another document's remote, when a command says that the
  sign-in was made for a former resource of the remote or does not cover a resource, as it does
  when one has lapsed.
- Every error of reaching a remote or of signing in to one, and every warning of a sign-in about
  a companion resource it leaves out, writes the text a remote, its authorization server, the
  tree, `LOFT_REMOTE_ENDPOINT` or `loft/remotes.json` gave with each control character and each
  bidirectional control escaped, as `\u{1b}` for the escape character, and each backslash as
  `\\`, on standard error and in the JSON document's `message` alike, so that no character of
  that text reaches the terminal as a control character. Every other character, a letter beyond
  ASCII among them, is written as it is. A value of a companion resource's `scopes_supported`
  that is not a scope is named the same way, a string between double quotes.
- A remote's address holds visible ASCII alone, `!` to `~`, with every other character
  percent-encoded. An address that holds another character, as the manifest's `remote` can
  through the escapes of a double-quoted value, is refused before any request, whether the
  manifest, `LOFT_REMOTE_ENDPOINT`, `loft remote set` or an entry of `documents` gives it, and the
  error names it escaped. An address that also holds a query, a fragment or user information is
  refused for its characters, and the error leaves out its user information. `loft remote remove`, which reaches no remote, still disconnects such a
  document, naming its address escaped. A sign-in holds the resource and the issuer that its
  metadata names to the same rule, as it holds the authorization server's endpoints, and leaves
  out, with a warning and before anything is asked of it, a companion resource whose identifier
  holds another character.
- `loft check` reports a new lint rule, `V2-014`, at warning: a quantity stated in a decimal byte
  unit (`kB`, `KB`, `MB`, `GB`, `TB`) in a document that also states one in a binary byte unit
  (`KiB`, `MiB`, `GiB`, `TiB`) and never says what its decimal units mean, since a reader cannot
  tell whether `1 MB` is 1,000,000 bytes or 1,048,576. A quantity is a number followed by the unit,
  with at most one space, no-break space (U+00A0 or U+202F) or hyphen between them; units are
  matched in their own case, text in code is not read, each paragraph, list item and heading is read
  apart, and a number inside a web address, or right after a letter or one of `_ / . - = ? & #`,
  begins none, except a range such as `4-16 MB` and a decimal such as `.5 MB` where the number
  before them could begin one. Every node, every decision, whatever its state, and every term's
  definition is read, and one finding names each that states a decimal quantity in a unit the
  document does not define. A definition settles the decimal units of its own power, `kB` and `KB`
  alike, and no other, so `kB = 1,000 bytes` leaves `MB` unsettled; a power given both 1000^k and
  1024^k bytes, such as `MB = 1,000,000 bytes` beside `MB = 1,048,576 bytes`, is settled by
  neither. Since a false definition
  silences every finding for its units, a definition is narrow: a count of bytes, written as digits,
  as comma groups of three (`1,048,576`, as `LQ-002` reads a number) or as a power (`2^20`), equal
  to the unit's value, 1000^k or 1024^k bytes, that ends its sentence, never before a `,` or a `;`
  that could lead on to another value; given in parentheses right after the unit where no number
  but `1` comes before it, such as `Sizes are in MB (10^6 bytes).` and not `a 2 MB (2^20 bytes)
  buffer`, or after a defining word where the unit opens a clause, alone or after `1`, `one`, `a`,
  `an` or `the`, such as `1 MB = 1,000,000 bytes`, `MB: 2^20 bytes` or `A megabyte is 1,000,000
  bytes`; or a term of `spec/terms.yaml` whose name or alias is the unit (a lowercase `s` alone
  makes it plural, so `KBS` is no unit) and whose definition opens on the unit's value, or on its
  full name, `of` and its value (`A kilobyte of 1,000 bytes.`); a term defined as `A megabyte.`
  settles nothing. A decision gives a definition only where it is accepted, and never in an option
  it did not select or that option's assessments. A count or a definition never runs on past the
  end of its paragraph, list item or heading. So `After compression, 1 MB is 400,000 bytes on
  disk.` settles nothing, nor does a term `KB` for a knowledge base. Since a resolved decision is
  not edited, a term is the way to settle units a decision uses. A definition of a binary unit
  alone does not settle them. `schemas/check.json` lists the rule, and the published lint defaults state it. This
  repository's specification defines `KB` and `MB` as terms.
- The libraries' modules are reshaped so that the modules of a crate use one another in one
  direction, and a type that keeps fields to itself works on them itself; the command line is
  unchanged. Each move is a break of the library's API, with no alias kept at the old path:
  - `loft-ports`: `RelPath` is in `loft_ports::path`, no longer `loft_ports::journal`.
  - `yardlog-store`: `GIT_DIR_NAME` is in `yardlog_store::git`, no longer `yardlog_store::place`.
  - `yardlog-store`: `YardStore::place` is gone. `YardStore::tree` and `YardStore::common_dir`
    give its worktree and common directory, and `YardStore::lease_as` and
    `YardStore::lease_holder` take and read a submission's lease.
  - `yardlog`: `YardLog::write` is `yardlog::write::write`; `YardLog::read_partial` is
    `yardlog::codec::read_partial`, beside `Partial`; `YardLog::change_task`,
    `YardLog::patched`, `YardLog::release` and `YardLog::change_tasks` are functions of
    `yardlog::write::task_change`; `Block::counted(log)` is `yardlog::query::counted(log, block)`,
    and `Submission::state(log)` is `yardlog::query::state_of(log, submission)`.
  - `yardlog`: `Modes::stretches` is gone; `Modes::stretches_of(mode)` gives the stretches of one
    mode.
  - `yardlog`'s modules are grouped by layer: `act`, `identity` and `lineage` are under
    `yardlog::actor`; `body`, `datum`, `format` and `keys` under `yardlog::record`;
    `yardlog::delegation` is `yardlog::stages`; `task_change`, `respond`, `settle` and
    `published` under `yardlog::write`; and `usage`, `totals`, `adapter` and `consult` under
    `yardlog::session`. The names the crate root gives (`yardlog::Agent`, `yardlog::YardLog` and
    the rest) are unchanged.
  - `yardlog`: the operations on Yard Log are functions of the write layer, not methods of
    `YardLog`: `upgrade` and `upgrade_format` are in `yardlog::write`; `answer`, `withdraw`,
    `take_up` and `close` are in `yardlog::write::respond`, with `Reply`, `Answering`, `Answered`
    and `Refused`; `settle` is in `yardlog::write::settle`; and `record_published` is
    `yardlog::write::published::record`, beside `Unpublished`.
  - `yardlog`: `yardlog::log` holds the records and their order: `YardLog::open`, `blocks`,
    `block`, `find` and `submission`; `Block::current`, `ordered`, `number_of`,
    `ordered_responses` and `reached`; `Submission::reached`; and `reached`, which moves there
    from `yardlog::query`. What follows from the records is a function of `yardlog::query`,
    no longer a method: `counted`, `state_of`, `active_stages_of`, `open_holder`,
    `open_submissions` and `published_after_close` take the log; `times`, `owner` and
    `is_active` take a block; `sending` and `sender` take a submission; `State` and `Times` are
    there too. Where an agent works is a function of `yardlog::stages`: `working_stage`,
    `starting_stage`, `own_stage`, `assigned_to` and `delegation_context` take the log, beside
    `StageContext`; a task's `executions` and `Execution` are in `yardlog::query`.
  - `yardlog`: `TaskState::is_unfinished` tells a task still to do or under way, and
    `Lineage::same_or_none` compares two optional agents.
  - `loftspec`: the paths of a tree are in a module of their own below the codec:
    `SpecPath`, `Role` and the file names `MANIFEST`, `LABELS`, `TAGS`, `CATEGORIES`, `TERMS`
    and `LINT` are in `loftspec::paths`, no longer `loftspec::codec`; `RecordKind` is in
    `loftspec::kind`; and `Edge`, `EdgeKind`, `EdgeTarget` and `SubjectRole` are in
    `loftspec::model::edge`, no longer `loftspec::document`.
  - `loftspec`: settling a conflict is a module of its own above the codec, the edits and the
    merge: `settle`, `Settlement` and `SettleError` are in `loftspec::change::settle`, no longer
    `loftspec::conflict`; `loftspec::model::conflict` holds the conflict model alone.
  - `loftspec`: a document no longer indexes itself: `Document::index()` is
    `Indexed::of(&document)`, and `Document::carried_keys()` is
    `loftspec::model::index::carried_keys(&document)`.
  - `loftspec`: a record kind is a plain name, and the schema answers what its tables say of it:
    `Kind::fields`, `Kind::field`, `Kind::is_keyed` and `Kind::hosts_conflicts` are
    `codec::schema::fields_of(kind)`, `field_of(kind, name)`, `is_keyed(kind)` and
    `hosts_conflicts(kind)`.
  - `loftspec`: `SideShape` and `side_shape` are in `loftspec::codec::schema`, no longer
    `loftspec::codec`; `CopyError` and `copy_of` stay in `loftspec::codec`. The labels' own
    settling, `loftspec::change::publish::settle`, is private to the publisher.
  - `loftspec`: `Boundaries::conflicts` gives an iterator rather than a slice.
  - `loftspec`: a binding's life after it is made goes through one entry point:
    `Bindings::relabel`, `add_alias`, `add_withdrawn`, `depart`, `restore` and
    `record_published` are `Bindings::change(element, LabelChange::…)`.
    `Bindings::is_departed` and `Bindings::has_withdrawn` are gone: `get` and `live` answer
    them. `Counters` is in `loftspec::model::counters`, no longer `loftspec::bindings`.
  - `loftspec`'s modules are grouped by layer. `canonical`, `identity`, `ids`, `kind`, `paths`
    and `slug` stay at the crate root. `manifest`, `names`, `text` and `yaml` are under
    `loftspec::base`, with `attributes`, `ext`, `prose` and `statement` under
    `loftspec::base::content`; `bindings`, `boundary`, `conflict`, `copy`, `counters`,
    `decision`, `document`, `edge`, `hash`, `index`, `node`, `tree` and `validate` under
    `loftspec::model`; `check`, `lint`, `query` and `trace` under `loftspec::inspect`; `edit`,
    `fmt`, `merge`, `publish` and `settle` under `loftspec::change`; `diff` and `review` under
    `loftspec::compare`; and `convert`, `import`, `render` and `report` under
    `loftspec::interop`. `loftspec::codec` is where it was. For example,
    `loftspec::document::Document` is `loftspec::model::document::Document`.
- `docs/publishing.md` says how a CI job publishes a connected document with no person at it to
  sign in: a system client, registered for the document on the server, gets a token at the
  server's token endpoint with the client credentials grant, and `loft publish` runs with that
  token in `LOFT_REMOTE_TOKEN` and the document's address in `LOFT_REMOTE_ENDPOINT`. Nothing in
  `loft` changes.

## Unreleased

## 2.4.4 (2026-12-02)

- Yard Client acts only in a repository that uses Loft, so the Loft plugin can stay enabled for a
  person in every project (#37). A working tree uses Loft where its directory, or one above it up
  to the top of its worktree, holds `spec/loftspec.yaml`, `loft.lock.json` or a Yard Log of any
  branch under `.yard/`, or where `git config loft.yard true` turns Yard Client on, for every
  worktree of the repository, or with `--global` for every repository; git reads the value as a
  boolean, so an empty value or one that is no boolean turns nothing on. Elsewhere
  `loft yard claude hook`, `loft yard codex hook` and `loft yard codex watch` answer every hook
  with nothing and write nothing, neither a lock under `.git/` nor a file in `~/.yard/`, and start
  no worker; until now each briefed the agent toward Yard and left files in any repository. A
  session that continues after `/clear` one that Yard Client served is served too, and a Codex
  worker still stops at its session's end where the tree stopped using Loft meanwhile. The Claude
  Code mod, where its `loft` speaks a protocol it speaks, stays off for such a session without a
  notice: no Yard tools, no page server and no events, and `AskUserQuestion` and `ExitPlanMode` no
  longer open Yard Log in the working tree. It decides for its session as the command hooks do: a
  session whose working stage lies in another worktree that uses Loft gets Yard Client wherever it
  started, and while Yard Client is off each session start, after `/clear` or a resume, checks
  again. A new session started in a folder that holds several repositories, and is none of them,
  gets no Yard tools unless `git config --global loft.yard true`. The machine's own `~/.yard/`,
  and the directory `LOFT_YARD_HOME` names, never count as a Yard Log.
  `loft yard protocol` reports whether the working tree of its directory uses Loft, and what shows
  it, as `workingTree`, and with `--session` (and `--host`) that of the session's main agent;
  without `--format json` it names the file that shows it. Its schema becomes
  `loft-yard-protocol/3`, and the protocol stays 4. The `yard` skill's description names the
  repositories it applies to. A repository where an earlier plugin already wrote `.yard/` counts
  as one that uses Loft until that directory is removed; `loft yard protocol` names it.
- Yard Client keeps each agent's mode, `build`, `plan` or `spec`, for a session's main agent and
  each subagent, on Claude Code and on Codex alike, from one mode machine over the session's
  events and Yard Log. Spec mode begins with an edit under `spec/` and ends only once `spec/`
  holds no change, and making a stage `active` returns its writer to `build`. The Yard page draws
  each agent's stretches of plan and spec mode on its own band, and each block under the band of
  the agent that wrote it, where it used to match blocks to modes by time across every session.
  A spec band no longer spills over the build that follows the specification's approval.
- Guards hold each mode to its work, in the hosts' hooks and in `loft yard write`. While its
  specification has not passed its gate, an agent is refused an edit outside `spec/`, a stage
  made `active`, a plan sent and the end of its turn with no approval sent. The gate is passed
  once the checks pass, a `spec-change` view is recorded at the tree's state root, and the person
  approves the approval placed directly after it. A commit of `spec/` is refused until then, and
  while it would not hold `spec/` as the working tree holds it: an untracked, unstaged or
  ignored file under `spec/`. An edit or a commit that mixes `spec/` with other files is refused,
  an edit while planning is refused, and code with no approved plan is warned of once in each
  stage. A commit the guard cannot read before it runs, such as one in a script, one whose index
  an earlier git command of the same shell call changes, `--amend` or `--pathspec-from-file`, is
  recorded once made where it breaks a rule. A commit that concludes a merge, cherry-pick or
  revert is neither refused nor recorded, and `loft.lock.json` and `spec/labels.yaml`, which only
  `loft publish` writes, count as neither specification nor code. Each refusal and warning is
  kept in the session's event log and marked on the page.
- A build plan may pre-approve the specification's edits with `preapprovesSpecEdits`: once the
  person approves it, the gate takes its approval as given until another plan is approved.
- `git config --local loft.guards` chooses how strictly the guards act: `enforce`, the default,
  refuses a breach of a hard rule; `warn` lets everything through and tells the agent; `record`
  tells nobody and keeps the breach for the page.
- Yard Log's format is now `yardlog/2`. A release of `loft` before it says that a newer `loft`
  is needed, where it used to reject a log holding the new fields with an unknown-field error. An
  open `yardlog/1` log is upgraded at its next change, and a closed one stays as it was written.
- The `yard` skill teaches the modes and the spec gate, with a reference for each step it routes
  to.
- Three outputs gain fields for the modes and the guards, each at a new version. `loft yard read
  --format json` writes the schema `loft-yard-read/4`: a tree's `stateRoot`, a plan's
  `preapprovesSpecEdits`, each subagent's stretch of plan or spec mode and each guard's mark.
  `loft yard write --format json` writes `loft-yard-write/2`: its `warnings`, the error code
  `guard`, a tree's `stateRoot` and a plan's `preapprovesSpecEdits`. `loft yard claude hook
  --format json` writes `loft-yard-claude-hook/2`, which answers `PreToolUse` and `Stop` too and
  may deny a tool or block the end of a turn.
- The step that `loft init` and `loft skill install` give for the Claude Code plugin no longer
  undoes what they wrote. It named `claude plugin marketplace remove ask-loft`, which, with no
  scope, removes the marketplace from every scope: run in the project, it emptied
  `enabledPlugins` and `extraKnownMarketplaces` in the project's `.claude/settings.json`,
  uninstalled the plugin and deleted its saved options. The step now names
  `claude plugin marketplace remove ask-loft --scope user`,
  `claude plugin marketplace add Ask-Loft/loft@v<version>` and
  `claude plugin update loft@ask-loft --scope user`, or `claude plugin install loft@ask-loft`
  where the plugin is not installed. Where an earlier removal emptied the project's settings,
  `loft skill install` writes both entries again.
- A document's address on a Loft server names an organization:
  `https://<host>/loft/t/<organization-slug>/api/v2/documents/<documentKey>/remote`, in the help
  and errors of `loft remote set`, the `loft-spec` skill and the docs, where it named a tenant.
  The address itself is unchanged, and the skill asks for the organization slug. The docs give
  Claude Code's install as terminal commands, `claude plugin marketplace add Ask-Loft/loft` and
  `claude plugin install loft@ask-loft`, with the slash commands as the in-session alternative.

## 2.4.4-alpha.1 (2026-11-30)

The first prerelease of 2.4.4: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.4-alpha.1`. It lets you try each agent's mode,
`build`, `plan` or `spec`, kept for a session's main agent and each subagent on Claude Code and on
Codex, with the Yard page drawing each agent's stretches of plan and spec mode on its own band.
It also lets you try the guards that hold each mode to its work: an edit outside `spec/` while
the specification waits for its gate, a commit that mixes `spec/` with code, a stage made active
or a plan sent in `spec`, and a turn ended in `spec` with no approval sent. Choose how strictly
they act with `git config --local loft.guards enforce`, `warn` or `record`. Yard Log's format is
now `yardlog/2`, and `loft yard read`, `loft yard write` and `loft yard claude hook` write new
versions of their output schemas; update the plugins with `loft`. Yard Client now acts only in a
repository that uses Loft, so the Loft plugin can stay enabled in every project. The entries under
Unreleased below list everything 2.4.4 will hold.

## 2.4.3 (2026-11-27)

- A Claude Code session whose `yardListen` setting is empty no longer narrows the Yard page
  server to the loopback interface. A session that loads only the project's settings, such
  as a reviewer started with `claude -p --setting-sources project`, used to replace a page server
  listening on the address `yardListen` names, such as a tailnet address, with one on the
  loopback interface alone, and the page then stayed closed to other devices after it ended. Such
  a session now joins the running page server. Emptying `yardListen` therefore no longer closes
  the page to other devices at the next session: run `loft yard serve` to do so.
  ([#38](https://github.com/Ask-Loft/loft/issues/38))
- A Claude Code session's plan mode ends on the Yard page's Gantt chart when the person approves
  its plan, on the page or in the terminal. Under a host built on the Agent SDK, which ends
  `ExitPlanMode` itself and keeps reporting plan mode after the plan is approved on the page,
  the work that followed the approval used to be shown as planning until the host's next run.
  A rejected plan keeps plan mode going while the agent revises it. Entering plan mode again
  with `EnterPlanMode` now always starts a new stretch of plan mode and ends a stretch of spec
  mode, where the host had gone on reporting plan mode in between.
  ([#41](https://github.com/Ask-Loft/loft/issues/41))

## 2.4.2 (2026-11-26)

- Yard Client finds a `loft` installed with `cargo install` where the app that starts Claude Code
  never read the shell's startup files, as an app opened from the desktop or a host built on the
  Agent SDK does. While the Claude Code plugin's `loftCommand` setting is `loft`, the mod and the
  plugin's command hooks now run the `loft` on the search path, else the one in `$CARGO_HOME/bin`
  or `~/.cargo/bin`, where they used to leave Yard Client off without a word to the agent. Where
  no `loft` can be run, the session's start tells the agent that Yard Client is off, what was
  tried and how to turn it on, and every other hook stays silent instead of failing on each tool
  call. The command hooks run through a new launcher, `hooks/run-loft.sh`.
  ([#39](https://github.com/Ask-Loft/loft/issues/39))
- The Yard page server keeps a session it has heard of in about 3 KB of memory, where it used to
  take about 13 KB: what a session keeps for each Yard Log is now held apart from the map that
  finds it, so the map's empty slots no longer take its full size. With the 256 sessions it keeps
  at most, that is about 3 MB less.
- The Yard page keeps what waits on you within its sidebar. A branch's or worktree's name with
  nowhere to break, such as `feature/XYZ-0000_some_very_long_branch_name_without_spaces`, used to
  widen the list past the sidebar's edge and cut every line of it; any name in the sidebar now
  breaks where it meets the edge. Each waiting question, approval or plan takes at most three
  lines there, ending in an ellipsis, and gives its whole text while the pointer rests on it; the
  panel of what waits still shows it in full.
  ([#26](https://github.com/Ask-Loft/loft/issues/26))
- The Yard page's sidebar can be widened: drag its right edge, or focus it and press the arrow
  keys left and right. It opens 248 pixels wide and stays between 200 and 480, always leaving 120
  pixels of the window beside it, and the width chosen is kept in this browser. In a window
  narrower than 860 pixels the sidebar laid over the page is sized the same way.
- Every edge the Yard page lets you drag ends a drag the browser cancels where it reached, and
  drags by the main button only. Such a drag used to stay in hand, so the edge followed a pointer
  that merely passed over it.
- The Yard page draws a bare `http://`, `https://` or `mailto:` address in a block's Markdown as
  a link where GitHub does, where it used to show it as text: the page server now renders
  Markdown with comrak, a port of GitHub's renderer. An `_`, `*` or `~` within an address stays
  part of it rather than making emphasis, and a mark or quote that ends a sentence, or a closing
  parenthesis the address does not open, stays out of the link. An address in code, in a link the
  Markdown writes out or after a `[` that opens no link stays as it is. A `www.` address and a
  bare email address stay text, and a node's name still shows an address as text.
- A link to a web address in a block's Markdown or in a node's name opens in a new tab, so
  following it leaves the Yard page as it was; a screen reader hears that it does, and text copied
  from the block does not hold those words. A link written to a file, or to an address that begins
  with `//`, is drawn as its text, and an image or a link within a link as its text.
- Following a footnote on the Yard page, a link to a heading of its block, or another link to a
  place within the page, brings that place into view and moves the focus to it, where it used to
  replace the Yard Log shown; opened in a new tab, it shows that same Yard Log.
- A link to the address of a Yard Log, written as its route or as the page's full address, opens
  that Yard Log in the same tab.
- A table column that a block's Markdown aligns to the right or to the center stays so aligned.

## 2.4.1 (2026-11-22)

- `loft review --base` reviews an assertion whose `mentions` entries alone changed as `changed`,
  as `loft status --base` already lists it; it used to leave such an assertion out, and to call
  one that moved and changed its `mentions` `moved`. Each node of the packet now carries
  `mentions`, the keys of the nodes and decisions it mentions in the order of their keys, so a
  changed assertion shows what it mentions beside what it mentioned at the base. A Feature also
  carries `realizes`, the keys of the Components it realizes, and a Component `scopedTo`, the keys
  of the Products it is scoped to, each in the order of their keys; and every node of the packet,
  the scope and the nodes beside it included, is `changed` where its own content or any of these
  entries differ from the base's, as `loft status --base` counts it. The output follows the
  schema `loft-review/2`. `loftspec::review::Fact` gains the fields `mentions`, `realizes` and
  `scoped_to`, and is now `#[non_exhaustive]`: code outside `loftspec` reads a `Fact` but no
  longer builds one, and later fields will not break it.
- `loft remote set` and `loft remote login` refuse a remote whose challenge names its protected
  resource metadata, or whose metadata names its protected resource, on another origin than the
  remote's address. The refusal comes before anything is asked of that origin, before a client is
  registered and before a browser opens, and the error names both addresses. A sign-in used to
  follow the challenge to any `https` address, and to accept metadata whose path named a resource
  on another host or port, so an address committed to a manifest could lead you to consent at
  another remote's authorization server and then receive the access token issued for that remote.
  Two addresses lie on one origin when they have the same scheme, host and port, the host compared
  without regard to case and a missing port read as the scheme's default. This also refuses a
  remote that you reach through another name than the origin on which it serves its metadata and
  resource, such as a port forward to `127.0.0.1`, `localhost` for `127.0.0.1`, a name with a
  trailing dot or a CNAME, and a sign-in kept for such a remote counts as none. Name the remote by
  an address on the origin that the refusal names, with `loft remote set`, which signs you in to
  that address; once the manifest names it, everyone else signs in with `loft remote login`.
- A sign-in that an earlier `loft` kept under a remote's address, for a protected resource on
  another origin, counts as no sign-in: it is neither refreshed nor sent, and `loft remote set`
  signs in anew. `loft publish` and `loft pull` refuse with an error of its own, which names the
  address and that resource. It says that `loft remote set` with an address on that resource's
  origin names the remote by it and signs you in to it, and that `loft remote login` signs in
  again once the remote serves its resource on the address's origin. A kept sign-in whose
  resource does not read as an `https` or `http` address counts as none too, with the error for
  no sign-in.
- `loft skill install --server <origin>` reads the origin as `loft` reads every address, with the
  parser its requests use. A text that does not read as an address with a scheme and a host, such
  as one holding a space or a host outside ASCII, or one whose scheme is empty or does not begin
  with a letter, is now a usage error that exits 2 and opens no connection, as a path, a query or
  a fragment already was; the install used to refuse some of them with exit 1. The origin is
  written with its scheme and host in lower case, without user information or the scheme's
  default port.
- `loft remote set` explains an address that is not a document's remote. A Loft server gives each
  document the address `https://<host>/loft/t/<tenant-slug>/api/v2/documents/<documentKey>/remote`,
  where `<documentKey>` is the `documentKey` in `spec/loftspec.yaml`, and `loft` adds each call's
  path under it. When the first, unauthenticated call gets no sign-in challenge back, the error
  now names the request it made, `GET <address>/head`, and the status. For an answer a wrong
  address gives, such as 404, it also says the address may not be a document's remote, gives that
  form with the manifest's `documentKey` filled in, and says that `loft remote set` replaces the
  manifest's `remote`; a rate limit, a timeout or a server error does not. Before, a server's own
  address answered 404 and the error said only that no `Bearer` challenge came. `--help` gives the
  form, with the manifest's `documentKey` when run beside `spec/`, the docs and the agent skill
  state it, and the skill asks for the host and tenant slug rather than guess them.
- The Yard page can open from another device, such as a phone in your tailnet, where you can
  answer as on the machine. Name the addresses the page server listens on beside `127.0.0.1`
  with `loft yard serve --listen`, once for each, `0.0.0.0` for every network, or with the
  Claude Code plugin's new `yardListen` setting; by default it still listens on `127.0.0.1`
  alone. Anyone who reaches a named address can read the page and answer for you, which the
  agent takes as your word, so leave a public network unnamed. An address the machine does not
  have yet is taken once it appears, and `Host` and `Origin` are checked against the address a
  request reached. A `loft yard serve` that would listen on other addresses than the running
  page server of its version replaces it, and each Claude Code session runs one when it starts,
  within its first 30 seconds, so a changed `yardListen` takes effect with the next session; every
  other `loft yard serve` that the plugin or the Codex watch runs is given `--join` and joins the
  running page server, or, where none runs or in place of an older one, starts one where the last
  page server listened, so a recovery never opens the page wider than the last session start or
  `loft yard serve` left it; a start that does not come to serve leaves those addresses as they
  were. The page and `loft yard page` suggest `loft yard serve --join`. `--listen ::` and
  `::ffff:0.0.0.0` are refused, since on Windows `::` would leave `127.0.0.1` unreached; `0.0.0.0`
  names every address.
  The yard protocol is now 4, and the plugin passes `--listen` and `--join` only to a `loft` that
  speaks it; a Claude Code plugin from before it leaves Yard Client off with this `loft`, so
  update the plugin with `loft`.
- The Yard page opens its panel of what waits whenever the person opens a branch's Yard Log where
  something still waits, including one they saw earlier in the visit. Moving to another worktree's
  Yard Log and back used to leave the panel closed, with no form to answer or reject in, though
  the page's head still counted what waited.
- Yard Log's session files no longer change the working tree between an agent's commands. The
  page server keeps each session's token totals, activity and consultation counts in git's own
  directory for the worktree, under `yard/<branch>.sessions/`, and each write of Yard Log, a close
  included, saves the copies that changed into `.yard/<branch>/` through its journal. An agent can
  commit, switch branches, pull or stash without first clearing Yard's files, and no temporary
  file of Yard's lands in the tree. The page and every reader take the copy in git's directory
  first, so the page still follows a session as it works.
- A plan that a host which answers `ExitPlanMode` itself ends, such as T3 Code, stays open on the
  Yard page, and the agent is told to wait on it with `yard_wait`. Such a plan used to be recorded
  as rejected by the person, though nobody had seen it. Only Claude Code's own rejection counts as
  the person's, and a call an interrupt stopped is withdrawn.
- The agent's `yard_wait` on a plan such a host ended is no longer refused. In 2.4.1-alpha.1 the
  plugin's PermissionRequest hook, which still runs beside the host, held the plan's lease until
  the person decided, so their decision on the page never reached the agent. The hook now watches
  the plan without the lease, and the note telling the agent to wait comes before the host's own
  words.
- The release workflow publishes the crates without building them a second time after the
  maintainer's approval: the check job's dry run has already built each crate from its package on
  the tag's commit.
- A `spec-change` view on the Yard page draws a changed Constraint or Quality Attribute as a box
  of its own, inside the panel of the Product, Feature Group or Feature that holds it, or beside
  the Component that holds it. A change to one used to mark the box of the node that holds it as
  changed, although that node had not changed, and showed it only in the diff. A report recorded
  before keeps its drawing.
- A `spec-change` view draws a changed Section as a box of its own, headed `Section`, inside the
  panel of the Product, Feature Group or Feature that holds it, or beside the box of any other
  node that holds it. A change to a Section used to mark the box above it as changed, and
  choosing that box found no entry in the diff.
- A `spec-change` view shows a decision whose only change is a subject added or removed: the
  decision is drawn as changed, each subject it gained is drawn so that its edge has an end, a
  subject it lost has no edge, and its entry in the diff lists the subjects added and removed with
  their roles. Such a decision used to be missing from the view altogether.
- A `spec-change` view no longer draws a retired or superseded decision as changed only because
  `loft fmt` now names a node the branch removed by its former label, in a subject, a driver or a
  consequence. `loftspec` compares decisions in `diff::decision_changes`, which reads each former
  label as the node it names, and `Bindings::former` finds the node a departed label named.
- `loft status --base` lists the decisions added, changed and removed, after the nodes of each
  list, with the kind `decision` and the title as the name. It lists as changed a node whose
  `realizes`, `scopedTo` or `mentions` entries changed, and a decision whose `mentions` entries
  changed. Such a change used to be missing, and so was every decision. Its JSON is now
  `loft-status/3`. `loftspec`'s `content_changes`, `node_changes` and `decision_changes` count
  those entries too.
- A `spec-change` view draws a node whose `realizes`, `scopedTo` or `mentions` entries changed,
  and a decision whose `mentions` entries changed, as changed, and no longer draws a `realizes`
  edge the branch removed between two nodes the tree still holds.
- A `spec-change` view draws a node the branch removed beneath its parent where the tree now
  holds that parent, so that a node that moved is drawn once, in its new place. A box could name
  as its parent a box that was not drawn, which left the moved node outside its Feature's panel
  and that Feature's old panel drawn empty.
- A `loft` block records the whole report its view gives, however long. A list of more than
  1,000 items used to be cut to its first 1,000, with a count of the items left out, which lost
  part of Yard Log's history of the work.

## 2.4.1-alpha.3 (2026-11-20)

The third prerelease of 2.4.1: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.1-alpha.3`. It lets you try the Yard page from
another device, such as a phone in your tailnet, with `loft yard serve --listen` or the Claude
Code plugin's `yardListen` setting; update the plugin with `loft`, since the yard protocol is now
4. It also lets you try connecting a document to a Loft server at the address the server gives
it, `https://<host>/loft/t/<tenant-slug>/api/v2/documents/<documentKey>/remote`, with an error
that names the refused request and shows that form, and a sign-in that refuses a remote whose
metadata or resource lies on another origin. The Yard page now opens its panel of what waits
when you return to a Yard Log where something waits. Everything 2.4.1-alpha.2 let you try is
here too, and the entries under Unreleased below list everything 2.4.1 will hold.

## 2.4.1-alpha.2 (2026-11-18)

The second prerelease of 2.4.1: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.1-alpha.2`. It lets you try a plan that a host
such as T3 Code ends, now decided on the Yard page and answered to the agent: in 2.4.1-alpha.1
the plugin's own hook held the plan, so the agent's `yard_wait` on it was refused and the
person's decision never reached it. Everything 2.4.1-alpha.1 let you try is here too, and the
entries under Unreleased below list everything 2.4.1 will hold.

## 2.4.1-alpha.1 (2026-11-17)

The first prerelease of 2.4.1: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.1-alpha.1`. It lets you try Yard Log that no
longer changes the working tree under an agent's git commands: each session's token totals,
activity and consultation counts are kept in git's own directory and enter `.yard/` only with a
write of Yard Log. It also lets you try a plan that a host such as T3 Code ends staying open on
the Yard page instead of being recorded as rejected, and the `spec-change` view's drawing of
Constraints, Quality Attributes, Sections and decisions. The entries under Unreleased below list
everything 2.4.1 will hold.

## 2.4.0 (2026-11-17)

- The specification, the code, the skill and the plugins are written in American English, and a
  guard keeps them so. The Codex notification ledger now writes `canceled` and still reads the
  British spelling an older `loft` wrote. In `loftspec`, `ElementId::labeled` replaces the
  former British spelling, which stays as a deprecated alias.
- Yard measures how far an agent's work is led by the specification. The Claude Code mod and
  the Codex hook give each tool call that reads or edits files the classes of what it touched,
  `spec`, `code` or `other`, and name the `loft` subcommands a shell command runs; the yard
  protocol is 3, and an adapter declares `consults` to be counted. The page server keeps each
  session's consultation file beside its token totals: six counts in all, by stage and by agent,
  whether a stage's specification was consulted before its code was first edited, and an
  estimate of the context tokens each class brought in. `loft yard consultation` reports their
  sums as a table or as JSON; the Yard page shows a line beside each stage, in the timeline and
  the Gantt chart, and a Consultation view that charts them. The page server tells the Claude Code
  mod the trees it serves, by their real paths and as its session spells their tops, so both
  adapters class a path in any served worktree alike.
- `LOFT_YARD_HOME`, given an absolute directory, keeps what belongs to the machine there in
  place of `~/.yard/`, so a `loft` under development runs a page server and session records of
  its own beside an installed one. `loft yard protocol` reports that directory as `home`
  (schema `loft-yard-protocol/2`).
- `/yard-pane` in Claude Code opens a pane on the branch's Yard Log, the Yard page's companion: the
  stage in hand with its active tasks, and what waits on you, oldest first, with lettered option
  cards to answer there. Answers are recorded on the channel `terminal`, as in Claude Code's own
  dialog, and a block answered first elsewhere keeps that answer. In Claude Code Desktop the
  command also opens the Yard page itself in Desktop's browser pane, at the session's branch, and
  shows its tab again on the next run; elsewhere the pane links the page, and the command answers
  with the page's address and a suggestion to open it. The pane's colors follow each surface's
  light or dark.
- `loft yard page` prints the Yard page's address for the worktree and its branch, with a line on
  what the page shows, or says that no page server runs, or that one runs but does not serve the
  tree yet. In Codex, which offers a plugin no command of its own, the skill `$loft:yard-page` has
  the agent run it and relay its words.
- Every `loft yard` command gives the page's address where the run may not write the machine's
  home, as in Codex's sandbox, once the page server serves the tree: finding the page server only
  reads its lock, and a tree already served writes nothing.

## 2.4.0-alpha.2 (2026-11-13)

The second prerelease of 2.4.0: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.0-alpha.2`. It lets you try following Yard Log
beside the session: `/yard-pane` in Claude Code opens a pane on the branch's Yard Log, where you
can answer what waits on you, and in Claude Code Desktop it also opens the Yard page in
Desktop's browser pane. `loft yard page` prints the page's address, which Codex relays through
`$loft:yard-page`, and the page's address now reaches a sandboxed run such as Codex's.
`LOFT_YARD_HOME` runs a `loft` under development beside an installed one. The entries under
Unreleased below list everything 2.4.0 will hold.

## 2.4.0-alpha.1 (2026-11-10)

The first prerelease of 2.4.0: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.4.0-alpha.1`. It lets you try measuring how far an
agent's work is led by the specification: the Claude Code mod and the Codex hook class each call
that reads or edits files as `spec`, `code` or `other`, `loft yard consultation` sums them by
stage, session and agent with an estimate of the context each class brought in, and the Yard
page shows a line beside each stage and a Consultation view. The entries under Unreleased below
list everything 2.4.0 will hold.

## 2.3.0 (2026-11-05)

- The Yard page wears Loft Web's design. A sidebar lists the Yard Logs under Loft's wordmark and
  folds to a rail; beneath the branch shown lie its views, Timeline, Gantt chart and a new
  Tokens view. The Yard Log shown has a head that names where it lies, sums up its stages and
  holds its controls. The timeline is a list of stages beside a pane of the stage chosen, each
  scrolling on its own, with the stage and block chosen kept in the address and a splitter whose
  width the browser keeps. Labels, change chips and a decision's table follow Loft Web's marks,
  and only what floats over the page keeps a hard shadow.
- The Yard page draws a `spec-change` view and each flowchart of a block's Markdown itself, laid
  out by ELK in the page's own marks. A spec change is a compact map of nested panels and chips
  in its block and full cards once expanded, each changed box saying how in a word and a colour,
  and pointing at a box outlines what it joins. Questions are cards, three to a row, with the
  person's own words beneath and a button that clears the choice. A `findings` view groups its
  findings by rule, counting those new on the branch and those there before, one aligned line
  each; a `decision` view lists its options once, as a compact table of ratings, with its outcome
  first. The pane holds its stage within 900 pixels, and the list and the pane keep their scroll
  while the Yard Log changes.
- A document can be connected to a remote that publishes it for everyone who works on it.
  `loft remote set <address>` signs you in, connects the document (creating it on the remote and
  importing the states the repository has already published), and names the address in the
  manifest as `remote`, beside `connected: true`, for every clone to share. The sign-in is
  standard OAuth: discovery from the remote's challenge, dynamic client registration, and PKCE
  on a loopback redirect opened in your browser (`--no-browser` only prints the address). It is
  yours alone, kept by address in `loft/remotes.json` in your configuration directory, written
  `0600`, and refreshed before it expires; `loft remote login` signs in again and
  `loft remote remove` disconnects the document and forgets the sign-in.
- `loft publish` of a connected document publishes through its remote: it sends the change from
  the state its lock names under a retry key, so a publish whose answer was lost is replayed,
  and writes the labels and lock the remote returns once their roots agree with the tree. A
  remote that has moved on is refused with a pointer to `loft pull`.
- `loft pull` brings a connected document's tree to its remote's head by a three-way merge,
  writing any conflict as a conflict record, or writes a published state (`--sequence`) or a
  branch's draft (`--branch`) over a tree still at its lock.
- `LOFT_REMOTE_ENDPOINT` and `LOFT_REMOTE_TOKEN` point a connected command at a remote with a
  token of its own, bypassing the sign-in. `LOFT_REMOTE_TIMEOUT` sets how long a call may take
  (30 seconds by default), and `LOFT_REMOTE_WAIT` lets a command wait up to that many seconds,
  once, for a remote that asks it to try again later.
- `loft skill install --server <origin>` installs the skill package that a server publishes,
  such as a connected document's remote, into a skill directory of its own beside `loft-spec`
  (`.claude/skills/<name>/` and `.agents/skills/<name>/`, or only the hosts `--host` selects). It
  reads the server's manifest at `<origin>/.well-known/loft-skill.json`, checks the package's
  SHA-256 digest and length against it, and refuses an entry that is a link, holds an absolute
  path or a `..` segment, or is neither a file nor a directory, before anything is written. It
  enables no plugin and gives no setup report.
- The `loft-spec` skill teaches an agent to connect a document to a Loft server when you ask,
  with the address you give; to publish a connected document from any branch, with labels from
  the server; to run `loft pull` when someone has published first; and to ask you to run
  `loft remote login` when a sign-in lapses. The README and the publishing and command pages
  describe connected documents.
- An agent's work follows its working stage into another worktree, of the same repository or
  another. A session that worked in a worktree its host could not move it into recorded that
  work's plan, questions, tasks and token cost in the Yard Log of the worktree it started in.
  Now each agent works in the worktree whose Yard Log holds its working stage, else its own
  directory: the `loft yard` commands that act for an agent act there, the page server files
  each event there, and a submission is found where it was sent. Every Yard command takes
  `--tree` and each of the plugin's Yard tools a `tree`, to open a stage in another worktree;
  `close` and `published` stay with their own directory. A subagent in a worktree of its own
  follows only its own stage there. `~/.yard/` keeps the worktrees each session wrote in and its
  main agent's directory, and the yard skill says to open a stage in another worktree before
  working there.
- The Loft plugin reaches the page server on the port `loft yard serve` reports. Where another
  `loft` had started the page server on a port other than the plugin's `yardPort`, the plugin
  kept posting to its own port, and Yard recorded none of the session's turns, requests, tool
  calls or tokens. The events kept meanwhile are posted once it
  reaches the page server.
- A `loft yard` command adds its worktree to those the page server serves before it gives the
  page's address, so the link it gives always opens. Sessions that run `loft` without the mod,
  such as those Claude Code Desktop starts in worktrees of their own, are on the page; their
  links answered "the page server serves no tree". The page now says that it does not serve a
  worktree and how to add it, where it said that the Yard Log's files could not be read.
- On Windows, the Yard page shows every Yard Log of the trees it lists. It said "The page server
  does not serve this tree" for each one, because the page server compared a tree's path as git
  writes it, `C:/repo`, with its canonical form, `\\?\C:\repo`.
- Every question on the Yard page ends with a free-form option, "In your own words": a radio
  button in the group for a question that takes one option, and a checkbox sent together with the
  chosen options for one that takes more. Yard Log takes the person's own words for any question;
  an `ownWords` flag an agent writes is kept and no longer needed.
- The Yard page draws the diagrams of the blocks that wait on you in the panel of what waits,
  as it does in the timeline; a `mermaid` block of a waiting plan or question showed as code.
- `loft init` and `loft skill install` end with a setup report, as `next:` lines and as `setup`
  in their JSON documents (`loft-init/2`, `loft-skill/2`): whether the project is in a git
  repository, whether Loft's merge driver is registered, whether the `loft` that Claude Code's and
  Codex's hooks find on the search path is the running version, with how to install it or which
  `loftCommand` to set, and how to bring an installed Claude Code plugin to that version. The
  `loft-spec` skill tells the agent to act on it. The merge-driver suggestion that `loft init`
  printed is now part of this report.
- The marketplace that `loft init` and `loft skill install` write into `.claude/settings.json`
  is pinned to the running `loft`'s release (`ref: v<version>`), so a fresh machine installs the
  plugin of the same version; a rerun after an upgrade moves the pin.
- Yard Client works in Claude Code sessions signed in with a Team or Enterprise account, and on
  machines with managed settings, where Claude Code's built-in guard skips a user's mod hooks on
  its settings hook events. The session's and each subagent's Yard context, plan mode,
  compactions and the page's decision of a plan now come from the plugin's command hooks, which
  run the new `loft yard claude hook`, and the mod registers none of the hooks the guard skips,
  so its per-event notices are gone too. After `/clear` or a resume, the new session is briefed
  as continuing the one that ended. A compaction is recorded without its sizes or tokens on
  every machine.
- A session that continues another, after `/clear` or a resume, now holds that session's stages
  and tasks as well as its submissions and last-read revision: its briefing names the stage the
  ended session made active, it may change and reassign that stage's tasks as their owner, its
  native tasks mirror into it, and its tokens and activity count toward it. Each version it writes
  keeps its own session id.
- The Claude plugin registers its session's tree with a page server another session already
  runs, so the page shows that tree and takes its answers; before, it did so only where its own
  `loft yard serve` started the page server.
- A main agent's assigned tasks stay active across its turns, in Claude Code and in Codex. Only
  the end of a subagent's run, an interrupted turn or the session's end returns an agent's active
  tasks to open; before, the end of every turn of the main agent did.
- The `loft-spec` and `yard` skills say how `loft` and Yard behave today. Where Yard is in use, a
  change to `spec/` is committed only once the person has approved it there. The Claude Code skill
  also pre-approves `loft find`, `loft terms`, `loft status` and `loft review`, which write
  nothing.
- A question whose `AskUserQuestion` call Claude Code refuses, such as one with an option that
  has no description, no longer reaches Yard Log: the Claude plugin records a call only once its
  input has the shape the tool's schema takes.
- A prerelease, `vX.Y.Z-alpha.N`, `-beta.N` or `-rc.N`, is released from `develop` without
  `loft verify`: npm publishes it under the dist-tag of its identifier and GitHub marks it a
  prerelease, so neither offers it as the latest. `loft` orders a prerelease before the release
  of its numbers, in the update check and between page servers.
- A task can be assigned to an agent apart from who owns its stage, so parallel subagents can each
  work a task of their main agent's stage. Claude Code's task metadata and Codex's plan-step
  prefixes tie an agent's native progress to an existing task. A reassignment cannot overwrite
  the progress made on a task, and a task whose agent is seen to end returns to open. The page
  shows each task's assignee and each attempt at it apart, and an agent's activity and tokens
  count toward its assigned task's stage where that stage is unambiguous, without counting
  elapsed time twice.
- `loft yard serve --replace` asks the running page server to stop, whatever its version, and
  serves in its place, with every tree it served. A page server built before `--replace` stops
  only for a newer version, and the replacing run then fails, naming its process.
- `loft yard task <id> [--state --title --detail --type] [--mirror]` changes a task in place under
  Yard Log's lock, with no based-on revision, and `loft yard task --release` returns an agent's
  active tasks to open in one write. Both adapters mirror native task updates through it, so
  neither reads before writing or retries a stale write, and one rule keeps a mirror from
  changing another agent's task or reopening a finished one.
- `loft yard read --context` gives an agent its briefing: its working stage, its assigned tasks,
  the open submissions and what was answered since it last read, as fields and as text of at
  most 2,000 characters. The Claude and Codex adapters both give it at session start and mark it
  read, and neither repeats it with each prompt.
- Yard decides by one rule which stage is an agent's working stage, and files the agent's tokens,
  activity, mirrored tasks and briefing there. A subagent's own native tasks mirror into its
  working stage, assigned to it where it does not own that stage.
- The page server adds up Yard Log's token totals for the page. It keeps each session's host and
  the last description its adapter gave, which adapters now send only with a session's first
  event and at the start of each turn. A compaction that reports no tokens no longer leaves the
  totals incomplete, and an event whose token count cannot be used is kept with its tokens
  unreported, where before it was dropped.
- In Codex sessions, a cache-write count of zero that the adapter cannot verify is left out of
  the request's tokens, rather than counted, and kept under `usageSource.reported`. The adapter
  decides this as it records a request, by one rule that also covers requests still queued when
  they are delivered, and the page server counts every host's tokens as given, with no rule of
  its own for any host.
- Token totals files name their format, `format: yardtokens/2`. A page server leaves a file of a
  newer format untouched and out of its sums.
- `loft yard upgrade` settles token counts, under the page server's lock: it takes the unverified
  zeros that older Codex events counted out of their counts, in every event log on the machine;
  rewrites each Codex session's totals in an open Yard Log as replaying its events counts them;
  brings older totals files to the current format; and reports any failure to settle them beside
  what became of each Yard Log.
- On the Yard page, token details start folded while the summary totals stay in view, and the
  page remembers whether each Yard Log's details are folded across live updates and reloads.
- Each free-form answer on the Yard page has its own radio button or checkbox. Typing in it
  selects that option, clearing the text leaves it selected, and choosing another option keeps
  the text without sending it.
- The Yard page's panel of what waits keeps questions, plans and approvals in the order they
  were sent, however they are mixed, and submissions sent in the same second keep the order in
  which they arrived on the machine, whichever agent sent them.
- The Claude plugin records each agent's tasks, questions, plans and Yard tool calls in the order
  it made them. It chooses a new task's stage before Claude Code creates the task, and an
  interrupted call no longer holds up the ones after it.
- Yard's cards show when a block was created and when it was last updated, and keep their place
  in the timeline through edits, through grouping by mode and when a stage's order is reversed.
- In Codex sessions, Yard reads each request's token usage from a Codex app server already running
  on the machine, during the native turns it can identify. Cached input is counted apart from
  fresh input; a missing counter or a gap in observation stays unavailable rather than zero, and a
  reconnect imports no earlier totals. Each event has a stable identifier, so a retried delivery
  or a restarted page server never counts it twice.
  `loft yard codex watch --app-server-socket ABSOLUTE_PATH` names a socket of your own; otherwise
  it uses the daemon socket under `CODEX_HOME` or `~/.codex`, on Unix.
- Codex Yard delivers decisions: once every question, approval and plan of a submission has its
  answer on the page, `loft yard codex watch` tells the asking session's loaded thread through the
  same local app server, so the agent may end its turn after asking rather than wait. The
  notification names the Yard Log, submission and revision and tells the agent to read Yard
  before acting; it copies no answer. Each notification is saved before it is sent and is not
  sent again once acknowledged or read; interruption or the session's end disarms delivery until
  the person's next prompt, and a withdrawn submission sends none. Session context says whether
  notifications are available, and the agent waits explicitly where they are not.
- The Codex plugin includes its own Yard skill, composed from the shared workflow and Codex's
  instructions, and native hooks for local sessions. Questions and plans go to the Yard page,
  while Codex's own modes and permissions still decide. Review and trust the hooks once the
  plugin is installed. The hooks record activity; live token usage comes from the local app
  server.
- `loft yard codex hook` records native Codex activity in Yard, and mirrors each successful
  `update_plan` call into the caller's active stage. `loft yard codex watch` keeps each session's
  heartbeat, delivers its events within set bounds and recovers when the page server goes away.
  Where Codex reports no usage or no tool outcome, Yard leaves it unknown.
- `loft skill install --host codex|claude-code|all` chooses the hosts to install for, both by
  default. Installing for Codex alone leaves Claude Code's files and settings untouched. The
  installer keeps a skill directory that is a link to the skill's source, and refuses an invalid
  skill link.
- Yard's core assumes no host, and Claude Code reaches it through a native adapter. A session is
  identified together with its host wherever Yard uses it: ownership, continuations, liveness,
  stored events, each stage's accounting and the page. Yard protocol 2 reports what an adapter
  can do and tells unreported usage from zero, marking incomplete totals partial; the Claude
  adapter stays compatible with protocol 1. The yard skill is composed from a shared workflow
  and Claude Code's own instructions.
- The Claude Code plugin no longer shows the Loft status pane: its pane, its status-line entry
  and `/loft-status` are gone, and no session runs `loft` every 10 seconds to draw them. Yard Log
  and its page show the work on a specification instead. `loft status` stays a command, and the
  `baseBranch` and `loftCommand` settings stay for Yard Client.
- Yard Client: each branch's Yard Log, the record of what agents planned, asked, decided and did
  on it, kept in the `yardlog` format under `.yard/<branch>/`.
  - `loft yard` reads and writes it: `read`, `write` (with `--send` to send questions, approvals
    and plans), `wait` (holding a lease on the submission, at most 540 s at a time, and taking up
    a submission whose session is gone), `withdraw`, `close`, `published`, `answer`, `continue`,
    `protocol`, `upgrade`, and `serve`, the page server on the loopback interface. Each acts for
    a session and, for a subagent, its agent; Yard Log's root records the base branch it is
    merged into (the one `write --base` names, else the local branch git's reflog says the branch
    was cut from, else `--default-base`, else `develop`), and a read marks the revision read
    only with `--mark-read` and gives each `loft` block's report by its size unless `--reports`
    is given; a write is applied whole or not at all, under a lock in git's own directory; a
    `loft` block records a view of the specification's work from the same report `status`,
    `check` or `reconcile` gives.
  - `loft merge-driver` merges the files under `.yard/` record by record, and `--install`
    routes them to it; the next `loft yard` command settles what spans files.
  - The Yard page, served by `loft yard serve`: every Yard Log of the trees on the machine,
    live, with its stages and blocks, a Gantt chart, Loft's views, the tokens each stage took
    and what waits on the person, who answers and approves there. Mermaid ships with it,
    compressed.
  - The Loft plugin for Claude Code runs Yard Client in its mod: it adds the
    `yard_*` tools, puts `AskUserQuestion` and `ExitPlanMode` on the page beside Claude Code's
    own dialog, mirrors tasks, records each session's events and tokens, keeps one page server
    for the machine, and gives each session where its Yard Log stands. The `yard` skill teaches
    the agent to keep Yard Log. The plugin's new setting `yardPort` names the page's port.
  - A task has a type, `regular` or `fix`: a fix is work the person asked for to correct what was
    already done. The agent gives it in a task's metadata (`metadata: { type: "fix" }`), and the
    page marks each fix in the timeline and draws it in a tone of its own in the Gantt chart.
  - The `yard` skill has the person approve a change to the specification before it is committed
    and its build planned: the agent records its `spec-change` view over the working tree and
    sends an approval right after it, revising without a commit until the person approves. A
    requirement changed once the build's plan is approved is planned again only in the steps it
    touches.
  - New crates: `yardlog`, Yard Log's model; `yardlog-store`, its store; `loft-common`, the
    strict YAML subset, the key and the UTC time, which `loftspec` re-exports where it always
    had them; and `loft-ports`, the journaled save, the runner of git and the clock, beneath
    `loftspec-store`, whose API is unchanged.
- Settling a conflict of a document held in memory. `loftspec::conflict::settle` takes a
  document, a conflict's identifier and a `Settlement` (`Base`, `Ours`, `Theirs`, or
  `Value(ConflictValue)`) and gives a new document without that conflict record, as the reader
  reads it: a field takes the side's value, or the value given, checked against the field's
  shape; a conflict over the bindings adds the side's bindings to those the labels file holds;
  a conflict over `record` keeps the record or deletes it with everything beneath it, departing
  their bindings, removing every edge that names what it deleted, naming a node a retired or
  superseded decision references by its former label, and taking the deleted records' conflict
  records with them; a conflict over `parent` or `position` moves the record where the side puts
  it. Those three take a side only. Every refusal is a `SettleError`, including the reader's
  errors for a settlement whose document would not read. `codec::conflict_owner` gives the owner
  of the conflicts a record holds, and `ConflictOwner::own_record` the kind and key of the own
  record view it names.
- Functions on a document held in memory, without writing it and reading its files back.
  `loftspec::check::validated` validates a document at the sites its caller gives, without
  linting it, and `check::linted` lints it under the bytes of its `spec/lint.yaml`, without
  validating it, or gives the configuration's errors; for a document as the reader reads its
  written tree, each gives what `check` gives that tree. `codec::sites` gives the sites of the
  keys the files the writer writes carry, and `codec::write_sited` those files with them, without
  reading the files: the writer records where each key's value lands as it writes it.
  `publish::ReadTree::of_document` builds a publishable tree from a document and the text of its
  `spec/lint.yaml`: the tree `ReadTree::read` reads from the written files, its document in the
  order the reader reads it, or the same read errors. A document whose records hold only what the
  strict reader accepts is resolved from the records the writer builds, without parsing its
  files.
- `loftspec::codec::own_record` gives one record's own record view and digest by its
  `RecordKind` and key, without building any other record's: in a document that carries each key
  once, it is the entry `own_records` gives that record. A node is found by a walk that stops at
  it, with only the edges it writes; a binding by the key of the element it binds, departed or
  not. A kind and key no record carries give none.
- `loftspec::bindings::Bindings::record` records a binding whole, as `spec/labels.yaml` holds
  it: its label, kept where its prefix is no longer its element's kind prefix, as a promoted
  record keeps its label; its aliases and withdrawn labels in order; its departure; and the state
  and history a publish recorded in it. Recording each binding a labels file holds gives the
  bindings reading the file gives, which the reader now builds the same way. A binding of an
  element bound already, or of a kind that takes no label, is refused and changes nothing.
- `loftspec::ext::from_json` reads extension data back from the JSON `ext::to_json` writes it
  as, its exact inverse: it refuses, as a `FromJsonError` naming the JSON Pointer of the value
  and its `JsonProblem`, JSON that is not an object of namespaces, `null`, a number with a
  fraction or an exponent, an integer beyond ±9007199254740991, an empty array or object, and a
  mapping key that is not a letter followed by letters and digits, none of which the text form
  holds. `canonical::Digest::from_bytes` makes a digest from its 32 bytes, which `as_bytes`
  gives back, and `publish::PublishedAt` is ordered by the instant it names.
- The tree merger's result always reads. Where one side deletes a record and leaves it otherwise
  as it was, while a record the merge keeps references it, `merge_tree` keeps the record as the
  other side holds it, with every record beneath it, and gives it a conflict record over `record`
  whose deleting side is `null`, named by the identifier its holder, field and sides give it; a
  record it references is kept by the same rule. Before, it deleted the record and the result
  named a key that no record carried. Where both sides changed a field apart and its base value
  names a record both deleted, the field holds ours' value beside its conflict record. The merge
  driver, which sees one file, still deletes such a record and leaves the reference for
  `loft check` to report. A record that no place in the result can take, because a side changed
  the kind of its parent, is not kept, and `merge_tree` now refuses with
  `TreeMergeError::Unwritable` any result whose references do not resolve, where before it
  returned it. `MergedTree::document` is the document the result reads into, so a caller need
  not read the merged files again.
- `loftspec::codec::own_records` gives each keyed node, decision, registry entry and binding of
  a document its own record view and digest, by `RecordKind` and key: a stable identity of the
  record's own content, for tools that store or compare records one at a time. The view is the
  record as the writer writes it in canonical layout, as a JSON object of its fields, without its
  key, the records it holds and its conflicts; a binding is keyed by the key of the element it
  binds. `own_record_digest` digests a view under the new domain `loftspec/own-record/1`. Neither
  a record's children, its place among its siblings, its parent nor its key moves its digest, and
  no root holds it, so no content root, state root or golden vector changes.
- A command event's `time` is the hour of the system clock. It no longer follows
  `SOURCE_DATE_EPOCH`, which names the time of a publish, so a build or a test that fixes that
  time no longer sends events dated to it.
- With `--format json`, each read error of the tree names the reader's problem by its stable kind
  in `problem` (`syntax`, `unknown-field`, `duplicate-key`, …), beside the `kind` `read`; an
  error of any other kind has none. The schemas of the commands that read the tree state it,
  and those a release published name a new version: `loft-find/2`, `loft-fmt/2`,
  `loft-reconcile/3`, `loft-render/3`, `loft-status/2`, `loft-terms/2` and `loft-verify/2`;
  `loft-check/2`, `loft-publish/2` and `loft-review/1`, not yet released, state it too.
- `loftspec::edit` edits a document held in memory by key. `find` gives the node or decision a
  key names. `detach` takes a node out with every node beneath it and the edges they write, as a
  `Subtree`; `insert` puts a subtree under a parent, a node or the document's root, at a position
  in its list of nodes of that kind; and `move_node` moves a node, keeping its key and its
  subtree. A Component put at the root without a slug takes the one given with the root,
  `Parent::Root(Some(slug))`, and a root Component put under a Component leaves its slug. Each
  edit refuses, with a typed `Refusal` and the document unchanged, a key the document does not
  hold, a kind the parent cannot hold, a key it already carries, a position past the end of the
  list, a move beneath the node itself, a Component at the root with no slug and none given, and
  a node that would be written in a file another node holds, naming the file and its holder. No
  edit sets a slug its caller does not give: `codec::write` writes each node where its new parent
  and its slug place it. `kind::ParentKind` names what a node stands under, and `Index::carries`
  whether any element or entry carries a key.
- `loftspec::review::page` gives a page of the review packet of a tree and a base held in
  memory, each a document with the sites of its keys: the units as JSON, every next whole unit
  that fits under a limit of characters, a longer unit alone and marked `oversized`, with the
  page's number and the number of pages. It refuses a tree that holds a conflict record or a node
  without a key, and a page past the last. `loft review` prints the page it gives, so its output
  is unchanged; `loftspec::codec::site_fields`, `Site::fields` and
  `loftspec::query::element_fields` give the JSON fields of a site and of an element.
- `loftspec::diff::compare` compares two versions of a document held in memory, each with the
  text of its `spec/lint.yaml`, matching nodes and decisions by key. Each node is reported added,
  changed, moved, removed or reordered, and each decision added, changed or removed, with its
  whole record in each version that holds it, as the text form writes it; a node's record leaves
  out the nodes beneath it, whose order is reported apart. The Products' order, and which of the
  tag and category registries, the term list, the lint configuration and the bindings differ,
  are reported too. A version that holds a node without a key or a conflict record is refused.
- Two lint rules of decision history, both warnings that refuse no publish. `V2-010` reports a
  decision published as accepted, rejected, superseded or retired whose meaning has changed
  since, judged by its decision history hash against the `publishedHistory` its binding records,
  so an edit to a node it names is no edit to it; a decision superseded or retired since it was
  published as accepted is compared as if still accepted. `V2-011` reports a change of state that
  the recorded `publishedState` does not allow (only a proposal may be accepted or rejected, and
  only an accepted decision superseded or retired) and a resolved decision deleted rather than
  retired. Both read only `spec/labels.yaml`, never a repository's history; `RuleId` gains
  `V2010` and `V2011`, and the schema `loft-check/2` lists both.
- `loftspec::check::lint_against` lints a tree and a base, two documents held in memory, under
  the tree's lint configuration, and splits the tree's findings against the base's as
  `loft check --baseline` does, with no path and no repository; `check_against` runs it over two
  trees read from their files.
- `loft publish --format json` writes the schema `loft-publish/2`, whose `givenBack` lists each
  label a publish gave back to a key that came back to its document, with its key. A connected
  document is published only through its remote, so `loft publish` refuses one.
- A lock may name the state view its state root was computed under, in `stateView`. State view 2
  adds the text of `spec/lint.yaml`, digested under `loftspec/lint/1`, to the state root, so a
  lock proves which lint configuration a state was published with. A tree without the file has
  the same state root under both views, and its lock names none. `loft publish` writes view 2 for
  a tree that has the file, so the first publish of such a tree after upgrading advances its
  publish sequence once. `loft verify` checks each lock under the view it names, so every lock
  published before still verifies, and refuses a lock that names a view it does not compute,
  naming that view and the highest it computes. `StateView` names the views.
- `spec/loftspec.yaml` may say `connected: true`: the document's labels and locks come from its
  remote. The field enters no root.
- A key that leaves the tree keeps its binding: `loft fmt` and `loft publish` mark it `departed`,
  with its labels and the counters as they were, so its labels are never given to another key. A
  retired or superseded decision that names such a node names it by its former label. When the
  key comes back, the publish gives it its label back, listed in `givenBack`, and the decision
  names it by its key again. A publish that would give back a label a decision still names under
  `formerLabel` is refused, and `loft fmt` settles it. At each publish a decision's binding also
  records `publishedState` and `publishedHistory`, which the decision-history rules read. None of
  these fields enters a root, and a binding's departure and records merge apart from its label.
- `loftspec::publish::publish` takes the repository state as an option, so a tree held in memory
  publishes without git, and says whether the publish is made as the document's remote:
  `Made::AsRemote`, the one publisher that allocates a connected document's labels, or
  `Made::NotAsRemote`. It gives `Publication::Published`, with the lock, the files to write, the
  labels given back and allocated, and the `Base` it was made after (sequence 0 and no state root
  without a previous lock); `Unchanged`, with the previous lock; or, for a connected document's
  publish not made as its remote, `Prepared`: the validated tree, its roots and its state root,
  and no lock. `publish_labels` and `record_decisions` give two of its steps apart.
- `loftspec::merge::merge_tree` merges three whole `spec/` trees, pairing records by key across
  files: a record moved to another file on one side and changed on the other comes out once, in
  the file the moving side gave it, with the change, and a record the two sides moved to different
  places is a `parent` conflict. The git merge driver still merges one file at a time.
- Each conflict record is named by an identifier, `ConflictId`: SHA-256 under
  `loftspec/conflict/1` over its holder, its field and its three sides, each side as the conflict
  record writes it, every scalar as text. It is derived, never stored, so two merges that write one
  conflict name it alike, and resolving another leaves it as it is. The validator lists a tree's
  conflict records in document order and names each by its identifier; `Conflict::id` gives it,
  and `Conflict::view` the JSON it is computed over.
- `loftspec::hash::decision_history_hash` and `decision_history_view` give a decision's history
  hash, under `loftspec/decision-history/1`, and the view it is computed over. No root holds it.
- A Feature Group may hold Quality Attributes, for a quality its Features share; its record
  writes them after its Constraints. A Product holds none. A Feature Group without them keeps its
  content hash, so the Format stays `loftspec/1`: every tree written before reads and hashes as
  before, and a tree that uses this is refused by an older `loft`. The v1 converter carries a
  Quality Attribute under a Feature Group tier section across, and still refuses one under a
  Product or a Requirement, and a Constraint under a Feature, naming both nodes.
- `loftspec::convert::v1::convert_keyed` converts a v1 export under a document key the caller
  names. An export with no node, registry entry or decision, as a document's first published
  state can be, becomes an empty document under that key, derived from the export's state; an
  export whose elements carry another document is refused as `OtherDocument`, naming both.
  `convert` still refuses an empty export, which names no document.
- `ConvertError::kind`, `ExportError::kind` and the reader's `Problem::kind` name each error by a
  kind that stays the same from release to release (`containment`, `missing`, `no-document`,
  `duplicate-key`, …; `syntax`, `eof` or `data` for an export that is not a v1 export), so a tool
  that runs the converter or the reader over many inputs can count what went wrong by kind.
- The library also gives `loftspec::diff::content_changes`, the added, changed and removed nodes
  without the moved, which spares indexing both trees; `loftspec::query`, how a key, slug or
  label names an element, which `loft find` and `loft review --node` share, so a key now names a
  node in any case for both; `Finding::identity`, what makes a finding of one tree the same as one
  of another; and `DecisionState::outcome`.
- `loft init --no-plugin` and `loft skill install --no-plugin` write the skill and leave
  `.claude/settings.json` as it is: not created, not read, and not named in the request to
  commit. It suits a project that runs a skill built from source rather than the released
  plugin. `loft init` refuses `--no-plugin` with `--no-skill` as a usage error.
- `loft check --baseline <revision>` lints the tree at the commit where HEAD left the revision
  too, under the working tree's `spec/lint.yaml`, and marks each finding `introduced` or
  `preexisting`; the base's findings the tree no longer holds are listed as `resolved`. A
  finding is the same at both sides when its rule, subject keys and term are, so a moved node or
  a changed count in a message is no new finding, and repeated findings pair by body line first.
  `--fail-on` then gates on introduced findings only, and the text prints only those, then a
  count. The output follows the schema `loft-check/2`: each finding may carry `change`, and the
  document `resolved` and `baseline` (the revision, the commit, the `loft` version and the
  digests of both lint configurations, and whether they agree). A base it cannot read is an
  error of the new kind `base`.
- `loft review [--base <revision>] [--node <node>] [--max-chars <n>] [--page <k>]` gathers the
  context each assertion (a Requirement, criterion, Constraint or Quality Attribute) is read
  against, and judges nothing. Each assertion lands in the unit of its scope, the Feature or the
  node that holds it, with the nodes above the scope and their Constraints and Quality
  Attributes, a Feature's Requirements with their criteria, the Components it realizes with
  those above them, the decisions that name, are driven by, bear on or mention an assertion or
  the scope, and the terms the assertions use. With `--base`, only the assertions the branch
  added, changed, moved or removed are reviewed, each beside its node at the base. `--node`
  narrows the review to a subtree by key, slug or label. The packet is JSON, paged by whole units
  of at most 50000 characters unless `--max-chars` says otherwise, and the text output is an
  index of the page. It follows the schema `loft-review/1`, and the command event names
  `review`.
- The `loft-spec` skill asks for fewer approvals: within a specification task the user asked
  for, edits of `spec/`, the `loft` checks and reviews and commits on the working branch need
  none; questions that change the content are asked once, up front; and only a push, a merge
  into a shared branch, a publish, deleting a branch, rewriting history or superseding an
  accepted decision is asked each time. Its review of a change starts from `loft check
  --baseline` and `loft review --base`, adds precedence to the contradictions it looks for,
  disposes of each finding, and fixes a large review in waves. The writing rules add ownership
  apart from realization, guarantees rather than provisioning and the document's conventions;
  changing a product and publishing add their git practice; and a new reference, "Choosing the
  next change", finds and plans what to build next from the published states.
- The `yard` skill is followed without being asked: its description names planning, building,
  fixing and reviewing a change on a git branch, and every briefing of a branch, Claude Code's and
  Codex's alike, tells the agent to follow it. It teaches three more habits: plan at the start of
  each branch that builds a change (`EnterPlanMode` in Claude Code; in Codex, the planning
  workflow and a suggestion to switch to Plan mode); keep one note of the issues met and fixed in
  each stage that builds; and split large work into waves, branches cut from a parent branch that
  each run their own Yard cycle and end with a review (`/simplify`, then `/code-review` in Claude
  Code; `codex review --base <parent>` in Codex).

## 2.3.0-alpha.5 (2026-11-04)

The fifth prerelease of 2.3.0: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.3.0-alpha.5`. Since 2.3.0-alpha.4 it lets you try
the Yard page in Loft Web's design, with spec changes and flowcharts drawn by the page itself,
questions as cards, and findings and decisions that read at a glance; the yard skill followed
without being asked, with a plan at a branch's start, an issue note for each stage that builds
and waves; `loft skill install --server`; and the Yard page on Windows. The entries under
Unreleased below list everything 2.3.0 will hold.

## 2.3.0-alpha.4 (2026-11-01)

The fourth prerelease of 2.3.0: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.3.0-alpha.4`. Since 2.3.0-alpha.3 it lets you try
the client side of connected documents: `loft remote set`, `login` and `remove`, a connected
`loft publish`, and `loft pull`. It is a preview of the command line alone: no public remote
accepts a connected document yet, so for now these commands reach only a remote you run
yourself. The entries under Unreleased below list everything 2.3.0 will hold.

## 2.3.0-alpha.3 (2026-10-30)

The third prerelease of 2.3.0: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.3.0-alpha.3`. Since 2.3.0-alpha.2 it lets you try an
agent's work following its working stage into another worktree, of the same repository or
another, so that the plan, questions, tasks and token cost of that work are recorded in that
worktree's Yard Log; and the Loft plugin reaching a page server that another `loft` started on
another port. The entries under Unreleased below list everything 2.3.0 will hold.

## 2.3.0-alpha.2 (2026-10-29)

The second prerelease of 2.3.0: `npm install @ask-loft/loft@alpha`, or
`cargo install --locked loft-cli --version 2.3.0-alpha.2`. Since 2.3.0-alpha.1 it lets you try
sessions that run `loft` without the mod on the Yard page, such as those Claude Code Desktop
starts in worktrees of their own; a free-form answer to every question on the page; the
diagrams of what waits on you drawn in its panel; and the setup report that `loft init` and
`loft skill install` end with, with the marketplace pinned to the running `loft`'s release. The
entries under Unreleased below list everything 2.3.0 will hold.

## 2.3.0-alpha.1 (2026-10-28)

A prerelease of 2.3.0, for trying what `develop` holds before the release:
`npm install @ask-loft/loft@alpha`, or `cargo install --locked loft-cli --version 2.3.0-alpha.1`.
It lets you try Yard Client in Claude Code sessions signed in with a Team or Enterprise account
and on machines with managed settings, a session that continues another after `/clear` or a
resume and keeps its stages and tasks, a main agent's tasks staying active across its turns, and
the `loft-spec` and `yard` skills brought up to date. The entries under Unreleased below list
everything 2.3.0 will hold.

## 2.2.1 (2026-10-21)

- `loft reconcile` locates a linked test in a `.java` file in its syntax tree, parsed with the
  pinned tree-sitter Java grammar: a method or a class, at any depth of classes, interfaces,
  enums and records, with the annotations and modifiers written before it. Its digest is recorded
  as for any other located test, so a Java test rewritten after its link was accepted is reported.
  A Java test that was found only as a word before now reports `TR-010` where a part of its file
  that the grammar does not parse may cut it short.

## 2.2.0 (2026-10-18)

- `loft status [--base <revision>]` reports where the tree stands: the lock's publish sequence,
  publication time and state root, and the first root of the tree that differs from it; the
  branch, the uncommitted paths under `spec/` and a stopped merge or rebase; and with `--base`
  the nodes added, changed and removed since HEAD left the revision, each with its key, label,
  kind, file, line, column and name. A node changed when its own content changed, so an edit is
  not a change of each of its ancestors, and a move is no change. It writes nothing, exits 0
  whatever it finds, and sends no command event, since an agent host may run it every few
  seconds. Its output follows the schema `loft-status/1`.
- The Claude Code plugin shows the Loft status pane in a project that holds `spec/`: the checks
  of the loop with the next step, the nodes the branch changed since its base, the criteria it
  touched that still lack a reviewed test, the file the agent is writing, and a status-line
  entry. `/loft-status [<revision>|auto]` opens it; the settings `baseBranch` and `loftCommand`
  choose the base and the command that runs `loft`. It needs a `loft` with `loft status`.
- `loft init` and `loft skill install` also enable the Claude Code plugin `loft@ask-loft` in the
  project's `.claude/settings.json`: the marketplace `ask-loft`, from GitHub's `Ask-Loft/loft`, and
  the plugin on, so Claude Code offers the plugin to whoever trusts the project. Every other
  entry of the file is kept in its order, an entry it already sets is kept (an opt-out
  included), and a file that is not a JSON object is left alone with the entries to add by hand.
  `--no-skill` leaves the file out too.
- Both plugin marketplaces are now named `ask-loft`: install with `/plugin install loft@ask-loft`
  in Claude Code and `codex plugin add loft@ask-loft` in Codex.
- `loft reconcile` locates each linked test in its file's syntax tree, parsed with tree-sitter,
  for Rust (a function, also inside a macro such as `proptest!`), TypeScript, TSX and JavaScript
  (a call to `it`, `test`, `describe`, `context`, `specify` or `bench`, also through `.only`,
  `.each(…)`, `.skipIf(…)` and the like), Python (a function or class with its decorators) and Go
  (a function, a method, or a `t.Run` subtest), in parentheses or not; an escape in a name is
  read as the language reads it, so a JavaScript surrogate pair is one character and Go's `\x` and
  octal escapes are bytes read as UTF-8. It
  records each located test's digest, the SHA-256 of its tokens without comments, as the test's
  `body` in the trace file, so a test rewritten after its link was accepted is reported. What a
  formatter changes does not count: whitespace between tokens, a comma directly before a closing
  bracket (except in Python, where `(x,)` is a tuple), a Python line broken inside brackets or
  after a backslash, CR LF line endings, and comments, also inside a macro. JSX text is read as
  JSX reads it, so spaces within a line count and the indentation around a line break does not.
  A line break that changes what JavaScript means, such as one after `return`, is not seen
  either.
  - `TR-006` (warning): a located test whose digest differs from its `body`; `--accept-stale`
    accepts it.
  - `TR-007` (info): a test found only as a word, in a file no grammar parses or under a name no
    test of the file carries, whose content is not tracked.
  - `TR-008` (info): a literal in backticks in the node's name that the source of none of its
    tests holds.
  - `TR-009` (warning): a test whose body was recorded but that is now found only as a word, as
    when it was renamed and its old name is left in a comment; accepting its link removes the
    body, after which the test is `TR-007`. `--accept-stale` accepts it.
  - `TR-010` (warning): a test that holds, or is followed before the next test by, a part of its
    file the grammar does not parse, given by line, column and text, or the token missing. The
    grammar may have cut the test short, so its link cannot be accepted until the file parses
    there; the other tests of the file are unaffected.

  Accepting a link records its tests' bodies, and any accept also records the body of every
  located test that has none. `--accept-stale` writes the trace file when it records a body even
  if it accepts no link, so a reviewed project adopts bodies with no new review; the output gives
  the number recorded.
- The trace file's format is now `loft-trace/2`, which adds a test's `body`; `loft-trace/1` is
  still read and is rewritten as `loft-trace/2` on the next accept. An older `loft` refuses a
  `loft-trace/2` file, so everyone who reconciles a project needs this release.
- `loft reconcile --format json` writes the schema `loft-reconcile/2`: the rules `TR-006` to
  `TR-010`, `recorded`, the number of bodies recorded, and a `tests` list with each linked test's
  node, file and name, whether it was located, and the first and last line of each location.
- A test file path that steps up and back inside the project, such as `tests/../tests/a.rs`, is
  found, and a test name is found as a whole word where it overlaps a part of a word. A path that
  names something other than a regular file, such as a named pipe, is `TR-004` at once instead of
  waiting on it.
- A specification can name its concepts in a term list, `spec/terms.yaml`: each term a `name`,
  a `definition` and the `aliases` the prose should not use for it. The file is optional, and a
  document without terms keeps its content and state roots. With terms, the content view holds
  a term list root after the decisions root, the JSON export a `terms` member, and the Markdown
  projection a Glossary after the Domain Vocabulary. An older `loft` refuses a tree with
  `spec/terms.yaml`, so everyone working on a project needs this release once it adds one.
- `LQ-010` (warning) reports an alias of a term in the name, statement or body of a node, in any
  case and with or without a final plural. `SH-011` (warning) reports a name or alias that two
  terms carry, or an alias equal to its own term's name. A project without terms sees neither.
- `loft terms [--format json]` prints the term report: groups of names that may denote one
  concept, for the user to decide in the term list, and the subjects of each Product's
  statements. `TD-001` finds one qualifier before head nouns of one noun group ("audit entry",
  "audit row"), `TD-002` one name written as one word and as two ("change set", "changeset", or
  an identifier such as `ChangeSet` written as prose), and `TD-003` one phrase with an
  abbreviation and in full ("tenant admin", "tenant administrator"). A group whose every name is
  a term or an alias is not listed again. The command exits 0 whatever it lists and writes
  nothing; its output follows the schema `loft-terms/1`, and its command event names `terms`.
  `loft check` never runs these rules.
- `spec/lint.yaml` configures `TD-001`..`TD-003` like the lint rules. The noun groups
  (`nounGroups`) and the abbreviations (`pairs`) are a new kind of option, named groups of words,
  edited by `replace`, or by `extend` and `remove`. The defaults are published with the other
  lint defaults, and the function words a phrase neither begins nor ends with as
  `testdata/golden/function-words.txt`.
- The `loft-spec` skill teaches the agent to read the term list before writing, to run
  `loft terms` after writing, and to put each group to the user and record the answer.

### Breaking for library users

- `loftspec`: `Document` gains `terms`, `Roots` gains `terms`, `Role` gains `Terms`,
  `ConflictOwner` gains `Term`, `Order` gains `ByText` and `RuleId` gains `Sh011`, `Lq010` and
  `Td001` to `Td003`. `loftspec::lint::report` holds the term report.

- `loftspec::trace`: `Test` gains `body` and is built with `Test::new`; `Reconciled` gains
  `found`, what was found of each test; `TraceRule` gains `Tr006` to `Tr010`; `FILE_FIELDS`,
  `LINK_FIELDS` and `TEST_FIELDS` are slices; `TestFiles` gains `tests`, which gives a
  `ParsedFile`, the tests a file holds, each with its `bytes`, and the `ParseError`s of the parts
  its grammar does not parse, none by default. `Found` has the outcomes `Located`, `Word`,
  `Unparsed` and `Missing`, and `Untracked::NoTest` carries the file's first `ParseError`.
  `TraceRule`, `Test`, `Reconciled` and the new `ParsedFile`, `LocatedTest`, `Lines`,
  `ParseError`, `Found` and `Untracked` are `#[non_exhaustive]`, so a later rule, field or outcome
  breaks no caller.

## 2.1.0 (2026-10-15)

- `loft import openspec [<dir>]` converts the main specs of an OpenSpec project, read from
  `openspec/` by default, into `spec/`, and writes `openspec-sidecar.json` beside it with the
  source of each node, including the requirement and scenario names. Each Requirement keeps its
  OpenSpec name and its metadata lines, such as `**ID**: AUTH-1`, as `{label, value}` entries in
  `ext.openspec`, and each Feature its capability id and any archive placeholder Purpose, so no
  tool data is left in a body. A Purpose that opens with a `TBD` or `TODO` marker is a
  placeholder kept there too. A statement whose `MUST` was written as `shall` keeps `MUST` in
  `ext.openspec.modal`, and one stored with a lower-case `shall` keeps `shall`. Headings above
  the first level-2 heading, and inside a requirement's child that is not a scenario, become
  nested Sections. The Product is named after
  the directory that holds the OpenSpec directory, or by `--product`. Active and archived changes,
  `config.yaml`'s `context`, and every place a project departs from OpenSpec's grammar are
  reported as findings (`OS-001` to `OS-015`; `OS-009` is retired) with their source file and line. OpenSpec states
  obligations in scenario bodies, which become criterion bodies, so the command also reports how
  many `V2-007` warnings `loft check` will give and the `spec/lint.yaml` entry that lowers them to
  info; it writes no lint configuration. In text, it ends with `next:` lines: run
  `loft skill install` where the skill is missing, register the merge driver as `loft init`
  suggests, and adopt the import with the skill's workflow. Its output follows the schema
  `loft-import-openspec/1`; the JSON document carries no suggestion.
- The `loft-spec` skill has a workflow for adopting an OpenSpec project: the import findings
  that ask for work, the `V2-007` entry for the adoption period, Components, criteria rewritten
  as checkable sentences, placeholder Purposes, Decisions and Constraints lifted from the
  project, and an OpenSpec projection kept with `loft render --openspec`.
- `loft render --openspec <dir>` writes the specification as the main specs of an OpenSpec
  directory, with `loft-render-map.json` beside them naming the node each requirement and scenario
  comes from, and prints each render finding (`OR-001` to `OR-012`). It refuses a main specs
  directory that already holds files other than ones whose names begin with `.`; `--force`
  replaces the main specs in it once every file is written, prints each one it removes, never
  removes below an entry beginning with `.`, and changes nothing else. It refuses a symbolic
  link on the way to a file it writes, two Features that would be written to one path (letter
  case aside), and any main specs directory that would lie under `spec/`. Without `--markdown`
  or `--json` it writes neither of the other projections. Its output follows the schema
  `loft-render/2`, which adds `removed` and `findings`.
- The command event is now `loft-telemetry-event/2`: its `command` may be `import openspec`.
- **Breaking (library):** a conversion's sidecar is a `loftspec::convert::SidecarFile`, its
  name with its bytes. `Imported::sidecar` is one, `FileStore::import` takes one, and the v1
  sidecar's name moves from `loftspec_store::fs::SIDECAR` to `loftspec::convert::v1::SIDECAR`.
- `loftspec_store::openspec::read_project` reads an OpenSpec directory into the files the
  OpenSpec converter takes, and `loftspec::convert::openspec::layout` names its parts.
- **Format:** every node record may hold `ext`, the data a tool keeps on a node that the Format
  does not define, under the tool's own namespace: text, integers, `true` and `false`, lists and
  mappings. No lint rule reads it, no projection but the JSON export shows it, and a merge
  treats it as one value. It is not part of a node's content hash, so it never makes a trace
  link stale; the state root holds it through a new extensions root (domain
  `loftspec/extensions/1`), and a document in which no node carries `ext` keeps the state root
  it had. A reader from 2.0.4 or earlier refuses a tree that uses `ext`.
- **Breaking (library):** `Details` and `Section` gain `ext`, `Roots` gains `extensions`, and
  `Domain` gains `Extensions`; `loftspec::ext` holds the value model and
  `loftspec::names::Namespace` the namespace.
- `loftspec::render::openspec::openspec` renders a document's OpenSpec projection: the main
  specs of one OpenSpec directory per Product, each Feature at its capability path, a render map
  from each rendered requirement and scenario to its key and label, and findings (`OR-001` to
  `OR-012`) for what OpenSpec 1.14's validator would reject or warn about, read as it reads a
  spec, for the content the projection leaves out, for content a second import would read
  differently and for `ext.openspec` values it cannot read. It returns a `RenderError`, which
  refuses two Features written to one path. An imported project renders back to the specs it
  was read from. `EarsForm::render_with_modal` writes a statement with another modal word.
- `loftspec::lint::count_body_rule` counts the findings of one lexical rule that reads bodies
  only, such as `V2-007`, without running the rest of the linter.

- `V2-002` names the EARS form a statement stored as text follows. A sentence such as "The
  writer SHALL write keys." follows the ubiquitous form by its words, so `LQ-007` accepts it, as
  v1 does, but the reader keeps slots only for the template's exact wording and stores it as
  text. Its `V2-002` finding now carries the form's name as its term and says so; a sentence
  that follows no form keeps the finding without a term.
- **Fixed:** the JSON output of `loft import v1` named each file of the tree with `spec/` twice,
  as `spec/spec/categories.yaml`; it now names each file at its path from the root.
- **Fixed:** `loft render` refused a projection under `spec/` only when its path was relative
  and in the tree's letter case; an absolute path, or on a file system that ignores case another
  letter case, now is refused too.
- **Breaking (library):** `loftspec_store::fs::write_outputs` returns a `WrittenOutputs`, the
  paths it wrote and the paths it left unchanged; `read_project` fails with a `StoreError`, which
  gains `NotText`; `write_projection` takes the projection by value. The OpenSpec conversion and
  render findings are both a `loftspec::report::InfoFinding` of their own rule.

## 2.0.4 (2026-10-14)

- `loft reconcile` checks `loft.trace.yaml`, a file beside `spec/` that links each acceptance
  criterion, and each Constraint and Quality Attribute whose `verificationFate` is `proved`, to
  the tests that verify it by file and name. Each link holds the content hash its node had when
  a reviewer last accepted it. `TR-001` reports a node no link names, `TR-002` a link never
  reviewed, `TR-003` a link reviewed before its node changed, `TR-004` a test that cannot be
  found as a whole word in its file, and `TR-005` a link whose node is gone or not in scope. No
  test is run. `--fail-on` gates CI; `--accept <key|label>` and `--accept-stale` record a review.
  The trace file enters no root, and no publish writes it.
- The `loft-spec` skill has a new reference, `reconciling.md`, and ends a change to a specified
  product by linking its tests.
- This repository traces its own criteria: its trace file is seeded from the test names that cited
  labels before test names stopped citing them, and CI runs `loft reconcile --fail-on warning`.
- A new lint rule, `V2-009` (info), reports each Markdown construct in a body outside the Format's
  subset of paragraphs, lists, code spans, fenced code blocks, emphasis and links: raw HTML, a
  block quote, a table, an image, a thematic break, an indented code block, a footnote, a task
  list item or struck-through text, each at its first body line.
- `loft import v1` converts a v1 tag whose name is not a v2 tag name, such as "MCP tool": the
  name is lowercased and each run of other characters becomes one hyphen (`mcp-tool`), for the
  Facet Tag and its Vocabulary Entry alike. A name that derives nothing, or two v1 names that
  derive one tag name, stop the conversion naming them. The sidecar keeps each v1 name that
  changed, under `tagNames`.
- A command whose standard output is closed before it finishes, as by `loft reconcile | head -1`,
  no longer panics with "failed printing to stdout: Broken pipe" and exit 101: it skips the rest
  of its output, writes nothing about it to standard error and exits with the code it exits with
  when its output is open. Any other failure to write standard output exits 1 with its message on
  standard error.
- `loft merge-driver` merges every record of a file by its key, wherever each branch holds it:
  its fields, its place (its parent and list) as one value, and each list in merged order. A
  record moved to another parent in the same file, such as a criterion moved to another
  Requirement or a Constraint moved between Components, is written once, where it was moved and
  with the other branch's edits. It used to stay at its old parent with a `record` conflict and
  also appear at the new one when the other branch edited it, appear twice when both branches
  moved it apart, and lose a deletion made in the other branch.
- A record the two branches moved to different parents stays at its base parent, or where `ours`
  put it when neither branch holds that parent, with a new conflict over `parent`, each side
  naming the parent's key. So does each record of a cycle the two branches' moves would make, and
  a record both branches added at different parents goes where `ours` put it, with a `parent`
  conflict. `parent` is reserved beside `conflicts`, `position` and `record`.
- A record one branch deleted is kept, as the other branch wrote it and with a `record` conflict,
  when the other branch changed or moved it or when the merge keeps a record beneath it. One the
  other branch changed only by deleting records beneath it is deleted.
- A record that a list the Format sorts moves, as renaming a tag moves its neighbours, is not
  changed by the move: renaming a tag next to one the other branch deleted no longer keeps the
  deleted tag with a `record` conflict.
- An assessment one branch deleted and the other changed keeps its base value with a conflict
  over `assessments`. It used to be dropped silently.
- A record whose kind one branch changed takes that kind, and its fields that both kinds define
  alike merge as before; an edit to a field the new kind lacks is dropped. Where the new kind
  cannot hold a record the merge keeps beneath it, the record keeps a kind of another branch that
  can, and the change of kind is dropped. Neither drop writes a conflict. Such a merge used to
  panic in a debug build.
- A merge input that carries a key twice is refused as unreadable, naming both sites, and a merge
  whose result would carry a key twice writes nothing.
- A key carried twice that a `record` conflict names, as when one branch moved a record to
  another file and the other changed it, is reported as a record moved in one branch and changed
  in the other.
- An error or finding that names two sites in one file names the file once:
  `spec/a.yaml:18:10, 28:10: …`.
- A Feature listed by two Feature Groups is one error that names both groups.
- A publish that settles a key which lost its live label raises the label counter above the
  key's withdrawn labels, so none of them is given out again.
- A `loft skill install` that fails leaves the skill directory as it was, with no temporary
  directory beside it.
- The skill's listing-budget refusal names the combined length and the limit.
- The `loft-spec` skill's format reference describes every record kind with its fields, each
  marked required or optional, and names every command that writes each file; tests now hold
  the reference to the code.
- CI builds `loftspec` with the toolchain its declared `rust-version` names.
- The release workflow's check job runs `loft reconcile --fail-on warning`, as CI does.
- Library API: `loftspec`'s `RuleId` gains `V2009`; `ConvertError::Tag` gives way to
  `UnderivableTag` and `TagCollision`; `Problem::ListedByTwoGroups` names its groups;
  `VocabularyEntry.name` is a `String` and `V1Sidecar` gains `tag_names`; `write_sites` is new;
  `MergeError` gains `Unplaced`, and `Problem` gains `MovedAndChanged`.
- Telemetry, on by default: each run of `check`, `find`, `fmt`, `import v1`, `init`, `publish`,
  `reconcile`, `render`, `skill install` and `verify` sends one pseudonymous command event to
  `https://askloft.ai/api/telemetry` after its output, within 500 milliseconds and printing
  nothing. A notice on standard error before the first event says what is sent and how to
  switch it off. `loft telemetry off|on|status` and `LOFT_TELEMETRY=off` switch it off;
  `schemas/telemetry-event.json` lists every field. See "Telemetry and the update check" in
  the README.
- The update check: at most once a day `loft` asks GitHub for the latest release, and a later
  run tells of a newer one with the way to update. `loft update-check off|on|status` and
  `LOFT_UPDATE_CHECK=off` switch it off.
- `loft record-install npm|cargo|release-binary` records how `loft` was installed. The npm
  package runs it from a `postinstall` script, which never fails an install; without a record,
  `loft` infers the way from where it lies.

## 2.0.3 (2026-10-14)

- The npm packages run again: 2.0.2's platform packages shipped `loft` without its execute
  bit, so `npx loft` failed with `EACCES`. The release now packs each package into a tarball
  before the binaries leave the job that marks them executable, runs `loft` from the tarballs,
  and publishes those tarballs. npm 2.0.2 is deprecated.
- `loft init` and `loft skill install` ask for the skill directories they wrote to be committed,
  so that every clone's coding agents have the skill; the `loft-spec` skill commits them with
  `.gitattributes` when it starts a document.
- The `loft-spec` skill keeps what the product leaves out of scope out of Constraints and
  criteria, recording it in a decision or in the body of the node it bounds.

## 2.0.2 (2026-10-14)

- A Product may hold Constraints, for a rule the whole product keeps. The v1 converter carries
  a Constraint under a Product across. A document that uses this is refused by an older `loft`.
- `loft fmt` turns a reference written by name (`name: "…"`) into its target's key: an option by
  title, a driver by label, a decision by title, a Requirement by its statement, any other node
  by its name. An accepted decision can be written in one pass.
- `loft fmt` drops the label binding of a deleted node, which `loft check` refused before, and
  reports each binding it drops; the counters keep the label from being allocated again. A
  retired or superseded decision's reference to the deleted node becomes its former label.
- `loft find <query>` prints the key, label, kind, file and name of each node or decision whose
  label, slug or key equals the query or whose name contains it.
- `LQ-009` matches a hyphenated tag such as `event-details` only in its hyphenated form, not in
  ordinary prose with the same words; a recorded divergence from v1.
- `loft init` suggests `loft merge-driver --install` inside a git repository that has not
  registered the merge driver, and suggests putting the project under git first outside one.
  `loft merge-driver --install` asks to commit `.gitattributes` when it writes it.
- The `loft-spec` skill finds `loft` through npm's runners, asks before `git init`, installs the
  merge driver, keeps interviewing until no answer would change the outline, keeps open questions
  out of `spec/`, writes decisions in one pass by name, corrects an unpublished decision in place
  and supersedes a published one only after asking.
- The README says how to work: write the specification with an agent, and read what it wrote,
  and installs from crates.io with `--locked`, so that the dependencies are the ones released
  together.
- The `loftspec` library's Rust API changes: `Product` gains `constraints`, the record kinds,
  scalar shapes and read problems gain variants, and a reference scalar names its `Target`. Those three enums are now `#[non_exhaustive]`,
  so that a variant added later breaks no `match` outside the crate. `loft-cli` 2.0.1 still
  builds against this release.

## 2.0.1 (2026-10-13)

- `@ask-loft/loft` on npm: prebuilt `loft` binaries for macOS, Linux and Windows on x64 and
  arm64, run by a launcher with no install script.
- Each release publishes from its tag, after the maintainer's approval, to crates.io and npm by
  Trusted Publishing, with the binaries attached to a GitHub release.

## 2.0.0 (2026-10-13)

The first public release. Version 2 because it succeeds the format of Loft v1, whose exports
`loft import v1` converts.

The Loft Specification Format, `loftspec/1`:

- A specification as a `spec/` tree of YAML files in a git repository: Products, Feature Groups,
  Features, Requirements in EARS forms with their acceptance criteria, Components, Constraints,
  Quality Attributes and architecture decisions.
- Every node carries a key; publishing gives nodes labels such as `RQ-12`, with aliases and
  withdrawn labels kept in `spec/labels.yaml`.
- Canonical hashing, `sha256-jcs/1`, into content, binding and state roots, pinned by
  `loft.lock.json`.
- Structural, language and writing rules, among them a compound criterion (`V2-005`), an
  oversized Requirement (`V2-006`), an obligation in a body (`V2-007`) and an article before a
  proper name (`V2-008`); a three-way merge over keys that writes typed conflict records,
  and the settling of two publishes that meet.

The command line:

- `loft init`, `fmt`, `check`, `render`, `import v1`, `publish`, `verify`, `merge-driver`,
  with `--install` and `--command` for a `loft` started by a dev-dependency launcher, and
  `skill install`.
- `--format json` on every command, each document described by a schema under `schemas/`, at
  version 1. Every document carries `schema`, `outcome` and `errors`; on an error it holds only
  those.
- Exit codes 0 on success, 1 on an error, a refusal or a failed check, and 2 on a usage error.

The agent skill:

- `loft-spec`, which teaches a coding agent to write, change and review a specification with
  `loft`: a short router and a reference for each workflow, with examples that run as tests.
- `loft init` writes it for Claude Code and Codex beside `spec/`, unless `--no-skill` is given;
  `loft skill install` writes it into any project.
- A plugin `loft` for each host, in this repository's own marketplaces.
