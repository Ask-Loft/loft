//! `loft yard protocol` (the Report the yard protocol Feature): the version of the protocol the
//! `loft yard` commands speak, `loft`'s own version, and the yardlog formats it reads and writes,
//! so that a host checks them before it offers Yard Client's tools, and whether the working tree
//! of the directory it runs in uses Loft and Yard Client waits in it to be asked, or, where the
//! host names a session, so of the session's main agent, so that a host offers them only there.
//! It needs no repository and writes nothing.

use std::path::Path;

use clap::Subcommand;
use serde_json::{Value, json};
use yardlog::{Agent, Format};
use yardlog_store::home::Home;

use super::assembly::Action;
use crate::finish::Finished;
use crate::json;
use crate::machine::version::VERSION;
use crate::out::outln;
use crate::yard::args::ProtocolArgs;
use crate::yard::session::uses_loft::{self, Acts, Shown};

pub const SCHEMA: &str = "loft-yard-protocol/6";
const OUTCOME: &str = "reported";

/// The protocol's version, raised with each release that changes the input or the output of a
/// `loft yard` command in a way an earlier host cannot read, or that a host sends what an
/// earlier page server would refuse: protocol 3 lets an adapter declare `consults` and give its
/// tool calls the classes of what they consult, protocol 4 gives `loft yard serve`
/// `--listen` and `--join`, which an earlier `loft` refuses, protocol 5 adds independent page
/// service and authenticated health checks, protocol 6 gives `loft yard assembly start` and
/// `back`, which an earlier `loft` does not have, and protocol 7 brings `loft yard flush` and
/// `loft yard status`, which a host runs only where `loft` speaks it.
pub const PROTOCOL: u32 = 7;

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

/// Each action `loft yard assembly` of this `loft` runs, by the name its command line gives it, as
/// `loft yard assembly --help` lists them: two builds of one prerelease carry one version and one
/// protocol, and may still differ in these.
fn assembly_actions() -> Vec<String> {
    let assembly = Action::augment_subcommands(clap::Command::new("assembly"));
    (assembly.get_subcommands())
        .map(|action| action.get_name().to_owned())
        .collect()
}

/// The command's own report: [`report`], which the page server sends to every page too, and what
/// only the command reports: the directory that holds what belongs to the machine, what Yard Client
/// does in the working tree, the version of the Claude observation format that
/// `loft yard claude hook` takes and the actions of `loft yard assembly`, each of which a mod that
/// does not know the field passes over.
fn own(mut fields: Value, acts: &Acts) -> Value {
    fields["claudeToolDenials"] = json!(true);
    fields["claudeObservations"] = json!(OBSERVATIONS);
    fields["assemblyActions"] = json!(assembly_actions());
    if let Some(home) = Home::from_env() {
        fields["home"] = json!(home.dir().to_string_lossy());
    }
    fields["workingTree"] = acts.report();
    fields
}

/// The words that name the file or the setting that shows that the working tree uses Loft.
fn shown_by(shown: &Shown) -> String {
    match shown {
        Shown::Spec(path) | Shown::Lock(path) => format!("`{}` shows it", path.display()),
        Shown::YardLog(path) => format!("`{}/` holds a Yard Log", path.display()),
        Shown::Config => "git's configuration sets `loft.yard`".to_owned(),
    }
}

/// The line that says whether the working tree uses Loft, what shows it, and whether Yard Client
/// waits in it to be asked.
fn working_tree_line(acts: &Acts) -> String {
    let setting = uses_loft::SETTING;
    match acts {
        Acts::Off => format!(
            "This working tree does not use Loft, so Yard Client stays off in it; in a git repository, `git config {setting} true` turns it on."
        ),
        Acts::Waits(shown) => format!(
            "This working tree uses Loft: {}. Yard Client waits in it until a session asks, since `{setting}` is `request`: with `/loft:assembly` or `/loft:yard` in Claude Code, with `$loft:yard` in Codex, and with a prompt whose first line is exactly `Use Yard` in Grok Build and GitHub Copilot.",
            shown_by(shown)
        ),
        Acts::On(shown) => format!("This working tree uses Loft: {}.", shown_by(shown)),
    }
}

pub fn run(root: &Path, args: &ProtocolArgs) -> Finished {
    let dir = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    let agent = args
        .session
        .as_deref()
        .map(|session| Agent::main_in(&args.host, session));
    let acts = uses_loft::of(&dir, agent.as_ref());
    if args.output.json() {
        json::print(&json::result(
            SCHEMA,
            OUTCOME,
            own(report(), &acts),
            Vec::new(),
        ));
    } else {
        outln!(
            "loft {VERSION} speaks the yard protocol {PROTOCOL}; it reads {} and writes {}",
            reads().join(", "),
            Format::CURRENT
        );
        outln!("{}", working_tree_line(&acts));
    }
    Finished::success(OUTCOME)
}
