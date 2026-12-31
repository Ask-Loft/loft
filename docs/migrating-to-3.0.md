# Migrating to 3.0

Loft 3.0 regroups the modules of its libraries so that the modules of a crate use one another in
one direction, and a type that keeps fields to itself works on them itself. The command line is
unchanged. Each move breaks the library's API, with no alias left at the old path; the names each
crate's root gives, such as `yardlog::YardLog`, are unchanged. Change each import and call as
follows.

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
  `Lineage::same` compares two agents, or two optional ones.
- `yardlog`: `Lineage::read` takes the bytes of `delegates.json` beside those of
  `continuations.json`, each `None` where there is no such file, and `is_host_id` is
  `SessionKey::names_host`.
- Three accessors that no code used are gone: `loft-ports`' `Journal::root` (keep the root a
  journal is made with, `Journal::new(root, dir)`), and `yardlog`'s `Datum::field` (match
  `Datum::Map` and find the field) and `StageKey::key` (`StageKey::block().key()`).
- `yardlog-store`: `yardlog_store::lock` is `loft_ports::lock`, with the same functions and
  `Locked`, which fail with `PortError` where they failed with `YardStoreError`.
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
- `loftspec`: `SettleError` gains `OtherKind` and `SideShape` gains `RecordKind`, for a conflict
  over a record's kind, and both are `#[non_exhaustive]`: add a wildcard arm where you match on
  either.
- `loftspec`: `Boundaries::conflicts` gives an iterator rather than a slice.
- `loftspec`: the texts of `spec/lint.yaml` and `spec/berth.yaml` go together, as one
  `loftspec::model::document::Companions`, wherever the lint configuration went alone:
  `state_view`, `state_root`, `render_tree`, `linted`, `ReadTree::of_document` and
  `diff::Version` take it. `codec::lint_configuration(&files)` is `codec::companions(&files)`;
  pass on all it gives, since both files enter the state root. `linted` alone takes the bytes of
  the two files, as `Companions<&[u8]>`, so that it reports a file that does not read.
- `loftspec`: `TreeMergeError::File` is `TreeMergeError::Files`, a list of each file the two
  sides changed apart with its error.
- `loftspec`: the linter takes a document with the sites of its keys and the monitoring
  declaration beside it, as one `lint::Version`: `lint(document, sites, config)` is
  `lint(version, config)`, and `lint_against` takes two of them and the configuration. Its
  `monitoring` is what `codec::read_declaration_sited` reads from `spec/berth.yaml`; `None`, for a
  tree without the file, raises none of `V2-015` to `V2-020`.
- `loftspec`: a `lint::Finding` gains `site`, for one that stands at a line of `spec/berth.yaml`.
  `Finding::place` gives where any finding stands: its own site, or its first subject's.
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

