//! Every command `loft` implements, once: the slug of its Feature in this repository's own
//! `spec/`, the arguments that run it, and the fixture it runs over. The tests that hold every
//! command to a rule read it; the first argument is the subcommand, which names its schema.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use loftspec::model::node::Node;
use loftspec_store::{DocumentStore, FileStore};
use software_plant::remote::{Remote, RemoteScenario, TOKEN};
use software_plant::{Clock, GitScenario};

use crate::common::remote::others::{listing, shelves_remote};
use crate::common::remote::signed_in::{name_remote, place};
use crate::common::remote::{History, history, others};
use crate::common::{EPOCH, Scratch};

/// The Product's file, from which the unkeyed fixture leaves a key out.
pub const PRODUCT: &str = "products/reading-list/product.yaml";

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

/// What a command runs over.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fixture {
    /// An empty directory.
    Empty,
    /// The Reading List with one key left out, so a formatter has a key to mint.
    Unkeyed,
    /// The Reading List as converted, in a clean repository on `main`.
    Clean,
    /// The clean fixture with its manifest marking it connected to a remote at a closed
    /// loopback port, which a command that never reaches its remote is run against.
    Connected,
    /// The Reading List published once and connected, behind a remote that holds that state and
    /// a second one after it, which `LOFT_REMOTE_ENDPOINT` and `LOFT_REMOTE_TOKEN` name for
    /// each run: a pull merges the second state in.
    Behind,
    /// The connected fixture listing another document, under the handle `shelves`, at a remote
    /// of its own that holds two of its states, with a sign-in to that remote kept.
    Other,
    /// An empty directory, on a machine where a page server of this `loft`'s version already
    /// runs: `loft yard serve` leaves it serving and exits, as every command here exits.
    Served,
}

/// A scratch directory for a command.
pub fn fixture(fixture: Fixture) -> Scratch {
    let scratch = Scratch::with_reading_list();
    match fixture {
        Fixture::Empty | Fixture::Served => fs::remove_dir_all(scratch.0.join("spec")).unwrap(),
        Fixture::Unkeyed => scratch.edit(
            PRODUCT,
            "      - key: 00000000-0000-4000-8000-000000000032\n        name:",
            "      - name:",
        ),
        Fixture::Clean => {}
        Fixture::Connected => name_remote(&scratch, Some(CLOSED), true),
        Fixture::Other => listing(&scratch, shelves(), true),
        Fixture::Behind => {
            place(&scratch, &behind().0.states[0]);
            name_remote(&scratch, Some(CLOSED), true);
        }
    }
    prepare(&scratch, fixture);
    scratch
}

/// Readies the machine `scratch` stands for as `fixture` needs it, beyond its files: for
/// [`Fixture::Served`], a page server of this `loft`'s version named in `~/.yard/server.json`,
/// whose lock this test process takes and keeps until it ends.
pub fn prepare(scratch: &Scratch, fixture: Fixture) {
    if fixture != Fixture::Served {
        return;
    }
    let dir = scratch.home().join(".yard");
    fs::create_dir_all(&dir).unwrap();
    let server = serde_json::json!({
        "port": 7411,
        "pid": 1,
        "version": env!("CARGO_PKG_VERSION"),
        "formats": ["yardlog/1"],
    });
    fs::write(dir.join("server.json"), server.to_string()).unwrap();
    let held = yardlog_store::lock::lock(&dir.join("server.lock")).unwrap();
    // The lock stands for a page server that runs for as long as the test does.
    std::mem::forget(held);
}

/// The `loft` command over `fixture` at [`EPOCH`]: in a clean repository on `main` for the
/// clean fixture, with no `git` otherwise.
pub fn command(scratch: &Scratch, fixture: Fixture) -> Command {
    let git = matches!(
        fixture,
        Fixture::Clean | Fixture::Connected | Fixture::Behind
    )
    .then(|| GitScenario::clean_on("main"));
    let mut command = scratch.command(git.as_ref(), &Clock::fixed(EPOCH));
    if fixture == Fixture::Behind {
        command
            .env("LOFT_REMOTE_ENDPOINT", behind().1.address())
            .env("LOFT_REMOTE_TOKEN", TOKEN);
    }
    command
}

/// A closed loopback port, where no remote answers.
const CLOSED: &str = "http://127.0.0.1:9/loft/t/acme/api/v2/documents/reading-list/remote";

/// The Reading List published twice, and the remote that holds both states: one for the whole
/// test binary, since a pull only reads from it.
fn behind() -> &'static (History, Remote) {
    static BEHIND: OnceLock<(History, Remote)> = OnceLock::new();
    BEHIND.get_or_init(|| {
        let published = history(2);
        let remote = Remote::start(
            RemoteScenario::accepting(&published.key)
                .holding("Reading List", published.states.clone()),
        );
        (published, remote)
    })
}

/// The other document published twice, and its remote: one for the whole test binary, since
/// `loft interface add` only reads from it.
fn shelves() -> &'static Remote {
    static SHELVES: OnceLock<Remote> = OnceLock::new();
    SHELVES.get_or_init(|| shelves_remote(&others::shelves()))
}

/// A command: the slug of its Feature, the arguments that run it, its fixture, and the name of
/// its schema under `schemas/`.
pub type Entry = (&'static str, &'static [&'static str], Fixture, &'static str);

/// Each command by the slug of its Feature, with the arguments that run it, its fixture and its
/// schema. `import v1` keeps the schema `import`, released before a second import source existed.
pub const COMMANDS: [Entry; 42] = [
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let document = FileStore::open(&root).unwrap().load().unwrap();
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
