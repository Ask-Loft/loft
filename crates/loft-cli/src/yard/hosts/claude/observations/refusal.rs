//! Why the relay takes no batch of observations, as the mod tells it apart by its errors' sites
//! alone: an observation that would be refused however often it is sent again is named by its
//! place in the batch, so that the mod drops it and sends the rest, and a batch the relay could
//! not deliver names none, so that the mod keeps it whole.

use serde_json::{Map, json};

use crate::json;
use crate::stop::Stop;

/// The kind of every error of the command.
const KIND: &str = "claude-hook";

pub enum Refused {
    /// The observations of the batch that are invalid, each by its place in it, and why.
    Invalid(Vec<(usize, String)>),
    /// The batch as a whole was not read, kept or delivered.
    Whole(String),
}

impl From<String> for Refused {
    fn from(why: String) -> Self {
        Self::Whole(why)
    }
}

impl Refused {
    /// The errors the command stops on: one for each invalid observation, at the JSON pointer of
    /// its place in the batch, or one for the whole batch, at no site.
    pub fn stop(self) -> Stop {
        let (lines, errors) = match self {
            Self::Whole(why) => {
                let error = json::error_at(KIND, &why, Vec::new());
                (vec![why], vec![error])
            }
            Self::Invalid(invalid) => invalid
                .into_iter()
                .map(|(place, why)| {
                    let site = ("path".to_owned(), json!(format!("/observations/{place}")));
                    let line = format!("observations[{place}]: {why}");
                    let error = json::error_at(KIND, &line, vec![Map::from_iter([site])]);
                    (line, error)
                })
                .unzip(),
        };
        Stop { errors, lines }
    }
}
