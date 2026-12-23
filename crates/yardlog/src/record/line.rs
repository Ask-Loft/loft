//! The line an Assembly runs along, as data: its name and its stations in order, each with the
//! gate that ends or opens it and its default roles. Yard Client reads the stations, their order
//! and their gates from the line an Assembly carries, so that a later line changes no format.

use std::fmt;

use crate::record::keys::{Handle, HandleError};

macro_rules! line_ids {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Handle);

        impl $name {
            /// Reads an id: lowercase letters, digits and hyphens, starting with a letter.
            ///
            /// # Errors
            ///
            /// The text is not an id.
            pub fn parse(text: &str) -> Result<Self, HandleError> {
                Handle::parse(text).map(Self)
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, formatter)
            }
        }
    )*};
}

line_ids! {
    /// A station's id within its line, such as `order` or `qa`.
    StationId,
    /// A gate's id within its line, such as `intent-agreed`.
    GateId,
}

/// The name of the one line Yard Client runs.
pub const GREENFIELD: &str = "greenfield";

/// The station of Intent, which the gate intent agreed ends. Its id is the one Yard Logs hold since
/// the station was titled [`ORDER_ONCE_TITLED`].
pub const ORDER: &str = "order";
/// The title a line started before [`ORDER`] was titled Intent keeps for it.
const ORDER_ONCE_TITLED: &str = "Order";
/// The title of [`ORDER`].
const ORDER_TITLE: &str = "Intent";
/// The station of Specify, which the gate spec approved ends.
pub const SPECIFY: &str = "specify";
/// The station of Build, which the gate plan approved opens.
pub const BUILD: &str = "build";
/// The station of QA, which no gate ends or opens.
pub const QA: &str = "qa";
/// The station of Ship, which the gate ship approved opens.
pub const SHIP: &str = "ship";

/// The gate that ends Intent, whose approved block is the Assembly's intent.
pub const INTENT_AGREED: &str = "intent-agreed";
/// The gate that ends Specify: its approved block follows the `spec-change` view that is the
/// Assembly's spec diff, and `spec/` changes only at the station it ends.
pub const SPEC_APPROVED: &str = "spec-approved";
/// The gate that opens Build, held by a `plan`; every other gate is held by an `approval`.
pub const PLAN_APPROVED: &str = "plan-approved";
/// The gate that opens Ship, whose block is the ship request.
pub const SHIP_APPROVED: &str = "ship-approved";

/// A line: its name and its stations in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub stations: Vec<Station>,
}

/// One station of a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Station {
    pub id: StationId,
    pub title: String,
    pub gate: Option<StationGate>,
    /// The roles responsible for it by default; none are set up yet, so everything goes to the
    /// person.
    pub roles: Vec<String>,
}

/// The gate of a station: one that ends it, which the station's work passes before the next
/// station starts, or one that opens it, whose block the station itself writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StationGate {
    Ends(GateId),
    Opens(GateId),
}

impl StationGate {
    #[must_use]
    pub const fn id(&self) -> &GateId {
        match self {
            Self::Ends(id) | Self::Opens(id) => id,
        }
    }
}

/// `title` as it is shown for the station `id`, or for a stage of it: the title a Yard Log keeps,
/// save that [`ORDER`] is shown by its present title where the Yard Log keeps its former one.
#[must_use]
pub fn shown_title<'a>(id: &StationId, title: &'a str) -> &'a str {
    if id.as_str() == ORDER && title == ORDER_ONCE_TITLED {
        ORDER_TITLE
    } else {
        title
    }
}

impl Station {
    /// The station's title as it is shown ([`shown_title`]); `title` is the one Yard Log keeps.
    #[must_use]
    pub fn shown(&self) -> &str {
        shown_title(&self.id, &self.title)
    }
}

fn station(id: &str, title: &str, gate: Option<StationGate>, roles: &[&str]) -> Station {
    Station {
        id: StationId::parse(id).expect("a station id of the line"),
        title: title.to_owned(),
        gate,
        roles: roles.iter().map(|role| (*role).to_owned()).collect(),
    }
}

fn gate(id: &str) -> GateId {
    GateId::parse(id).expect("a gate id of the line")
}

impl Line {
    /// The line `greenfield`: Intent ends with intent agreed, Specify with spec approved, Build
    /// opens with plan approved, QA has no gate, and Ship opens with ship approved.
    #[must_use]
    pub fn greenfield() -> Self {
        Self {
            name: GREENFIELD.to_owned(),
            stations: vec![
                station(
                    ORDER,
                    ORDER_TITLE,
                    Some(StationGate::Ends(gate(INTENT_AGREED))),
                    &["analyst"],
                ),
                station(
                    SPECIFY,
                    "Specify",
                    Some(StationGate::Ends(gate(SPEC_APPROVED))),
                    &["analyst", "architect"],
                ),
                station(
                    BUILD,
                    "Build",
                    Some(StationGate::Opens(gate(PLAN_APPROVED))),
                    &["architect", "developer"],
                ),
                station(QA, "QA", None, &["qa"]),
                station(
                    SHIP,
                    "Ship",
                    Some(StationGate::Opens(gate(SHIP_APPROVED))),
                    &["architect"],
                ),
            ],
        }
    }

    /// The station whose id is `id`, with its place in the line.
    #[must_use]
    pub fn station(&self, id: &StationId) -> Option<(usize, &Station)> {
        self.stations
            .iter()
            .enumerate()
            .find(|(_, station)| &station.id == id)
    }

    /// The station whose gate is `gate`, with its place in the line.
    #[must_use]
    pub fn station_of_gate(&self, gate: &GateId) -> Option<(usize, &Station)> {
        self.stations
            .iter()
            .enumerate()
            .find(|(_, station)| station.gate.as_ref().is_some_and(|own| own.id() == gate))
    }

    /// The gates a stage of the station at `at` lies past, in the line's order: each that ends a
    /// station before it or opens a station before it. A gate that opens the station itself lets
    /// its stage be active before it passes.
    #[must_use]
    pub fn gates_before(&self, at: usize) -> Vec<&GateId> {
        self.stations[..at.min(self.stations.len())]
            .iter()
            .filter_map(|station| station.gate.as_ref().map(StationGate::id))
            .collect()
    }

    /// The gate that opens the station at `at`, where one does.
    #[must_use]
    pub fn opening_gate(&self, at: usize) -> Option<&GateId> {
        match self.stations.get(at)?.gate.as_ref()? {
            StationGate::Opens(gate) => Some(gate),
            StationGate::Ends(_) => None,
        }
    }

    /// The gate that ends the station at `at`, where one does.
    #[must_use]
    pub fn ending_gate(&self, at: usize) -> Option<&GateId> {
        match self.stations.get(at)?.gate.as_ref()? {
            StationGate::Ends(gate) => Some(gate),
            StationGate::Opens(_) => None,
        }
    }
}
