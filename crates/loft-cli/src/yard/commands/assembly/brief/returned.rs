//! The sections of a station's brief that carry what the person sent the station: the return
//! that started the cycle, with its reason and the issues it names; each issue still open that
//! the person answered with the station; each rejection that named the station but went
//! back first, with the answers given together with it, to an earlier one; and each gap of a
//! main's sub-assemblies the person has yet to answer.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::returns::{gaps, rejections_left_for};
use yardlog::assembly::{qa, titles};
use yardlog::log::Block;
use yardlog::record::assembly::{Assembly, Cycle, Ending, Return};
use yardlog::record::body::{Body, Issue};
use yardlog::record::line::Station;

use crate::yard::page::render;

/// How the brief lists issues, and how it asks for a review's finding to be closed.
const CLOSE: &str = "Each issue by its id, with what it stands on. Close a review's finding with \
                     a task that names its id in `closes`.";

/// The sections of the brief of `station` in `cycle` that carry what the person sent it, each
/// putting into `fields` what it lists.
pub(super) fn sections(
    log: &YardLog,
    assembly: &Assembly,
    (cycle, station): (&Cycle, &Station),
    fields: &mut Value,
) -> Vec<String> {
    let back = started_by(assembly, cycle);
    let mut text = Vec::new();
    if let Some(back) = back {
        text.extend(returned(log, assembly, (back, station), fields));
    }
    if let Some((issues, section)) = left(log, station, back) {
        fields["issues"] = issues;
        text.push(section);
    }
    if let Some((rejections, section)) = rejected(log, (cycle, station)) {
        fields["rejections"] = rejections;
        text.push(section);
    }
    if let Some((gaps, section)) = gapped(log) {
        fields["gaps"] = gaps;
        text.push(section);
    }
    text
}

/// Each gap of the main's sub-assemblies still open, by its key, its id, its prompt, the
/// sub-assembly that raised it and the nodes it stands on, and the section of the brief that lists
/// them, where there is any (the Feature "Raise a spec gap in the main").
fn gapped(log: &YardLog) -> Option<(Value, String)> {
    let (listed, lines): (Vec<Value>, Vec<String>) = (gaps::open(log).into_iter())
        .map(|(block, question, gap)| {
            let mut listed = json!({
                "key": block.key.to_string(),
                "id": block.id.to_string(),
                "prompt": question.prompt,
            });
            if let (Some(all), Value::Object(raised)) = (listed.as_object_mut(), render::gap(gap)) {
                all.extend(raised);
            }
            let on: Vec<String> = (gap.nodes.iter())
                .map(|node| format!("the {} `{}` (\"{}\")", node.kind, node.key, node.name))
                .collect();
            let on = if on.is_empty() {
                "on no node of its part".to_owned()
            } else {
                format!("on {}", on.join(", "))
            };
            let line = format!(
                "- `{}`, of sub-assembly {} (\"{}\"), {on}: {}",
                block.id, gap.sub.number, gap.sub.name, question.prompt
            );
            (listed, line)
        })
        .unzip();
    if listed.is_empty() {
        return None;
    }
    let section = format!(
        "## The spec gaps its sub-assemblies raised\n\nThe person has yet to answer these gaps \
         that its sub-assemblies found in their parts, by sending the Assembly back to Specify or \
         setting a gap aside. Each by its id, with the sub-assembly that raised it and the nodes it \
         stands on.\n\n{}",
        lines.join("\n")
    );
    Some((Value::Array(listed), section))
}

/// The return that started `cycle`: the one the cycle before it ended with, where it sent the
/// Assembly back to `cycle`'s station.
fn started_by<'a>(assembly: &'a Assembly, cycle: &Cycle) -> Option<&'a Return> {
    let cycles = assembly.cycles_in_order();
    let at = cycles.iter().position(|each| each.key == cycle.key)?;
    let before = cycles.get(at.checked_sub(1)?)?;
    let Some(Ending::Returned(key)) = before.end.as_ref().map(|end| &end.how) else {
        return None;
    };
    (assembly.returns.iter()).find(|back| back.key == *key && back.to == cycle.station)
}

