//! The calls a scenario scripts to fail instead of answering: every call of a kind, or only the
//! calls of a kind that name a revision, as git fails for a revision it cannot resolve while it
//! answers the same call for another.

use serde::{Deserialize, Serialize};

use super::{Call, GitScenario};

/// A call that fails with a scripted exit code and message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Failure {
    pub call: Call,
    pub code: i32,
    pub message: String,
    /// The revision for which the call fails, such as the one `git merge-base HEAD <revision>`
    /// names, so that a call of its kind naming another answers; every call of its kind fails
    /// where none is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

impl Failure {
    /// Whether the call `call`, with its `operands`, fails as this one scripts.
    pub(super) fn fails(&self, call: Call, operands: &[&str]) -> bool {
        let named = |revision: &str| operands.contains(&revision);
        self.call == call && self.revision.as_deref().is_none_or(named)
    }
}

impl GitScenario {
    /// The same scenario with every call of the kind `call` failing with `code` and `message`.
    #[must_use]
    pub fn failing(self, call: Call, code: i32, message: &str) -> Self {
        self.failing_where(call, None, code, message)
    }

    /// The same scenario with each call of the kind `call` that names `revision` failing with
    /// `code` and `message`, while one that names another answers.
    #[must_use]
    pub fn failing_for(self, call: Call, revision: &str, code: i32, message: &str) -> Self {
        self.failing_where(call, Some(revision), code, message)
    }

    /// The same scenario with each call of the kind `call` that names `revision`, or every one
    /// where none is given, failing with `code` and `message`.
    fn failing_where(
        mut self,
        call: Call,
        revision: Option<&str>,
        code: i32,
        message: &str,
    ) -> Self {
        self.failures.push(Failure {
            call,
            code,
            message: message.to_owned(),
            revision: revision.map(str::to_owned),
        });
        self
    }
}
