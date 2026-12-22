//! The exit code a host's result of a shell call tells, where it tells it plainly. The hosts write
//! it under either of two names, and some give one call several results: a code counts only where
//! every place that holds one agrees, so that no result is read as passed beside one that failed.

use serde_json::Value;

/// The names the hosts give an exit code.
const NAMES: [&str; 2] = ["exitCode", "exit_code"];

/// What a result says of the exit code of its command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Unsaid,
    /// Two places that hold one tell it differently, or one holds no whole number.
    Unclear,
    Is(i64),
}

impl Code {
    /// The exit code the object `result` holds; anything else says none.
    pub fn of(result: &Value) -> Self {
        let told = NAMES.iter().filter_map(|name| result.get(name));
        let told = told.map(|told| told.as_i64().map_or(Self::Unclear, Self::Is));
        told.fold(Self::Unsaid, Self::and)
    }

    /// What the two say together.
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unsaid, said) | (said, Self::Unsaid) => said,
            (one, other) if one == other => one,
            _ => Self::Unclear,
        }
    }

    /// The code, where it is told plainly.
    pub const fn plain(self) -> Option<i64> {
        match self {
            Self::Is(code) => Some(code),
            Self::Unsaid | Self::Unclear => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Code;

    #[test]
    fn a_code_counts_only_where_every_place_that_holds_one_agrees() {
        for (result, code) in [
            (json!({"exitCode": 0}), Code::Is(0)),
            (json!({"exit_code": 3, "exitCode": 3}), Code::Is(3)),
            (json!({"exitCode": 0, "exit_code": 1}), Code::Unclear),
            (json!({"exitCode": 0, "exit_code": "0"}), Code::Unclear),
            (json!({"exit_code": null}), Code::Unclear),
            (json!({"output": "done"}), Code::Unsaid),
            (json!("0"), Code::Unsaid),
        ] {
            assert_eq!(Code::of(&result), code, "{result}");
        }
        assert_eq!(Code::Unsaid.and(Code::Is(1)), Code::Is(1));
        assert_eq!(Code::Is(1).and(Code::Is(0)), Code::Unclear);
        assert_eq!(Code::Unclear.and(Code::Unsaid), Code::Unclear);
    }
}
