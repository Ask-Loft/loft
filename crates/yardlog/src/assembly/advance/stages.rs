//! The stages a move along the line changes by itself (the Feature "Pass a gate"): once a gate
//! that ends a station passes, or a sub-assembly's part is accepted in its main, the Assembly
//! moves on, and the stages follow it. Each stage of the station it leaves that is `active` is
//! made `done`, and the last stage of the station it comes to is made `active`, for the agent that
//! sent the block serving the gate, or that recorded the view holding the part.

use crate::actor::act::{Act, Actor};
use crate::log::{Block, StageFile, YardLog};
use crate::query;
use crate::record::body::{Body, Status};
use crate::record::keys::BlockKey;
use crate::record::line::StationId;

/// `act` as the agent that last sent `block` for the person's answer made it, where an agent did:
/// the stage a passed gate makes `active` is that agent's.
pub(super) fn by_sender(log: &YardLog, block: BlockKey, act: &Act) -> Act {
    let sender = (log.root.submissions.iter())
        .filter(|submission| submission.blocks.contains(&block))
        .max_by_key(|submission| query::sending(submission).when())
        .and_then(|submission| query::sender(submission).agent());
    Act {
        actor: sender.map_or_else(|| act.actor.clone(), |agent| Actor::Agent(agent.clone())),
        ..act.clone()
    }
}

/// Marks each `active` stage of the station `ended` `done`, and makes the last stage of the
/// station `next` `active` where it is not, each with `act`.
pub(super) fn move_stages(log: &mut YardLog, (ended, next): (&StationId, &StationId), act: &Act) {
    let last = log.stages.iter().rposition(|file| of(file, next.as_str()));
    for (place, file) in log.stages.iter_mut().enumerate() {
        let active = query::is_active(&file.stage);
        if of(file, ended.as_str()) && active {
            restage(&mut file.stage, Status::Done, act);
        } else if Some(place) == last && !active {
            restage(&mut file.stage, Status::Active, act);
        }
    }
}

/// Whether `file` is a stage of the station `station`.
pub(super) fn of(file: &StageFile, station: &str) -> bool {
    matches!(&file.stage.current().body,
             Body::Stage(stage) if stage.station.as_ref().is_some_and(|at| at.as_str() == station))
}

/// Writes the stage `stage` again as it stands, with the status `status`, made with `act`.
fn restage(stage: &mut Block, status: Status, act: &Act) {
    let Body::Stage(body) = &stage.current().body else {
        return;
    };
    let mut body = body.clone();
    body.status = status;
    stage.push_version(Body::Stage(body), act, None);
}
