//! Durable receipts for an event's original payload, before receiver annotations are added.

use std::collections::BTreeMap;

use serde_json::Value;

const DIGEST: &str = "eventDigest";

#[derive(Clone, Debug)]
pub struct Receipt {
    id: String,
    digest: String,
}

impl Receipt {
    pub fn read(posted: &Value) -> Result<Option<Self>, String> {
        let Some(id) = posted.get("eventId") else {
            return Ok(None);
        };
        let id = id
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or("eventId must be a nonempty string")?;
        Ok(Some(Self {
            id: id.to_owned(),
            digest: super::digest::json_hex(posted),
        }))
    }

    pub fn annotate(&self, line: &mut Value) {
        line[DIGEST] = Value::String(self.digest.clone());
    }

    /// The receipt a kept line carries: none for a line kept without its digest.
    pub fn replay(line: &Value) -> Result<Option<Self>, String> {
        let Some(mut receipt) = Self::read(line)? else {
            return Ok(None);
        };
        let Some(digest) = line.get(DIGEST).and_then(Value::as_str) else {
            return Ok(None);
        };
        digest.clone_into(&mut receipt.digest);
        Ok(Some(receipt))
    }
}

/// The receipt of each event kept, by its event id: its digest, and the stage it counted toward.
#[derive(Default)]
pub struct Receipts(BTreeMap<String, (String, Option<String>)>);

impl Receipts {
    pub fn contains(&self, receipt: Option<&Receipt>) -> Result<bool, String> {
        let Some(receipt) = receipt else {
            return Ok(false);
        };
        let Some((digest, _)) = self.0.get(&receipt.id) else {
            return Ok(false);
        };
        if digest != &receipt.digest {
            return Err("eventId was already used with a different payload".to_owned());
        }
        Ok(true)
    }

    /// The stage the event of `receipt` counted toward when it was kept.
    pub fn stage(&self, receipt: Option<&Receipt>) -> Option<&str> {
        self.0.get(&receipt?.id)?.1.as_deref()
    }

    pub fn keep(&mut self, receipt: Option<&Receipt>, stage: Option<&str>) {
        if let Some(receipt) = receipt {
            let kept = (receipt.digest.clone(), stage.map(ToOwned::to_owned));
            self.0.insert(receipt.id.clone(), kept);
        }
    }
}
