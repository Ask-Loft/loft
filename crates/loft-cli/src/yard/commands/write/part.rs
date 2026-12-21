//! A sub-assembly's `spec-change` view compared with its part of the main Assembly's approved
//! spec diff (the Feature "Accept a sub-assembly's part in its main"), before Yard Log's lock is
//! taken, as the views are: the last such view a batch records at Specify, whose report then
//! records the comparison under `part`.

use yardlog::input::{Input, Request};
use yardlog::record::body::View;
use yardlog::record::datum::Datum;
use yardlog::record::line::SPECIFY;
use yardlog::write::Reports;
use yardlog_store::Held;

use crate::yard::branch::{Branch, log_of};
use crate::yard::commands::assembly::part::{self, Checked};
use crate::yard::page::views::Views;

/// The last `spec-change` view of `inputs` that the sub-assembly whose Yard Log `held` holds
/// records at Specify, compared with its part, where `reports` holds its report; that report then
/// records the comparison. None for any other batch.
pub(super) fn checked(
    branch: &Branch,
    held: &Held,
    views: &Views<'_>,
    (inputs, reports): (&[Input], &mut Reports),
) -> Option<Checked> {
    let log = log_of(held).filter(|log| log.is_sub_assembly())?;
    let cycle = log.assembly()?.current()?;
    if cycle.station.as_str() != SPECIFY {
        return None;
    }
    let (input, request) = inputs.iter().rev().find_map(|input| match &input.request {
        Request::Loft(request) if request.view == View::SpecChange => Some((input, request)),
        _ => None,
    })?;
    let Some(Ok((_, Datum::Map(fields)))) = reports.get_mut(&input.id) else {
        return None;
    };
    let base = request.base.as_deref().unwrap_or(views.base);
    let checked = part::check(branch, log, (views.tree, base), &input.id);
    fields.push(("part".to_owned(), Datum::from(&checked.said)));
    Some(checked)
}
