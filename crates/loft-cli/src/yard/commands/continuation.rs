//! `loft yard continue` (the Record a continuation Feature): records once, in
//! `~/.yard/continuations.json`, that a session continues one that ended, as after `/clear` or a
//! resume, so that every later command counts it as the first session of its chain. It needs no
//! repository and writes nothing under `.yard/`.

use serde_json::json;
use yardlog_store::home::Home;

use crate::finish::Finished;
use crate::yard::args::ContinueArgs;
use crate::yard::caller::{Admit, record_continuation};
use crate::yard::failure::{self, Failure};

pub const SCHEMA: &str = "loft-yard-continue/1";
const OUTCOME: &str = "recorded";

/// Records the continuation where `admit` takes the session that is continued.
pub fn run(args: &ContinueArgs, admit: Admit) -> Finished {
    let recorded = admit(&args.host, &args.from)
        .and_then(|()| Home::from_env().ok_or_else(Failure::no_home))
        .and_then(|home| record_continuation(&home, &args.host, &args.session, &args.from))
        .map(|changed| {
            let fields = json!({
                "session": args.session,
                "continues": args.from,
                "changed": changed,
            });
            (OUTCOME, fields)
        });
    failure::end(SCHEMA, args.output.json(), recorded, |_, _| {
        format!("session {} continues {}", args.session, args.from)
    })
}
