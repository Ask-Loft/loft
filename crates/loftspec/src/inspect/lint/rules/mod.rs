//! The rules of the catalog, each a check over the lint context that adds the findings it
//! raises.

mod byte_units;
mod craft;
mod history;
mod interfaces;
mod language;
mod markdown;
pub(super) mod names;
mod similarity;
mod structural;
pub(super) mod terms;
mod v2;

pub(super) use language::body_rule;

use super::context::Context;
use super::{LintConfig, Raw};

/// Every rule's findings over `context`, in the catalog's order of checks.
pub(super) fn check(context: &Context<'_>, config: &LintConfig, raw: &mut Vec<Raw>) {
    structural::check(context, raw);
    language::check(context, config, raw);
    terms::check(context, config, raw);
    v2::check(context, raw);
    history::check(context, raw);
    interfaces::check(context, raw);
    craft::check(context, config, raw);
    byte_units::check(context, raw);
}
