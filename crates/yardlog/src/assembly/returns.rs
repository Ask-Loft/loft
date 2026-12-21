//! What a return leaves for a station after the one it went to (the Feature "Start each station
//! from its inputs"): a rejection given with the return that named that later station. The
//! return goes to the earliest station the answers given together name, and its reason reaches
//! that station; the station's own first cycle after the return takes such a rejection in its
//! brief. A sub-assembly is kept from the stations where only its main changes what it takes.

use crate::log::{Block, Given, Response, YardLog};
use crate::record::assembly::{Cycle, Ending, Return};
use crate::record::body::Verdict;
use crate::record::keys::ResponseKey;
use crate::record::line::{BUILD, SPECIFY, StationId};

/// A rejection a return left for a later station: the block rejected, the person's rejection and
/// its reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftRejection<'a> {
    pub block: &'a Block,
    pub response: &'a Response,
    pub reason: &'a str,
}

/// The rejections that named the station of `cycle` and went back with a return to an earlier
/// station, where `cycle` is that station's first cycle after the return, in the order the
/// returns and their rejections were recorded.
#[must_use]
pub fn rejections_left_for<'a>(log: &'a YardLog, cycle: &Cycle) -> Vec<LeftRejection<'a>> {
    let Some(assembly) = log.assembly() else {
        return Vec::new();
    };
    let cycles = assembly.cycles_in_order();
    // The first cycle at `cycle`'s station after the cycle `back` ended.
    let first_after = |back: &Return| {
        let ended = cycles.iter().position(|each| {
            matches!(each.end.as_ref().map(|end| &end.how),
                Some(Ending::Returned(key)) if *key == back.key)
        })?;
        (cycles[ended + 1..].iter()).find(|each| each.station == cycle.station)
    };
    (assembly.returns.iter())
        .filter(|back| back.to != cycle.station)
        .filter(|back| first_after(back).is_some_and(|first| first.key == cycle.key))
        .flat_map(|back| &back.rejections)
        .filter_map(|key| rejection_naming(log, *key, cycle))
        .collect()
}

/// The rejection `key`, where it names the station of `cycle`.
fn rejection_naming<'a>(
    log: &'a YardLog,
    key: ResponseKey,
    cycle: &Cycle,
) -> Option<LeftRejection<'a>> {
    log.blocks().find_map(|block| {
        let response = block
            .responses
            .iter()
            .find(|response| response.key == key)?;
        match &response.given {
            Given::Outcome {
                verdict: Verdict::Rejected,
                reason,
                station: Some(station),
            } if *station == cycle.station => Some(LeftRejection {
                block,
                response,
                reason: reason.as_deref().unwrap_or_default(),
            }),
            _ => None,
        }
    })
}

/// Whether a sub-assembly, whose Yard Log is `log`, is kept from the station at `to` of its line
/// (the Feature "Start a sub-assembly"): its intent and its spec diff change only in its main, so
/// the person sends it back no further than Build, and Yard Client, where the main's revised spec
/// diff changed its part (`by_yard`), no further than Specify. Any other Yard Log is kept from
/// none.
#[must_use]
pub fn kept_from(log: &YardLog, to: usize, by_yard: bool) -> bool {
    let Some(assembly) = log.assembly().filter(|_| log.is_sub_assembly()) else {
        return false;
    };
    let earliest = if by_yard { SPECIFY } else { BUILD };
    let earliest = StationId::parse(earliest).expect("a station's id");
    (assembly.line.station(&earliest)).is_some_and(|(at, _)| to < at)
}

/// Why a sub-assembly is not sent back to `to`, Order or Specify.
#[must_use]
pub fn kept_back(to: &StationId) -> String {
    format!(
        "a sub-assembly is not sent back to `{to}`: its intent and its spec diff change in its \
         main Assembly, so it goes back no further than Build; send the main Assembly back \
         instead"
    )
}
