//! The rules over the term list: `SH-011`, a name or alias two terms carry, and `LQ-010`, an
//! alias in prose (F-19, F-20).

use loftspec::inspect::lint::{RuleId, Severity, WORDS_IN_S};
use loftspec::model::document::{Document, TermEntry};

use crate::common::check::lint::{added, findings, keys, of, severity};
use crate::common::{criterion, key, requirement, small_document, term};

/// The small document with the term "record" (alias "entry") and one more Requirement under
/// F-1 whose statement is `text` and whose criterion is `criterion_name`.
fn with(text: &str, criterion_name: &str) -> Document {
    let mut document = small_document();
    document.terms = vec![term(50, "record", &["entry", "change set"])];
    let feature = &mut document.products[0].feature_groups[0].features[0];
    feature.requirements.push(requirement(
        key(60),
        text,
        vec![criterion(key(61), criterion_name)],
    ));
    document
}

/// The alias each `LQ-010` finding names, with the keys of its subjects.
fn aliases(document: &Document) -> Vec<(String, Vec<loftspec::identity::Key>)> {
    let all = findings(document);
    of(&all, RuleId::Lq010)
        .into_iter()
        .map(|finding| (finding.term.clone().unwrap(), keys(finding)))
        .collect()
}

#[test]
fn an_alias_in_prose_yields_one_finding_per_node_and_alias_naming_the_term() {
    let document = with(
        "The writer shall write an entry, and then another entry.",
        "The entry is written.",
    );
    let all = findings(&document);
    let found = of(&all, RuleId::Lq010);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(keys(found[0]), [key(60)]);
    assert_eq!(keys(found[1]), [key(61)]);
    assert!(found.iter().all(|f| f.term.as_deref() == Some("entry")));
    assert!(found.iter().all(|f| f.message.contains("`record`")));
    assert_eq!(severity(RuleId::Lq010), Severity::Warning);
}

#[test]
fn the_name_and_body_of_every_node_and_each_statement_are_read() {
    let mut document = with("The writer shall write keys.", "Keys are written.");
    document.products[0].name = "Entry Product".to_owned();
    document.products[0].feature_groups[0].features[0]
        .details
        .body = Some("Each entry has a key.\n".to_owned());
    document.components[0].component.name = "Entry store".to_owned();
    let found = aliases(&document);
    assert_eq!(found.len(), 3, "{found:?}");
    let body = findings(&document)
        .into_iter()
        .filter(|f| f.rule == RuleId::Lq010)
        .find(|f| f.body_line.is_some());
    assert_eq!(body.unwrap().body_line, Some(1));
}

#[test]
fn an_alias_matches_whole_words_in_any_case_with_or_without_a_plural() {
    let found = |text: &str| aliases(&with(text, "It holds.")).len();
    assert_eq!(found("The writer shall write Entries."), 1);
    assert_eq!(found("The writer shall write ENTRY lines."), 1);
    assert_eq!(found("The writer shall write an entryway."), 0);
    assert_eq!(found("The writer shall write a reentry."), 0);
}

#[test]
fn an_alias_of_two_words_matches_them_across_any_run_of_spaces() {
    let mut document = with("The writer shall write a change   set.", "It holds.");
    added(&mut document).details.body = Some("Two change\nsets.\n".to_owned());
    let found = aliases(&document);
    assert_eq!(found, [("change set".to_owned(), vec![key(60)])]);
}

#[test]
fn an_alias_in_a_code_span_or_code_block_is_not_reported() {
    let mut document = with("The writer shall write an `entry` field.", "It holds.");
    added(&mut document).details.body = Some("```\nentry\n```\n\nA `entry` span.\n".to_owned());
    assert_eq!(aliases(&document), []);
}

#[test]
fn a_terms_own_name_in_prose_is_not_reported() {
    let mut document = with("The writer shall write a record.", "Records are written.");
    assert_eq!(aliases(&document), []);
    document.terms[0].aliases.clear();
    assert_eq!(aliases(&document), []);
}

#[test]
fn an_empty_term_list_yields_no_alias_finding() {
    let mut document = with("The writer shall write an entry.", "It holds.");
    document.terms.clear();
    assert_eq!(aliases(&document), []);
}

/// The `SH-011` findings of a document whose term list is `terms`.
fn shared(terms: Vec<TermEntry>) -> Vec<(Option<String>, Vec<loftspec::identity::Key>)> {
    let mut document = small_document();
    document.terms = terms;
    let all = findings(&document);
    of(&all, RuleId::Sh011)
        .into_iter()
        .map(|finding| (finding.term.clone(), keys(finding)))
        .collect()
}

