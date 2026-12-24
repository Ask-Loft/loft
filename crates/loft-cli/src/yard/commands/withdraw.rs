//! `loft yard withdraw` (the Withdraw a submission Feature): marks an open submission
//! `withdrawn` and leaves its blocks unanswered; a submission that is not open is refused with
//! its state. Where nothing waits on the person any more, the Assembly moves as their answers say,
//! but through no gate while a move of its base waits on them.

use std::path::Path;

use serde_json::json;
use yardlog::{Key, SubmissionKey};

use super::change;
use crate::finish::Finished;
use crate::yard::args::WithdrawArgs;
use crate::yard::caller::Caller;
use crate::yard::commands::read::base_facts::Learn;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, sent_to};

pub const SCHEMA: &str = "loft-yard-withdraw/1";
const OUTCOME: &str = "withdrawn";

pub fn run(root: &Path, args: WithdrawArgs) -> Finished {
    let as_json = args.output.json();
    let submission = match Key::parse(&args.submission) {
        Ok(key) => SubmissionKey::new(key),
        Err(error) => {
            return Failure::Usage(format!("--submission: {error}")).finish(SCHEMA, as_json);
        }
    };
    let mut writer = args.writer;
    if writer.tree.is_none() {
        let agent = Caller::new(&writer.clone().into()).agent().clone();
        match sent_to(root, &agent, |log| log.submission(submission).is_some()) {
            Ok(tree) => writer.tree = Some(tree),
            Err(failure) => return failure.finish(SCHEMA, as_json),
        }
    }
    // A withdrawal settles the Assembly as an answer does, and a move of the base that waits on
    // the person passes no gate (the Feature "Follow the base").
    let learn = Learn {
        moving: true,
        ..Learn::default()
    };
    let applied = change::apply(
        root,
        (writer, args.beyond),
        Follows::Work,
        &learn,
        |log, agent, at, facts| {
            yardlog::write::respond::withdraw_with(log, submission, agent, at, facts)
        },
    )
    .map(|mut fields| {
        fields["submission"] = json!(submission.to_string());
        (OUTCOME, fields)
    });
    failure::end(SCHEMA, as_json, applied, |_, fields| {
        format!(
            "Withdrew {submission}; Yard Log at revision {}",
            fields["revision"]
        )
    })
}
