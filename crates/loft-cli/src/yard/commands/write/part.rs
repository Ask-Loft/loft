//! A sub-assembly's `spec-change` view compared with its part of the main Assembly's approved
//! spec diff (the Feature "Accept a sub-assembly's part in its main"), before Yard Log's lock is
//! taken, as the views are: the last such view a batch records at Specify, whose report then
//! records the comparison under `part`. Every node outside the part is held to the base as git
//! last fetched it (the Feature "Follow the base"), at the branch's merge base with it, whatever
//! base the view names, so that neither the view nor a local base branch left behind by a fetch
//! moves what counts as outside the part.

use yardlog::input::{Input, Request};
use yardlog::record::body::View;
use yardlog::record::datum::Datum;
use yardlog::record::line::SPECIFY;
use yardlog::write::Reports;

use crate::yard::commands::assembly::part::{self, Checked};
use crate::yard::commands::read::behind::Against;
use crate::yard::page::views::Views;

/// The last `spec-change` view of `inputs` that the sub-assembly whose Yard Log and main `against`
/// gives records at Specify, compared with its part, where `reports` holds its report; that report
/// then records the comparison. None for any other batch.
pub(super) fn checked(
    against: &Against<'_>,
    views: &Views<'_>,
    (inputs, reports): (&[Input], &mut Reports),
) -> Option<Checked> {
    let log = against.log();
    let cycle = log.assembly()?.current()?;
    if !log.is_sub_assembly() || cycle.station.as_str() != SPECIFY {
        return None;
    }
    let input = inputs.iter().rev().find(|input| {
        matches!(&input.request, Request::Loft(request) if request.view == View::SpecChange)
    })?;
    let Some(Ok((_, Datum::Map(fields)))) = reports.get_mut(&input.id) else {
        return None;
    };
    let main = against.main_on()?;
    let branch = against.branch();
    let checked = match branch.git.fetched_base(views.tree, &log.root.base) {
        Ok(fetched) => part::check(main, log, (views.tree, &fetched), &input.id),
        Err(error) => part::unchecked(&format!(
            "the base `{}` as git last fetched it cannot be read: {error}",
            log.root.base
        )),
    };
    fields.push(("part".to_owned(), Datum::from(&checked.said)));
    Some(checked)
}
