//! What a command of the registry runs over: each fixture, the scratch directory it makes, the
//! machine it readies and the `loft` command that runs over it.

use std::fs;
use std::process::Command;
use std::sync::OnceLock;

use software_plant::remote::{Remote, RemoteScenario, TOKEN};
use software_plant::{Clock, GitScenario};

use crate::common::remote::others::{listing, shelves_remote};
use crate::common::remote::signed_in::{name_remote, place};
use crate::common::remote::{History, history, others};
use crate::common::{EPOCH, Scratch};

use super::split;

/// The Product's file, from which the unkeyed fixture leaves a key out.
pub const PRODUCT: &str = "products/reading-list/product.yaml";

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
    /// The worktree of a sub-assembly at Specify, whose main Assembly at Build lies in a worktree
    /// of its own within it, with an approved spec diff that changes a criterion for its part.
    SubAssembly,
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
        Fixture::SubAssembly => split::sub_assembly(&scratch),
    }
    prepare(&scratch, fixture);
    scratch
}

/// Readies the machine `scratch` stands for as `fixture` needs it, beyond its files: for
/// Keep a real server in this scratch home for commands that must verify a live listener.
pub fn prepare(scratch: &Scratch, fixture: Fixture) {
    if fixture == Fixture::Served {
        let port = crate::common::served::free_port().to_string();
        let started = scratch.loft(&["yard", "start", "--port", &port]);
        assert!(started.status.success(), "{started:?}");
    }
}

/// The `loft` command over `fixture` at [`EPOCH`]: in a clean repository on `main` for the
/// clean fixtures, in the sub-assembly's worktree beside its main for the sub-assembly, with no
/// `git` otherwise.
pub fn command(scratch: &Scratch, fixture: Fixture) -> Command {
    let git = match fixture {
        Fixture::Clean | Fixture::Connected | Fixture::Behind => {
            Some(GitScenario::clean_on("main"))
        }
        Fixture::SubAssembly => Some(split::git(&scratch.0)),
        Fixture::Empty | Fixture::Unkeyed | Fixture::Other | Fixture::Served => None,
    };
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
