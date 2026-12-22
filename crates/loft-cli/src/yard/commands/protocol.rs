//! `loft yard protocol` (the Report the yard protocol Feature): the version of the protocol the
//! `loft yard` commands speak, `loft`'s own version, and the yardlog formats it reads and writes,
//! so that a host checks them before it offers Yard Client's tools, and whether the working tree
//! of the directory it runs in uses Loft, or, where the host names a session, that of the
//! session's main agent, so that a host offers them only there. It needs no repository and writes
//! nothing.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::{Agent, Format};
use yardlog_store::home::Home;

use crate::finish::Finished;
use crate::json;
use crate::machine::version::VERSION;
use crate::out::outln;
use crate::yard::args::ProtocolArgs;
use crate::yard::session::uses_loft::{self, Shown};

pub const SCHEMA: &str = "loft-yard-protocol/4";
const OUTCOME: &str = "reported";

/// The protocol's version, raised with each release that changes the input or the output of a
/// `loft yard` command in a way an earlier host cannot read, or that a host sends what an
/// earlier page server would refuse: protocol 3 lets an adapter declare `consults` and give its
/// tool calls the classes of what they consult, and protocol 4 gives `loft yard serve`
/// `--listen` and `--join`, which an earlier `loft` refuses.
/// Protocol 5 adds independent page service and authenticated health checks.
pub const PROTOCOL: u32 = 5;

/// The version of the batch of observations the Loft mod sends `loft yard claude hook
/// --observations`, which the command reports as `claudeObservations`.
pub const OBSERVATIONS: u32 = 1;

/// Every format this `loft` reads, oldest first: each up to the one it writes.
fn reads() -> Vec<String> {
    (1..=Format::CURRENT.version())
        .map(|version| Format::new(version).to_string())
        .collect()
}

pub fn report() -> Value {
    json!({
        "protocol": PROTOCOL,
        "loft": VERSION,
        "formats": {
            "reads": reads(),
            "writes": Format::CURRENT.to_string(),
        },
    })
}

/// The command's own report: [`report`], which the page server sends to every page too, and what
/// only the command reports: the directory that holds what belongs to the machine, whether the
/// working tree uses Loft, and the version of the Claude observation format that
/// `loft yard claude hook` takes, which a mod that does not know the field passes over.
fn own(mut fields: Value, shown: Option<&Shown>) -> Value {
    fields["claudeObservations"] = json!(OBSERVATIONS);
    if let Some(home) = Home::from_env() {
        fields["home"] = json!(home.dir().to_string_lossy());
    }
    fields["workingTree"] = uses_loft::report(shown);
    fields
}

/// The line that says whether the working tree uses Loft, and the file or the setting that shows
/// it.
fn working_tree_line(shown: Option<&Shown>) -> String {
    let shown = match shown {
        Some(Shown::Spec(path) | Shown::Lock(path)) => format!("`{}` shows it", path.display()),
        Some(Shown::YardLog(path)) => format!("`{}/` holds a Yard Log", path.display()),
        Some(Shown::Config) => "git's configuration sets `loft.yard`".to_owned(),
        None => {
            return format!(
                "This working tree does not use Loft, so Yard Client stays off in it; in a git repository, `git config {} true` turns it on.",
                uses_loft::SETTING
            );
        }
    };
    format!("This working tree uses Loft: {shown}.")
}

pub fn run(root: &Path, args: &ProtocolArgs) -> Finished {
    let dir = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    let agent = args
        .session
        .as_deref()
        .map(|session| Agent::main_in(&args.host, session));
    let shown = uses_loft::of(&dir, agent.as_ref());
    if args.output.json() {
        json::print(&json::result(
            SCHEMA,
            OUTCOME,
            own(report(), shown.as_ref()),
            Vec::new(),
        ));
    } else {
        outln!(
            "loft {VERSION} speaks the yard protocol {PROTOCOL}; it reads {} and writes {}",
            reads().join(", "),
            Format::CURRENT
        );
        outln!("{}", working_tree_line(shown.as_ref()));
    }
    Finished::success(OUTCOME)
}
