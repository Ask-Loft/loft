//! Every command `loft` implements, once: the slug of its Feature in this repository's own
//! `spec/`, the arguments that run it, and the fixture it runs over. The tests that hold every
//! command to a rule read it; the first argument is the subcommand, which names its schema.

mod fixture;
mod split;

use loftspec::model::node::Node;

pub use fixture::{Fixture, PRODUCT, command, fixture, prepare};

const READING_LIST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/v1/reading-list/loft-authored-state.json"
);

/// The `OpenSpec` directory of a faithful `OpenSpec` project.
const OPENSPEC: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/openspec/faithful/openspec"
);

/// A batch of blocks for `loft yard write`: a stage, a question and a note.
pub const YARD_BATCH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/yard/batch.json"
);

/// An answer to the batch's question, for `loft yard answer`.
pub const YARD_ANSWERS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/yard/answers.json"
);

/// An outside run's requests, for `loft yard usage`.
pub const YARD_USAGE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/yard/usage.json"
);

/// A command: the slug of its Feature, the arguments that run it, its fixture, and the name of
/// its schema under `schemas/`.
pub type Entry = (&'static str, &'static [&'static str], Fixture, &'static str);

/// Each command by the slug of its Feature, with the arguments that run it, its fixture and its
/// schema. `import v1` keeps the schema `import`, released before a second import source existed.
pub const COMMANDS: [Entry; 57] = [
    (
        "the-yard-provider-hook",
        &["yard", "hook", "--provider", "grok-build"],
        Fixture::Empty,
        "yard-hook",
    ),
    (
        "claude-yard-hook",
        &["yard", "claude", "hook"],
        Fixture::Empty,
        "yard-claude-hook",
    ),
    (
        "codex-yard-hook",
        &["yard", "codex", "hook"],
        Fixture::Empty,
        "yard-codex-hook",
    ),
    (
        "codex-yard-watch",
        &["yard", "codex", "watch"],
        Fixture::Empty,
        "yard-codex-watch",
    ),
    ("loft-check", &["check"], Fixture::Unkeyed, "check"),
    ("loft-fmt", &["fmt"], Fixture::Unkeyed, "fmt"),
    (
        "loft-render",
        &["render", "--markdown", "out/spec.md"],
        Fixture::Unkeyed,
        "render",
    ),
    (
        "loft-import-v1",
        &["import", "v1", READING_LIST],
        Fixture::Empty,
        "import",
    ),
    (
        "loft-import-openspec",
        &["import", "openspec", OPENSPEC],
        Fixture::Empty,
        "import-openspec",
    ),
    ("loft-publish", &["publish"], Fixture::Clean, "publish"),
    // A pull merges the remote's second state into the first, which the tree holds.
    ("loft-pull", &["pull"], Fixture::Behind, "pull"),
    ("loft-verify", &["verify"], Fixture::Clean, "verify"),
    ("loft-status", &["status"], Fixture::Clean, "status"),
    ("loft-find", &["find", "shelf"], Fixture::Clean, "find"),
    ("loft-review", &["review"], Fixture::Clean, "review"),
    ("loft-terms", &["terms"], Fixture::Unkeyed, "terms"),
    (
        "loft-reconcile",
        &["reconcile"],
        Fixture::Clean,
        "reconcile",
    ),
    // Init refuses any existing `spec/` before reading it.
    ("loft-init", &["init"], Fixture::Empty, "init"),
    // The skill is written whether or not there is a tree.
    (
        "loft-skill-install",
        &["skill", "install"],
        Fixture::Empty,
        "skill",
    ),
    // Outside the repository of `loft` there is no Codex discovery entry, so packaging is
    // refused and writes nothing.
    (
        "loft-skill-package",
        &["skill", "package"],
        Fixture::Empty,
        "skill-package",
    ),
    // The driver reads the three files git hands it, never the tree, so inputs that do not
    // exist report against the path they name and write nothing.
    (
        "loft-merge-driver",
        &[
            "merge-driver",
            "base",
            "ours",
            "theirs",
            "spec/loftspec.yaml",
        ],
        Fixture::Unkeyed,
        "merge-driver",
    ),
    // The install record and the switches read and write the user's settings, never the tree.
    (
        "loft-record-install",
        &["record-install", "release-binary"],
        Fixture::Empty,
        "record-install",
    ),
    // `loft interface add` takes a copy from the other document's remote, never the tree's own.
    (
        "loft-interface",
        &["interface", "add", "shelves:IF-1"],
        Fixture::Other,
        "interface",
    ),
    // `loft remote remove` disconnects the document without reaching its remote.
    (
        "loft-remote",
        &["remote", "remove"],
        Fixture::Connected,
        "remote",
    ),
    (
        "loft-telemetry",
        &["telemetry", "status"],
        Fixture::Empty,
        "telemetry",
    ),
    (
        "loft-update-check",
        &["update-check", "status"],
        Fixture::Empty,
        "update-check",
    ),
    // The yard commands act on the branch's Yard Log under `.yard/`, never on the tree; over the
    // clean fixture the branch has none until a write opens it.
    (
        "read-yard-log",
        &["yard", "read", "--session", "s1"],
        Fixture::Clean,
        "yard-read",
    ),
    (
        "write-blocks",
        &[
            "yard",
            "write",
            "--input",
            YARD_BATCH,
            "--send",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-write",
    ),
    (
        "withdraw-a-submission",
        &[
            "yard",
            "withdraw",
            "--submission",
            "01a16502-f6d2-7666-adad-3403c0a92870",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-withdraw",
    ),
    (
        "loft-yard-task",
        &[
            "yard",
            "task",
            "build",
            "--state",
            "done",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-task",
    ),
    (
        "loft-yard-usage",
        &["yard", "usage", "--input", YARD_USAGE],
        Fixture::Clean,
        "yard-usage",
    ),
    (
        "wait-for-the-answers",
        &[
            "yard",
            "wait",
            "--submission",
            "01a16502-f6d2-7666-adad-3403c0a92870",
            "--timeout",
            "0",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-wait",
    ),
    (
        "close-yard-log",
        &["yard", "close", "--session", "s1"],
        Fixture::Clean,
        "yard-close",
    ),
    // Over the clean fixture the tree is on `main`, not the base branch, so the record is
    // refused.
    (
        "record-a-publish-after-the-merge",
        &[
            "yard",
            "published",
            "--branch",
            "feat/shelf",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-published",
    ),
    (
        "loft-yard-answer",
        &["yard", "answer", "--input", YARD_ANSWERS, "--session", "s1"],
        Fixture::Clean,
        "yard-answer",
    ),
    // Over the clean fixture the tree is on `main`, which has no Yard Log and is not the base
    // branch the start records, so the start opens the Assembly.
    (
        "start-an-assembly",
        &["yard", "assembly", "start", "--session", "s1"],
        Fixture::Clean,
        "yard-assembly-start",
    ),
    // Over the clean fixture the branch has no Yard Log, so the return is refused for it.
    (
        "send-an-assembly-back",
        &[
            "yard",
            "assembly",
            "back",
            "--to",
            "order",
            "--reason",
            "Why",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-assembly-back",
    ),
    // Over the clean fixture the branch has no Yard Log, so the pause and the resume are refused
    // for it.
    (
        "stop-and-resume-an-assembly",
        &["yard", "assembly", "pause", "--session", "s1"],
        Fixture::Clean,
        "yard-assembly-pause",
    ),
    (
        "stop-and-resume-an-assembly",
        &["yard", "assembly", "resume", "--session", "s1"],
        Fixture::Clean,
        "yard-assembly-resume",
    ),
    // Over the clean fixture the branch has no Yard Log, so the command runs no declared check
    // and nothing is recorded.
    (
        "record-an-assembly-s-checks",
        &[
            "yard",
            "assembly",
            "run",
            "--command",
            "cargo test",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-assembly-run",
    ),
    // Over the clean fixture the branch has no Yard Log, so the record is refused for it.
    (
        "ship-an-assembly",
        &[
            "yard",
            "assembly",
            "pr",
            "--url",
            "https://example.com/pull/7",
            "--number",
            "7",
            "--state",
            "open",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-assembly-pr",
    ),
    // Over the clean fixture the branch has no Yard Log, so the ship is refused for it.
    (
        "ship-a-split-feature",
        &["yard", "assembly", "ship", "--session", "s1"],
        Fixture::Clean,
        "yard-assembly-ship",
    ),
    // Over the clean fixture the branch has no Yard Log, so the brief gives none.
    (
        "start-each-station-from-its-inputs",
        &["yard", "assembly", "brief", "--session", "s1"],
        Fixture::Clean,
        "yard-assembly-brief",
    ),
    // The check reads the tree and git, never writes: over the clean fixture the tree holds no
    // Yard Log, so it passes.
    (
        "keep-a-dropped-assembly-from-the-base-branch",
        &["yard", "assembly", "check", "--base", "main"],
        Fixture::Clean,
        "yard-assembly-check",
    ),
    // Over the clean fixture no Assembly has shipped, so the work is sized from its reach.
    (
        "size-the-work",
        &[
            "yard",
            "assembly",
            "size",
            "--features",
            "1",
            "--requirements",
            "3",
            "--criteria",
            "9",
            "--parts",
            "1",
            "--tasks",
            "2",
            "--session",
            "s1",
        ],
        Fixture::Clean,
        "yard-assembly-size",
    ),
    // In the sub-assembly's worktree, the part of its main's approved spec diff is written onto
    // the tree.
    (
        "write-a-sub-assembly-s-part-onto-its-tree",
        &["yard", "assembly", "part", "--session", "s1"],
        Fixture::SubAssembly,
        "yard-assembly-part",
    ),
    // The protocol needs no repository.
    (
        "loft-yard-protocol",
        &["yard", "protocol"],
        Fixture::Empty,
        "yard-protocol",
    ),
    // A flush reads the outbox alone: it needs no repository.
    (
        "loft-yard-flush",
        &["yard", "flush"],
        Fixture::Empty,
        "yard-flush",
    ),
    // A status reads the outbox alone: it needs no repository.
    (
        "loft-yard-status",
        &["yard", "status"],
        Fixture::Empty,
        "yard-status",
    ),
    // A continuation is the machine's: it needs no repository.
    (
        "record-a-continuation",
        &["yard", "continue", "--session", "s2", "--from", "s1"],
        Fixture::Empty,
        "yard-continue",
    ),
    (
        "loft-yard-consultation",
        &["yard", "consultation"],
        Fixture::Clean,
        "yard-consultation",
    ),
    (
        "upgrade-open-yard-logs",
        &["yard", "upgrade"],
        Fixture::Clean,
        "yard-upgrade",
    ),
    (
        "loft-yard-doctor",
        &["yard", "doctor"],
        Fixture::Empty,
        "yard-doctor",
    ),
    (
        "loft-yard-start",
        &["yard", "start"],
        Fixture::Served,
        "yard-start",
    ),
    (
        "loft-yard-stop",
        &["yard", "stop"],
        Fixture::Empty,
        "yard-stop",
    ),
    // Where a page server runs, `page` gives the address of the branch's Yard Log on it.
    (
        "loft-yard-page",
        &["yard", "page"],
        Fixture::Served,
        "yard-page",
    ),
    // Where a page server of this version already runs, `serve` leaves it serving and exits.
    (
        "serve-the-page",
        &["yard", "serve", "--session", "s1"],
        Fixture::Served,
        "yard-serve",
    ),
];

/// The slugs of the Features in this repository's `spec/` that list `tag`.
pub fn tagged(tag: &str) -> Vec<String> {
    let document = super::document_at(&super::workspace());
    let mut slugs = Vec::new();
    document.walk(&mut |node| {
        if let Node::Feature(feature) = node
            && feature.details.tags.iter().any(|name| name.as_str() == tag)
        {
            slugs.push(feature.slug.as_str().to_owned());
        }
    });
    slugs.sort();
    slugs
}

/// The command of each Feature that lists `tag`, each with its arguments and fixture.
pub fn tagged_commands(tag: &str) -> Vec<Entry> {
    tagged(tag)
        .into_iter()
        .map(|slug| {
            COMMANDS
                .into_iter()
                .find(|(name, ..)| *name == slug)
                .unwrap_or_else(|| panic!("{slug} lists `{tag}` but COMMANDS has no entry"))
        })
        .collect()
}
