//! The linter (CMP-7, F-19..F-23): the structural rules `SH-001`..`SH-011`, the language
//! rules `LQ-001`..`LQ-010`, the v2 rules `V2-001`..`V2-004` and `V2-009`, the rules of the
//! writing craft `V2-005`..`V2-008` and `V2-014`, the rules of decision history `V2-010` and
//! `V2-011`, the rules of Interfaces `V2-012` and `V2-013`, and the rules of monitoring bindings
//! `V2-015`..`V2-020`, each finding a typed record in a stable order. The configuration is
//! `spec/lint.yaml`, part of the tree the linter is given; no flag, environment variable, clock
//! or locale changes a finding (RQ-106). The linter changes nothing in the document (CON-9).

mod config;
mod context;
pub mod report;
mod rules;
mod text;

use std::cmp::Ordering;
use std::fmt;

pub use config::defaults::{FUNCTION_WORDS, defaults_text};
pub use config::groups::Groups;
pub use config::{LintConfig, Similarity};
pub use report::{TermReport, term_report};
pub(crate) use rules::names::Name;
pub use rules::names::WORDS_IN_S;
pub(crate) use rules::terms::Prose;

use crate::base::wire::wire_names;
use crate::codec::{Site, SitedDeclaration, Sites, write_sites};
use crate::identity::Key;
use crate::model::document::Document;

use self::context::Context;

/// A rule of the catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleId {
    Sh001,
    Sh002,
    Sh003,
    Sh004,
    Sh005,
    Sh006,
    Sh007,
    Sh008,
    Sh009,
    Sh010,
    Sh011,
    Lq001,
    Lq002,
    Lq003,
    Lq004,
    Lq005,
    Lq006,
    Lq007,
    Lq008,
    Lq009,
    Lq010,
    V2001,
    V2002,
    V2003,
    V2004,
    V2005,
    V2006,
    V2007,
    V2008,
    V2009,
    V2010,
    V2011,
    V2012,
    V2013,
    V2014,
    V2015,
    V2016,
    V2017,
    V2018,
    V2019,
    V2020,
    Td001,
    Td002,
    Td003,
}

wire_names!(RuleId {
    Sh001 => "SH-001",
    Sh002 => "SH-002",
    Sh003 => "SH-003",
    Sh004 => "SH-004",
    Sh005 => "SH-005",
    Sh006 => "SH-006",
    Sh007 => "SH-007",
    Sh008 => "SH-008",
    Sh009 => "SH-009",
    Sh010 => "SH-010",
    Sh011 => "SH-011",
    Lq001 => "LQ-001",
    Lq002 => "LQ-002",
    Lq003 => "LQ-003",
    Lq004 => "LQ-004",
    Lq005 => "LQ-005",
    Lq006 => "LQ-006",
    Lq007 => "LQ-007",
    Lq008 => "LQ-008",
    Lq009 => "LQ-009",
    Lq010 => "LQ-010",
    V2001 => "V2-001",
    V2002 => "V2-002",
    V2003 => "V2-003",
    V2004 => "V2-004",
    V2005 => "V2-005",
    V2006 => "V2-006",
    V2007 => "V2-007",
    V2008 => "V2-008",
    V2009 => "V2-009",
    V2010 => "V2-010",
    V2011 => "V2-011",
    V2012 => "V2-012",
    V2013 => "V2-013",
    V2014 => "V2-014",
    V2015 => "V2-015",
    V2016 => "V2-016",
    V2017 => "V2-017",
    V2018 => "V2-018",
    V2019 => "V2-019",
    V2020 => "V2-020",
    Td001 => "TD-001",
    Td002 => "TD-002",
    Td003 => "TD-003",
});

impl RuleId {
    /// The rules of the term report, which only `loft terms` runs.
    pub const TERM_REPORT: [Self; 3] = [Self::Td001, Self::Td002, Self::Td003];
}

impl fmt::Display for RuleId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// How much a finding matters, from least to most. Ordered so that a finding is "at or above" a
/// severity when it compares greater or equal (RQ-139).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Hint,
    Info,
    Warning,
}

wire_names!(Severity {
    Hint => "hint",
    Info => "info",
    Warning => "warning",
});

impl fmt::Display for Severity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// An element a finding names, and where it is written when the tree says so (AC-417, AC-418,
/// AC-419).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub key: Key,
    pub site: Option<Site>,
}

/// One finding (RQ-103).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: RuleId,
    pub severity: Severity,
    /// Where the finding stands, for one about a line that is no element's, such as a line of
    /// `spec/berth.yaml`; a finding without one stands at its first subject.
    pub site: Option<Site>,
    /// The elements the finding names, in the order the rule names them.
    pub subjects: Vec<Subject>,
    /// The term, tag, clause, reference or part of a monitoring binding the finding is about,
    /// where it has one.
    pub term: Option<String>,
    /// The line of the body the finding is in, counted from 1, where it is in a body (AC-371).
    pub body_line: Option<usize>,
    pub message: String,
}

