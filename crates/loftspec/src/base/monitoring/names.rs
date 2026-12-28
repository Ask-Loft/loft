//! The names a monitoring declaration gives, each a type of its own, and the unit that ends a
//! measure's.

use crate::base::wire::wire_names;

/// The most characters a name holds.
const LONGEST: usize = 63;

/// Whether `text` is a character that `first` accepts and at most 62 that `rest` accepts.
fn is_formed(text: &str, first: fn(u8) -> bool, rest: fn(u8) -> bool) -> bool {
    let mut bytes = text.bytes();
    text.len() <= LONGEST && bytes.next().is_some_and(first) && bytes.all(rest)
}

/// Whether `text` is of the form `[a-z][a-z0-9_]{0,62}`.
fn is_name(text: &str) -> bool {
    is_formed(
        text,
        |byte| byte.is_ascii_lowercase(),
        |byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_'),
    )
}

/// Whether `text` is of the form `[a-z0-9][a-z0-9._-]{0,62}`.
fn is_source_name(text: &str) -> bool {
    is_formed(
        text,
        |byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9'),
        |byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'),
    )
}

macro_rules! names {
    ($($(#[$doc:meta])* $name:ident, $valid:expr;)*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Reads a name; none for a text of another form.
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                $valid(text).then(|| Self(text.to_owned()))
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    )*};
}

names! {
    /// The name of an event source.
    SourceName, is_source_name;
    /// The name of an event kind.
    EventKindName, is_name;
    /// The name of a dimension of an event kind.
    DimensionName, is_name;
    /// The name of a monitoring binding, which stays when its other fields change.
    BindingName, is_name;
}

/// The unit of a measure's values, spelled as the end of the measure's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    Milliseconds,
    Bytes,
    /// Hundredths of a currency's unit.
    Cents,
    /// A number of things.
    Count,
}

wire_names!(Unit {
    Milliseconds => "ms",
    Bytes => "bytes",
    Cents => "cents",
    Count => "count",
});

/// The name of a measure of an event kind, which ends in the unit of the measure's values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureName {
    text: String,
    unit: Unit,
}

impl MeasureName {
    /// Reads a name; none for a text of another form, or one that ends in no unit.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (_, unit) = text.rsplit_once('_').filter(|_| is_name(text))?;
        Some(Self {
            text: text.to_owned(),
            unit: Unit::parse(unit)?,
        })
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The unit of the measure's values.
    #[must_use]
    pub const fn unit(&self) -> Unit {
        self.unit
    }
}