#[test]
fn a_name_or_alias_two_terms_carry_yields_one_finding_naming_both() {
    let found = shared(vec![
        term(50, "record", &["entry"]),
        term(51, "row", &["entry"]),
        term(52, "table", &[]),
    ]);
    assert_eq!(found, [(Some("entry".to_owned()), vec![key(50), key(51)])]);
    let named = shared(vec![term(50, "record", &[]), term(51, "row", &["record"])]);
    assert_eq!(named, [(Some("record".to_owned()), vec![key(50), key(51)])]);
    assert_eq!(severity(RuleId::Sh011), Severity::Warning);
}

#[test]
fn an_alias_equal_to_its_own_terms_name_yields_one_finding_naming_the_term() {
    let found = shared(vec![term(50, "record", &["Records"])]);
    assert_eq!(found, [(Some("Records".to_owned()), vec![key(50)])]);
}

#[test]
fn names_and_aliases_are_compared_in_any_case_and_with_or_without_a_plural() {
    let found = shared(vec![
        term(50, "Audit Entry", &[]),
        term(51, "log line", &["audit entries"]),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        shared(vec![term(50, "record", &[]), term(51, "row", &[])]),
        []
    );
}

/// The small document with one term per entry of `terms`, each a name and its aliases, and one
/// more Requirement whose body is `body`.
fn with_terms(terms: &[(&str, &[&str])], body: &str) -> Document {
    let mut document = with("The writer shall write keys.", "It holds.");
    document.terms = (50..)
        .zip(terms)
        .map(|(n, (name, aliases))| term(n, name, aliases))
        .collect();
    added(&mut document).details.body = Some(format!("{body}\n"));
    document
}

/// The aliases `LQ-010` reports in `body`.
fn reported(terms: &[(&str, &[&str])], body: &str) -> Vec<String> {
    let found = aliases(&with_terms(terms, body));
    found.into_iter().map(|(alias, _)| alias).collect()
}

/// Whether `LQ-010` reports the one alias `alias` in `body`.
fn reports(alias: &str, body: &str) -> bool {
    reported(&[("thing", &[alias])], body) == [alias]
}

/// The names `SH-011` gives for two terms named `first` and `second`.
fn one_name(first: &str, second: &str) -> Vec<String> {
    let found = shared(vec![term(50, first, &[]), term(51, second, &[])]);
    found.into_iter().filter_map(|(name, _)| name).collect()
}

#[test]
fn a_word_matches_its_regular_plural_whatever_letter_it_ends_in() {
    for (singular, plural) in [
        ("invoice", "invoices"),
        ("alias", "aliases"),
        ("bus", "buses"),
        ("status", "statuses"),
        ("hero", "heroes"),
        ("photo", "photos"),
        ("box", "boxes"),
        ("class", "classes"),
        ("buzz", "buzzes"),
        ("branch", "branches"),
        ("cache", "caches"),
        ("cookie", "cookies"),
        ("menu", "menus"),
        ("policy", "policies"),
        ("premise", "premises"),
        ("sip", "sips"),
        ("v12", "v12s"),
    ] {
        for (alias, text) in [(singular, plural), (plural, singular), (plural, plural)] {
            let body = format!("The {text} of it.");
            assert!(reports(alias, &body), "{alias} in {body}");
        }
        assert_eq!(one_name(singular, plural), [singular]);
        assert_eq!(one_name(plural, singular), [singular]);
    }
    assert_eq!(one_name("record", "records"), ["record"]);
}

#[test]
fn words_that_only_look_like_a_plural_are_apart() {
    for (alias, text) in [
        ("do", "does"),
        ("go", "goes"),
        ("it", "its"),
        ("clas", "class"),
        ("invoice", "invoiced"),
        ("invoicess", "invoice"),
        ("cookys", "cookies"),
    ] {
        let body = format!("The {text} of it.");
        assert!(!reports(alias, &body), "{alias} in {body}");
        assert_eq!(one_name(alias, text), Vec::<String>::new());
    }
    assert!(reports("tie", "The ties of it."), "a word of four letters");
}

#[test]
fn a_published_word_in_s_is_no_plural() {
    for (word, other) in [
        ("news", "new"),
        ("analytics", "analytic"),
        ("plus", "PLU"),
        ("axis", "AXI"),
        ("this", "THI"),
        ("does", "DOE"),
        ("coaps", "coap"),
        ("POP3S", "POP3"),
    ] {
        for (alias, text) in [(word, other), (other, word)] {
            let body = format!("The {text} of it.");
            assert!(!reports(alias, &body), "{alias} in {body}");
        }
        assert!(reports(word, &format!("The {word} of it.")));
        assert_eq!(one_name(word, other), Vec::<String>::new());
    }
}

#[test]
fn the_words_in_s_that_are_no_plural_are_the_published_list() {
    let published = include_str!("../../../../../testdata/golden/words-in-s.txt");
    let listed: Vec<&str> = published.lines().collect();
    assert_eq!(listed, WORDS_IN_S);
    assert!(listed.is_sorted(), "the list is searched in order");
    assert!(listed.iter().all(|word| word.ends_with('s')));
}

#[test]
fn a_name_of_one_word_with_a_capital_is_no_plural_of_another_word() {
    for (name, word) in [
        ("Windows", "window"),
        ("Pages", "page"),
        ("Teams", "team"),
        ("Analytics", "analytic"),
        ("HTTPS", "HTTP"),
        ("macOS", "maco"),
    ] {
        assert!(!reports(name, &format!("The {word} of it.")), "{name}");
        assert!(reports(
            name,
            &format!("The {} of it.", name.to_lowercase())
        ));
        assert_eq!(one_name(word, name), Vec::<String>::new());
        assert_eq!(one_name(name, word), Vec::<String>::new());
    }
}

#[test]
fn two_terms_that_both_hold_a_capital_are_compared_as_a_word_and_its_plural() {
    for (singular, plural, shared) in [
        ("Invoice", "Invoices", "invoice"),
        ("Policy", "Policies", "policy"),
        ("Status", "Statuses", "status"),
    ] {
        assert_eq!(one_name(singular, plural), [shared]);
        assert_eq!(one_name(plural, singular), [shared]);
    }
    let found = shared(vec![
        term(50, "Order", &[]),
        term(51, "Purchase", &["Orders"]),
    ]);
    assert_eq!(found, [(Some("order".to_owned()), vec![key(50), key(51)])]);
    assert_eq!(one_name("CIF", "CIFS"), Vec::<String>::new());
    assert_eq!(one_name("CAS", "Cases"), Vec::<String>::new());
}

#[test]
fn an_acronym_with_a_lowercase_s_is_a_plural() {
    assert!(reports("APIs", "The API of it."));
    assert!(reports("API", "The APIs of it."));
    assert_eq!(one_name("API", "APIs"), ["api"]);
    assert!(reports("MP3s", "The MP3 of it."));
    assert!(!reports("PRs", "The PR of it."), "three characters");
    assert_eq!(one_name("PR", "PRs"), Vec::<String>::new());
    assert!(
        !reports("Ages", "The age of it."),
        "one capital is no acronym"
    );
}

#[test]
fn an_acronym_in_capitals_that_ends_in_s_has_no_plural() {
    for (acronym, word) in [("CAS", "cases"), ("DOS", "doses"), ("CLOS", "closes")] {
        assert!(
            !reports(acronym, &format!("The {word} of it.")),
            "{acronym}"
        );
        assert!(reports(acronym, &format!("The {acronym} of it.")));
        assert_eq!(one_name(acronym, word), Vec::<String>::new());
        assert_eq!(one_name(word, acronym), Vec::<String>::new());
    }
    assert!(reports("Status", "The statuses of it."));
}

#[test]
fn an_alias_of_two_words_in_the_plural_matches_its_singular_in_any_case() {
    for alias in ["audit rows", "Audit Rows"] {
        let found = reported(&[("audit entry", &[alias])], "Each audit row is kept.");
        assert_eq!(found, [alias]);
    }
    assert_eq!(one_name("Audit Row", "Audit Rows"), ["audit row"]);
}

#[test]
fn a_text_that_is_an_alias_and_the_plural_of_another_is_reported_for_each() {
    let windows: (&str, &[&str]) = ("Microsoft Windows", &["Windows"]);
    let body = "The user can open two windows.";
    let pane = reported(&[("pane", &["window"]), windows], body);
    assert_eq!(pane, ["Windows", "window"]);
    assert_eq!(reported(&[("window", &[]), windows], body), ["Windows"]);
}

#[test]
fn an_alias_is_compared_with_its_own_terms_name_whatever_its_capitals() {
    let found = |name: &str, alias: &str| shared(vec![term(50, name, &[alias])]).len();
    assert_eq!(found("page", "Pages"), 1);
    assert_eq!(found("Pages", "page"), 1);
    assert_eq!(found("bus", "buses"), 1);
    assert_eq!(found("cases", "CAS"), 1);
    assert_eq!(found("new", "News"), 0);
}