/// The sections of the return `back` that sent the Assembly back to `station`: the station it
/// came from and its reason, the person's prompt for the stage, and each issue it names.
fn returned(
    log: &YardLog,
    assembly: &Assembly,
    (back, station): (&Return, &Station),
    fields: &mut Value,
) -> Vec<String> {
    let from = title_of(assembly, back);
    fields["returned"] = json!({
        "key": back.key.to_string(),
        "from": { "id": back.from.as_str(), "title": from },
        "reason": back.reason,
    });
    let mut text = vec![format!(
        "## Sent back from {from}\n\nThe person sent the Assembly back to {}. Their prompt for \
         the stage:\n\n{}",
        titles::of_station(station),
        quoted(&back.reason)
    )];
    let named = (back.issues.iter()).filter_map(|key| log.block(*key).map(|(_, block)| block));
    if let Some((issues, lines)) = listed(named) {
        fields["returned"]["issues"] = issues;
        text.push(format!("### The issues it carries\n\n{CLOSE}\n\n{lines}"));
    }
    text
}

/// Each issue still open that the person answered with `station`, but those the return `back`
/// that started the cycle names, and the section of the brief that lists them, where there is
/// any: issues answered together go back first to the earliest station picked, and those left
/// for a later one reach it only through its brief.
fn left(log: &YardLog, station: &Station, back: Option<&Return>) -> Option<(Value, String)> {
    let named = back.map_or(&[][..], |back| back.issues.as_slice());
    let left =
        (qa::left_for(log, &station.id).into_iter()).filter(|block| !named.contains(&block.key));
    let (issues, lines) = listed(left)?;
    let title = titles::of_station(station);
    let section = format!(
        "## The issues left for {title}\n\nThe person answered these issues with {title}, and \
         they are still open. {CLOSE}\n\n{lines}"
    );
    Some((issues, section))
}

/// Each rejection that named `station` and went back with a return to an earlier station, where
/// `cycle` is the station's first cycle after that return, and the section of the brief that
/// gives them, where there is any.
fn rejected(log: &YardLog, (cycle, station): (&Cycle, &Station)) -> Option<(Value, String)> {
    let left = rejections_left_for(log, cycle);
    if left.is_empty() {
        return None;
    }
    let listed = (left.iter()).map(|each| {
        json!({
            "key": each.block.key.to_string(),
            "id": each.block.id.to_string(),
            "reason": each.reason,
        })
    });
    let entries =
        (left.iter()).map(|each| format!("### `{}`\n\n{}", each.block.id, quoted(each.reason)));
    let title = titles::of_station(station);
    let section = format!(
        "## The rejections left for {title}\n\nThe person rejected these blocks naming {title}, \
         and the Assembly went back first to an earlier station. Each by the id of the block \
         rejected, with the person's reason: work from it as from their prompt.\n\n{}",
        entries.collect::<Vec<_>>().join("\n\n")
    );
    Some((Value::Array(listed.collect()), section))
}

/// The issues among `blocks`, each by its key, its id, its prompt and what it stands on, and the
/// lines of the brief that list them, where there is any.
fn listed<'a>(blocks: impl Iterator<Item = &'a Block>) -> Option<(Value, String)> {
    let (listed, lines): (Vec<Value>, Vec<String>) = blocks
        .filter_map(|block| {
            let Body::Question(question) = &block.current().body else {
                return None;
            };
            let issue = question.issue.as_ref()?;
            let listed = json!({
                "key": block.key.to_string(),
                "id": block.id.to_string(),
                "prompt": question.prompt,
                "standsOn": render::issue(issue),
            });
            let line = format!(
                "- `{}`, {}: {}",
                block.id,
                question.header,
                stands_on(issue)
            );
            Some((listed, line))
        })
        .unzip();
    if listed.is_empty() {
        return None;
    }
    Some((Value::Array(listed), lines.join("\n")))
}

/// What the issue `issue` stands on, in words.
fn stands_on(issue: &Issue) -> String {
    match issue {
        Issue::Run(run) => format!("the failed run `{run}`"),
        Issue::Finding {
            rule,
            node: Some(node),
            ..
        } => format!("the finding {rule} on `{node}`"),
        Issue::Finding { rule, .. } => format!("the finding {rule}"),
        Issue::Review(words) => format!("the review's finding: {words}"),
    }
}

/// The title of the station `back` came from.
fn title_of(assembly: &Assembly, back: &Return) -> String {
    assembly.line.station(&back.from).map_or_else(
        || back.from.as_str().to_owned(),
        |(_, station)| titles::of_station(station).to_owned(),
    )
}

/// `text` as a Markdown quotation.
fn quoted(text: &str) -> String {
    text.lines()
        .map(|line| format!("> {line}").trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
}
