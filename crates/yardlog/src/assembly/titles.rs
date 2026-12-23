//! How a station and a stage are titled where a person or an agent reads them. A Yard Log keeps the
//! titles its line was started with; a station titled anew since is shown by its present title.

use crate::record::body;
use crate::record::line::{ORDER, ORDER_TITLE, Station, StationId};

/// The title a line started before [`ORDER`] was titled Intent keeps for it.
const ORDER_ONCE_TITLED: &str = "Order";

/// The title `station` is shown by.
#[must_use]
pub fn of_station(station: &Station) -> &str {
    shown(&station.id, &station.title)
}

/// The title `stage` is shown by: a stage of a station may keep the station's former title.
#[must_use]
pub fn of_stage(stage: &body::Stage) -> &str {
    (stage.station.as_ref()).map_or(&stage.title, |station| shown(station, &stage.title))
}

fn shown<'a>(id: &StationId, kept: &'a str) -> &'a str {
    if id.as_str() == ORDER && kept == ORDER_ONCE_TITLED {
        ORDER_TITLE
    } else {
        kept
    }
}
