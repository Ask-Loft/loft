//! How strictly the guards act (the Feature "Choose how strictly the guards act"): the level the
//! repository's local `loft.guards` names, and what each level makes of a breach the guards find.

use crate::guards::Breach;

/// How strictly the guards act, from the repository's local `loft.guards`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Refuse a breach of a hard rule, and warn of a breach of a soft one.
    Enforce,
    /// Let everything through, and tell the agent.
    Warn,
    /// Let everything through, tell nobody, and keep the breach for the page.
    Record,
}

impl Level {
    /// The level `loft.guards` names, and the value where it names none of the three: no value
    /// and an unknown one are both read as `enforce`.
    #[must_use]
    pub fn read(value: Option<&str>) -> (Self, Option<String>) {
        match value.map(str::trim) {
            None | Some("enforce") => (Self::Enforce, None),
            Some("warn") => (Self::Warn, None),
            Some("record") => (Self::Record, None),
            Some(other) => (Self::Enforce, Some(other.to_owned())),
        }
    }

    /// The level's name, as `loft.guards` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Enforce => "enforce",
            Self::Warn => "warn",
            Self::Record => "record",
        }
    }

    /// What the guard does with `breach` at this level: a rule that holds whatever the level is
    /// refuses at every level.
    #[must_use]
    pub const fn respond(self, breach: &Breach) -> Response {
        match self {
            _ if breach.rule.always() => Response::Refuse,
            Self::Enforce if breach.rule.hard() => Response::Refuse,
            Self::Enforce | Self::Warn => Response::Tell,
            Self::Record => Response::Record,
        }
    }
}

/// What a guard does with a breach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Response {
    /// Refuse the action, with the breach as the reason.
    Refuse,
    /// Let the action through, and tell the agent of the breach.
    Tell,
    /// Let the action through, and keep the breach for the page alone.
    Record,
}

impl Response {
    /// The response's name, as a `guard` event writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refuse => "refused",
            Self::Tell => "told",
            Self::Record => "recorded",
        }
    }
}
