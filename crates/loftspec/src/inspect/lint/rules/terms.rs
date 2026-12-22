//! The rules over the term list (F-19, F-20): `SH-011`, a name or alias that two entries carry,
//! and `LQ-010`, an alias of a term in the prose of a node. [`Name`] says how a name is compared.

use crate::inspect::lint::context::{Context, Item};
use crate::inspect::lint::text::{Body, without_code_spans, words};
use crate::inspect::lint::{LintConfig, Raw, RuleId};
use crate::model::document::TermEntry;

use super::names::Name;

pub(super) fn check(context: &Context<'_>, config: &LintConfig, out: &mut Vec<Raw>) {
    let terms = &context.document().terms;
    if terms.is_empty() {
        return;
    }
    shared_names(terms, out);
    if !config.enabled(RuleId::Lq010) {
        return;
    }
    let aliases: Vec<(&TermEntry, &str, Name)> = terms
        .iter()
        .flat_map(|term| term.aliases.iter().map(move |alias| (term, alias.as_str())))
        .map(|(term, alias)| (term, alias, Name::read(alias)))
        .filter(|(.., name)| !name.is_empty())
        .collect();
    for item in context.items() {
        aliases_in(item, &aliases, out);
    }
}

/// `SH-011`: each pair of entries that carry one name or alias, and each alias equal to its own
/// term's name.
fn shared_names(terms: &[TermEntry], out: &mut Vec<Raw>) {
    let mut entries: Vec<&TermEntry> = terms.iter().collect();
    entries.sort_by_key(|term| (term.name.as_str(), term.id));
    for term in &entries {
        let own = Name::read(&term.name);
        for alias in &term.aliases {
            if Name::read(alias).repeats(&own) {
                let message = "The alias is the term's own name.";
                out.push(Raw::new(RuleId::Sh011, vec![term.id.key()], message).term(alias));
            }
        }
    }
    let carried: Vec<Vec<Name>> = entries.iter().map(|term| names(term)).collect();
    for (at, first) in entries.iter().enumerate() {
        for (second, others) in entries.iter().zip(&carried).skip(at + 1) {
            let shared = others
                .iter()
                .find_map(|other| carried[at].iter().find_map(|name| name.shared(other)));
            if let Some(shared) = shared {
                let message = format!(
                    "`{}` and `{}` both carry the name.",
                    first.name, second.name
                );
                let keys = vec![first.id.key(), second.id.key()];
                out.push(Raw::new(RuleId::Sh011, keys, message).term(shared.join(" ")));
            }
        }
    }
}

/// A term's name and aliases as compared, sorted.
fn names(term: &TermEntry) -> Vec<Name> {
    let mut names: Vec<Name> = std::iter::once(&term.name)
        .chain(&term.aliases)
        .map(|name| Name::read(name))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// `LQ-010`: each alias in the name, statement or body of a node, once per node and alias.
fn aliases_in(item: &Item<'_>, aliases: &[(&TermEntry, &str, Name)], out: &mut Vec<Raw>) {
    let (name, _) = words(&without_code_spans(&item.name()));
    let body = item.body().map(Body::read);
    let (body_tokens, lines, _) = body.as_ref().map(Body::words).unwrap_or_default();
    for (term, alias, compared) in aliases {
        let line = if compared.position(&name).is_some() {
            None
        } else if let Some(at) = compared.position(&body_tokens) {
            Some(lines[at])
        } else {
            continue;
        };
        let message = format!("The text uses an alias of the term `{}`.", term.name);
        out.push(
            Raw::new(RuleId::Lq010, vec![item.id.key()], message)
                .term(*alias)
                .line(line),
        );
    }
}

/// A node's name and body as words, as `LQ-010` reads them, read once to look for many
/// names in.
pub(crate) struct Prose {
    name: Vec<String>,
    body: Vec<String>,
}

impl Prose {
    pub fn of(name: &str, body: Option<&str>) -> Self {
        let (name, _) = words(&without_code_spans(name));
        let body = body.map(|body| Body::read(body).words().0);
        Self {
            name,
            body: body.unwrap_or_default(),
        }
    }

    /// Whether `name` occurs in the name or the body, in the singular or the plural and whatever its
    /// capitals: a reader is better given one term too many than one too few.
    pub fn uses(&self, name: &Name) -> bool {
        name.occurs(&self.name) || name.occurs(&self.body)
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::check;
    use crate::identity::Key;
    use crate::ids::{DocumentId, ProductId, TermId};
    use crate::inspect::lint::context::Context;
    use crate::inspect::lint::{LintConfig, RuleId};
    use crate::model::document::{Document, TermEntry};
    use crate::model::tree::{Details, Product};
    use crate::slug::Slug;

    fn key(n: u32) -> Key {
        Key::from(Uuid::from_u128(n.into()))
    }

    /// A Product whose name uses an alias of the one term, whose other alias is its own name.
    fn document() -> Document {
        let mut document = Document::empty(DocumentId::new(key(0)));
        document.products = vec![Product {
            id: Some(ProductId::new(key(1))),
            slug: Slug::parse("entries").unwrap(),
            name: "Entries".to_owned(),
            details: Details::default(),
            feature_groups: Vec::new(),
            constraints: Vec::new(),
        }];
        document.terms = vec![TermEntry {
            id: TermId::new(key(2)),
            name: "record".to_owned(),
            definition: "What is kept.".to_owned(),
            aliases: vec!["entry".to_owned(), "records".to_owned()],
        }];
        document
    }

    /// The rules `check` raises under `config`, before the linter drops those of a disabled rule.
    fn raised(config: &LintConfig) -> Vec<RuleId> {
        let document = document();
        let mut out = Vec::new();
        check(&Context::new(&document), config, &mut out);
        out.iter().map(|raw| raw.rule).collect()
    }

    #[test]
    fn a_disabled_alias_rule_reads_no_node_and_shared_names_are_still_found() {
        let disabled =
            LintConfig::read(Some(b"rules:\n  - rule: LQ-010\n    enabled: false\n")).unwrap();
        assert_eq!(
            raised(&LintConfig::default()),
            [RuleId::Sh011, RuleId::Lq010]
        );
        assert_eq!(raised(&disabled), [RuleId::Sh011]);
    }
}
