//! Where an Assembly's branch stands against its base, as `loft yard read` gives it (the Feature
//! "Follow the base"): the base as git last fetched it, from the remote-tracking branch the local
//! base branch tracks, else the local base branch, with its tip and the branch's merge base with
//! it; the move, the commits from that merge base to the tip; and what the move touches, each file
//! it changes and each spec node it changes, by comparing `spec/` at the merge base and at the
//! tip, each marked where it touches the Assembly ([`Against`]). Nothing is fetched, and where git
//! fails or the base shares no history with the branch, the read gives no such position. A move of
//! the base is measured so for the holds a write, an answer and a pull request's record are held
//! to too ([`super::base_facts`]).

use serde_json::{Value, json};
use yardlog_store::base::Behind;

use crate::yard::session::guard::Against;

/// Where the branch of the Assembly `against` measures stands against its base, as the branch's
/// git last fetched it, `fork`. A base that holds no commit since the merge base moved nothing, so
/// nothing of what the Assembly holds to is read.
pub fn behind(against: &Against<'_>, fork: &Behind) -> Value {
    let tip = fork.tip.as_str();
    let mut given = json!({
        "base": fork.base,
        "tip": tip,
        "mergeBase": fork.merge_base,
        "level": fork.commits.is_empty(),
        "commits": fork.commits.iter().map(|commit| json!({
            "hash": commit.hash,
            "subject": commit.subject,
        })).collect::<Vec<_>>(),
    });
    if fork.commits.is_empty() {
        given["files"] = json!([]);
        given["nodes"] = json!([]);
        given["touches"] = json!(false);
        return given;
    }
    let held = against.held_to(&fork.merge_base);
    let measured = against.measure((&fork.merge_base, tip), &fork.commits, held);
    measured.put(&mut given);
    given
}
