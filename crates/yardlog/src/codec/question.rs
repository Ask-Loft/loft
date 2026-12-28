//! The fields of a version of a `question`: its prompt, header, context and options, its roles,
//! what an issue of QA stands on, the move of an Assembly's base it asks about, with what that
//! move touched when the question was sent, and the gap in a sub-assembly's part it raises.

use loft_common::yaml::{Node, Out};

use super::acts::{Field, flag, optional, text, texts, token};
use super::reader::{Fields, Read, at};
use crate::record::body::{BaseMove, Choice, Gap, GapSub, Issue, Question, Touched, TouchedNode};
use crate::record::keys::{BlockKey, RunKey};

pub(super) fn write(fields: &mut Vec<Field>, question: &Question) {
    fields.push(("prompt", text(&question.prompt)));
    fields.push(("header", text(&question.header)));
    optional(fields, "context", question.context.as_ref());
    let options = question
        .options
        .iter()
        .map(|choice| {
            let mut option = vec![("label", text(&choice.label))];
            optional(&mut option, "detail", choice.detail.as_ref());
            flag(&mut option, "recommended", choice.recommended);
            Out::Mapping(option)
        })
        .collect();
    fields.push(("options", Out::Sequence(options)));
    flag(fields, "multiple", question.multiple);
    flag(fields, "ownWords", question.own_words);
    texts(fields, "roles", &question.roles);
    if let Some(issue) = &question.issue {
        let on = match issue {
            Issue::Run(run) => vec![("run", token(run))],
            Issue::Finding { view, rule, node } => {
                let mut on = vec![("view", token(view)), ("rule", token(rule))];
                if let Some(node) = node {
                    on.push(("node", token(node)));
                }
                on
            }
            Issue::Review(words) => vec![("review", text(words))],
        };
        fields.push(("issue", Out::Mapping(on)));
    }
    if let Some(moved) = &question.base_move {
        fields.push(("baseMove", write_base_move(moved)));
    }
    if let Some(gap) = &question.gap {
        fields.push(("gap", write_gap(gap)));
    }
}

/// A base-move question's move: its commit, whether the branch held it, and the files and the
/// spec nodes it touched.
fn write_base_move(moved: &BaseMove) -> Out {
    let mut fields = vec![("commit", token(&moved.commit))];
    flag(&mut fields, "held", moved.held);
    texts(&mut fields, "files", &moved.touched.files);
    if !moved.touched.nodes.is_empty() {
        fields.push(("nodes", write_nodes(&moved.touched.nodes)));
    }
    Out::Mapping(fields)
}

/// A gap: the sub-assembly that raised it, by its number, name and branch, and the nodes it stands
/// on.
fn write_gap(gap: &Gap) -> Out {
    let sub = Out::Mapping(vec![
        ("number", Out::Integer(u64::from(gap.sub.number))),
        ("name", text(&gap.sub.name)),
        ("branch", text(&gap.sub.branch)),
    ]);
    let mut fields = vec![("subAssembly", sub)];
    if !gap.nodes.is_empty() {
        fields.push(("nodes", write_nodes(&gap.nodes)));
    }
    Out::Mapping(fields)
}

/// Spec nodes, each by its key, its kind and its name.
fn write_nodes(nodes: &[TouchedNode]) -> Out {
    let nodes = (nodes.iter())
        .map(|node| {
            Out::Mapping(vec![
                ("key", token(&node.key)),
                ("kind", token(&node.kind)),
                ("name", text(&node.name)),
            ])
        })
        .collect();
    Out::Sequence(nodes)
}

pub(super) fn read(fields: &mut Fields<'_>) -> Read<Question> {
    let prompt = fields.text("prompt")?;
    let header = fields.text("header")?;
    let context = fields.optional_text("context")?;
    let mut options = Vec::new();
    for node in fields.list("options")? {
        let mut option = Fields::of(node)?;
        options.push(Choice {
            label: option.text("label")?,
            detail: option.optional_text("detail")?,
            recommended: option.flag("recommended")?,
        });
        option.finish()?;
    }
    Ok(Question {
        prompt,
        header,
        context,
        options,
        multiple: fields.flag("multiple")?,
        own_words: fields.flag("ownWords")?,
        roles: fields.texts("roles")?,
        issue: fields.get("issue").map(read_issue).transpose()?,
        base_move: fields.get("baseMove").map(read_base_move).transpose()?,
        gap: fields.get("gap").map(read_gap).transpose()?,
    })
}

fn read_gap(node: &Node) -> Read<Gap> {
    let mut fields = Fields::of(node)?;
    let mut raised = Fields::of(fields.required("subAssembly")?)?;
    let number = raised.integer("number")?;
    let number = u32::try_from(number)
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(|| {
            at(
                raised.position,
                format!("`{number}` is no sub-assembly's number"),
            )
        })?;
    let sub = GapSub {
        number,
        name: raised.text("name")?,
        branch: raised.text("branch")?,
    };
    raised.finish()?;
    let nodes = read_nodes(&mut fields)?;
    fields.finish()?;
    Ok(Gap { sub, nodes })
}

/// The spec nodes `fields` lists under `nodes`, none where it lists none.
fn read_nodes(fields: &mut Fields<'_>) -> Read<Vec<TouchedNode>> {
    let mut nodes = Vec::new();
    for node in fields.list("nodes")? {
        let mut entry = Fields::of(node)?;
        nodes.push(TouchedNode {
            key: entry.key("key")?,
            kind: entry.text("kind")?,
            name: entry.text("name")?,
        });
        entry.finish()?;
    }
    Ok(nodes)
}

fn read_issue(node: &Node) -> Read<Issue> {
    let mut fields = Fields::of(node)?;
    let issue = if let Some(run) = fields.get("run") {
        Issue::Run(RunKey::new(super::reader::key(run)?))
    } else if let Some(view) = fields.get("view") {
        Issue::Finding {
            view: BlockKey::new(super::reader::key(view)?),
            rule: fields.text("rule")?,
            node: fields.get("node").map(super::reader::key).transpose()?,
        }
    } else {
        Issue::Review(fields.text("review")?)
    };
    fields.finish()?;
    Ok(issue)
}

fn read_base_move(node: &Node) -> Read<BaseMove> {
    let mut fields = Fields::of(node)?;
    let commit = fields.text("commit")?;
    let held = fields.flag("held")?;
    let files = fields.texts("files")?;
    let nodes = read_nodes(&mut fields)?;
    fields.finish()?;
    Ok(BaseMove {
        commit,
        held,
        touched: Touched { files, nodes },
    })
}