/// What makes a finding of one tree the same as a finding of another (the `loft check` Feature):
/// its rule, the keys it names in any order, and its term. Its site, body line and message are
/// left out, since a moved node changes the one and a count the other.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Identity {
    pub rule: RuleId,
    pub keys: Vec<Key>,
    pub term: Option<String>,
}

impl Finding {
    /// The finding's identity across trees.
    #[must_use]
    pub fn identity(&self) -> Identity {
        let mut keys: Vec<Key> = self.subjects.iter().map(|subject| subject.key).collect();
        keys.sort_unstable();
        Identity {
            rule: self.rule,
            keys,
            term: self.term.clone(),
        }
    }

    /// Where a report places the finding: where it stands, or else at its first subject.
    #[must_use]
    pub fn place(&self) -> Option<&Site> {
        let subject = || self.subjects.first()?.site.as_ref();
        self.site.as_ref().or_else(subject)
    }

    /// The order of a report: file path, line, column, rule, then the keys the finding names
    /// (AC-420); then the body line and the term, so that no two findings tie.
    fn order(&self, other: &Self) -> Ordering {
        let keys = |finding: &Self| finding.subjects.iter().map(|s| s.key).collect::<Vec<_>>();
        self.place()
            .cmp(&other.place())
            .then(self.rule.cmp(&other.rule))
            .then_with(|| keys(self).cmp(&keys(other)))
            .then(self.body_line.cmp(&other.body_line))
            .then_with(|| self.term.cmp(&other.term))
    }
}

impl fmt::Display for Finding {
    /// `<path>:<line>:<column>: <severity> <rule>: <message>`, every site the finding names
    /// first (RQ-158), its own before its subjects', then the term and the body line where the
    /// finding has them.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let subjects = self
            .subjects
            .iter()
            .map(|subject| subject.site.as_ref().ok_or(subject.key));
        write_sites(formatter, self.site.iter().map(Ok).chain(subjects))?;
        write!(
            formatter,
            "{} {}: {}",
            self.severity, self.rule, self.message
        )?;
        if let Some(term) = &self.term {
            write!(formatter, " `{term}`")?;
        }
        if let Some(line) = self.body_line {
            write!(formatter, " (body line {line})")?;
        }
        Ok(())
    }
}

/// A finding before its subjects are placed: the rule, the keys it names and what it says.
pub(crate) struct Raw {
    pub rule: RuleId,
    pub site: Option<Site>,
    pub keys: Vec<Key>,
    pub term: Option<String>,
    pub body_line: Option<usize>,
    pub message: String,
}

impl Raw {
    pub(crate) fn new(rule: RuleId, keys: Vec<Key>, message: impl Into<String>) -> Self {
        Self {
            rule,
            site: None,
            keys,
            term: None,
            body_line: None,
            message: message.into(),
        }
    }

    pub(crate) fn at(mut self, site: Site) -> Self {
        self.site = Some(site);
        self
    }

    pub(crate) fn term(mut self, term: impl Into<String>) -> Self {
        self.term = Some(term.into());
        self
    }

    pub(crate) const fn line(mut self, body_line: Option<usize>) -> Self {
        self.body_line = body_line;
        self
    }
}

/// The number of findings `rule` raises on `document` under `config`, for a lexical rule that
/// reads bodies only (`V2-007`), without running any other rule; zero for any other rule.
/// It counts what [`lint`] reports for the rule.
#[must_use]
pub fn count_body_rule(document: &Document, config: &LintConfig, rule: RuleId) -> usize {
    let context = Context::new(document);
    let mut raw = Vec::new();
    rules::body_rule(&context, config, rule, &mut raw);
    raw.iter()
        .filter(|finding| config.enabled(finding.rule))
        .filter(|finding| !config.suppresses(finding.rule, &finding.keys))
        .count()
}

/// One version of a document as the linter is given it: the document, where its keys are written,
/// which is empty for a document that no tree holds, and the monitoring declaration its tree holds
/// beside it.
#[derive(Debug, Clone, Copy)]
pub struct Version<'a> {
    pub document: &'a Document,
    pub sites: &'a Sites,
    pub monitoring: Option<&'a SitedDeclaration>,
}

/// Lints a version of a document with a configuration, placing each finding at the sites the tree
/// gives. Disabled rules report nothing; suppressed findings are dropped (AC-675); the findings
/// come back in report order (RQ-104).
#[must_use]
pub fn lint(version: Version<'_>, config: &LintConfig) -> Vec<Finding> {
    let context = Context::new(version.document);
    let mut raw = Vec::new();
    rules::check(&context, version.monitoring, config, &mut raw);
    let mut findings: Vec<Finding> = raw
        .into_iter()
        .filter(|finding| config.enabled(finding.rule))
        .filter(|finding| !config.suppresses(finding.rule, &finding.keys))
        .map(|raw| Finding {
            rule: raw.rule,
            severity: config.severity(raw.rule),
            site: raw.site,
            subjects: raw
                .keys
                .iter()
                .map(|key| Subject {
                    key: *key,
                    site: version.sites.get(*key).cloned(),
                })
                .collect(),
            term: raw.term,
            body_line: raw.body_line,
            message: raw.message,
        })
        .collect();
    findings.sort_by(Finding::order);
    findings
}
