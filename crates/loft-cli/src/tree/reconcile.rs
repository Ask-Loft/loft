//! `loft reconcile` (the `loft reconcile` Feature): `loft.trace.yaml` compared with the tree and
//! with the files that hold the tests, each reconciliation finding one line with an exit code a
//! CI job can gate on, and the links a reviewer has checked accepted. Each test file is parsed by
//! the test locator. It writes only the trace file, and only when it accepts a link; a node that
//! cannot be accepted writes nothing.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use loftspec::base::yaml::Location;
use loftspec::canonical::Digest;
use loftspec::codec::{self, Site, Sites, site_fields};
use loftspec::identity::{Key, Label};
use loftspec::ids::ElementId;
use loftspec::inspect::check::hashed;
use loftspec::inspect::lint::Severity;
use loftspec::inspect::trace::{
    self, Evidence, Found, Reconciled, TRACE, TestFiles, Trace, TraceFinding, TraceRule, accept,
    accept_stale, reconcile,
};
use loftspec::model::copy::{Foreign, labeled};
use loftspec::model::document::Document;
use loftspec::model::hash::DocumentHashes;
use loftspec_store::FileStore;
use serde_json::{Map, Value, json};

use super::locate::parsed;
use super::opened::Opened;
use crate::finish::Finished;
use crate::json;
use crate::out::outln;
use crate::stop::Stop;

/// The schema `--format json` writes to, by name and version.
const SCHEMA: &str = "loft-reconcile/3";

const FAILED: &str = "failed";

/// What the command was asked to do beyond reporting.
pub struct Options<'a> {
    pub fail_on: Option<Severity>,
    /// The nodes whose links to accept, each by its key or label.
    pub accept: &'a [String],
    /// Whether to accept every unreviewed or stale link that can be accepted.
    pub accept_stale: bool,
}

/// The tree and the trace file, read: what `loft reconcile` reconciles.
pub struct Read<'a> {
    store: &'a FileStore,
    document: &'a Document,
    sites: &'a Sites,
    hashes: DocumentHashes,
    trace: Trace,
}

pub fn run(root: &Path, options: &Options<'_>, as_json: bool) -> Finished {
    let (opened, document, sites) = match sited(root) {
        Ok(read) => read,
        Err(stop) => return stop.exit(SCHEMA, as_json),
    };
    let mut read = match Read::of(&opened.store, &document, &sites) {
        Ok(read) => read,
        Err(stop) => return stop.exit(SCHEMA, as_json),
    };
    let files = read.parsed_files();
    let Accepted {
        keys: accepted,
        recorded,
    } = match read.accept(options, &files) {
        Ok(accepted) => accepted,
        Err(stop) => return stop.exit(SCHEMA, as_json),
    };
    let reconciled = read.reconciled_with(&files);
    let outcome = outcome(options.fail_on, &reconciled);
    if as_json {
        json::print(&read.report().document(
            tests(&read.trace, &reconciled, false),
            &reconciled,
            &accepted,
            recorded,
            outcome,
        ));
    } else {
        read.report().print(&reconciled, &accepted, recorded);
    }
    if outcome == FAILED {
        Finished::failure(outcome)
    } else {
        Finished::success(outcome)
    }
}

/// The tree under `root`, opened and read with the site of each element.
fn sited(root: &Path) -> Result<(Opened, Document, Sites), Stop> {
    let opened = Opened::open(root)?;
    let (document, sites) = codec::read_sited(&opened.files)?;
    Ok((opened, document, sites))
}

/// `failed` where, under `fail_on`, a finding is as severe; `passed` otherwise.
pub fn outcome(fail_on: Option<Severity>, reconciled: &Reconciled) -> &'static str {
    let severities = reconciled.findings.iter().map(TraceFinding::severity);
    if json::fails_on(fail_on, severities) {
        FAILED
    } else {
        "passed"
    }
}

impl<'a> Read<'a> {
    /// The tree `document` and `sites` hold, read from `store`, with its hashes and trace file.
    ///
    /// # Errors
    ///
    /// The tree does not hash, or the trace file cannot be read or does not read.
    pub fn of(
        store: &'a FileStore,
        document: &'a Document,
        sites: &'a Sites,
    ) -> Result<Self, Stop> {
        let hashes = hashed(document, sites).map_err(|errors| Stop::invalid(&errors))?;
        let trace = trace::read(store.trace()?.as_deref())?;
        Ok(Self {
            store,
            document,
            sites,
            hashes,
            trace,
        })
    }

    /// The reason each node linked `unverified` gives, by its key.
    pub fn unverified(&self) -> BTreeMap<Key, String> {
        self.trace
            .links
            .iter()
            .filter_map(|link| match &link.evidence {
                Evidence::Unverified(reason) => Some((link.node, reason.clone())),
                Evidence::Tests(_) => None,
            })
            .collect()
    }

    /// The trace file reconciled with the tree and the files that hold the tests.
    pub fn reconciled(&self) -> Reconciled {
        self.reconciled_with(&self.parsed_files())
    }

    fn parsed_files(&self) -> impl TestFiles + use<> {
        parsed(self.store.test_files(), &self.trace)
    }

    /// The trace file reconciled with the tree and the tests `files` hold.
    fn reconciled_with(&self, files: &impl TestFiles) -> Reconciled {
        reconcile(self.document, &self.hashes, &self.trace, files)
    }

    /// Reconcile data for a recorded trace view, including source markers omitted
    /// from the command's public JSON.
    pub fn for_view(&self, reconciled: &Reconciled, outcome: &str) -> Value {
        self.report().document(
            tests(&self.trace, reconciled, true),
            reconciled,
            &[],
            0,
            outcome,
        )
    }

    fn report(&self) -> Report<'_> {
        Report {
            document: self.document,
            sites: self.sites,
            foreign: Foreign::of(&self.document.copies),
        }
    }

    /// Accepts the links the options name, and writes the trace file when any is accepted or a
    /// body is recorded.
    fn accept(&mut self, options: &Options<'_>, files: &impl TestFiles) -> Result<Accepted, Stop> {
        let before = self.trace.clone();
        let keys = if options.accept_stale {
            accept_stale(&mut self.trace, self.document, &self.hashes, files)
        } else if options.accept.is_empty() {
            Vec::new()
        } else {
            self.accept_named(options.accept, files)?
        };
        let recorded = recorded(&before, &self.trace);
        if !keys.is_empty() || recorded > 0 {
            let text = trace::write(&self.trace, self.document);
            self.store.write_trace(text)?;
        }
        Ok(Accepted { keys, recorded })
    }

    /// Accepts the links of the nodes `names` gives, each by its key or its label; any name
    /// that names no node, or whose link cannot be accepted, stops the command with every
    /// refusal in the order of the names. The trace file is then not written, so links accepted
    /// here stay unwritten.
    fn accept_named(&mut self, names: &[String], files: &impl TestFiles) -> Result<Vec<Key>, Stop> {
        let resolved: Vec<(&String, Result<Key, &str>)> = names
            .iter()
            .map(|name| (name, resolve(self.document, name)))
            .collect();
        let keys: Vec<Key> = resolved.iter().filter_map(|(_, key)| key.ok()).collect();
        let refusals = accept(&mut self.trace, &keys, self.document, &self.hashes, files)
            .err()
            .unwrap_or_default();
        let messages: Vec<String> = resolved
            .iter()
            .filter_map(|(name, key)| {
                let why = match key {
                    Err(why) => (*why).to_owned(),
                    Ok(key) => refusals
                        .iter()
                        .find(|refusal| refusal.key() == *key)?
                        .to_string(),
                };
                Some(format!("cannot accept {name}: {why}"))
            })
            .collect();
        if messages.is_empty() {
            Ok(keys)
        } else {
            Err(Stop::all("accept", messages))
        }
    }
}

/// The nodes whose links were accepted, and the number of tests whose body was recorded.
struct Accepted {
    keys: Vec<Key>,
    recorded: usize,
}

/// The number of tests that had no `body` in `before` and have one in `after`, the same trace
/// with links accepted.
fn recorded(before: &Trace, after: &Trace) -> usize {
    let tests = |trace: &Trace| -> Vec<Option<Digest>> {
        trace
            .links
            .iter()
            .flat_map(|link| match &link.evidence {
                Evidence::Tests(tests) => tests.iter().map(|test| test.body).collect(),
                Evidence::Unverified(_) => Vec::new(),
            })
            .collect()
    };
    tests(before)
        .into_iter()
        .zip(tests(after))
        .filter(|(before, after)| before.is_none() && after.is_some())
        .count()
}

/// The key a name gives: the name itself when it is a key, which the reconciler then checks, the
/// node its label names, or, for `<handle>:<label>`, the node the copies under that handle bind
/// to the label.
fn resolve(document: &Document, name: &str) -> Result<Key, &'static str> {
    if let Ok(key) = Key::parse(name) {
        return Ok(key);
    }
    if let Some((handle, label)) = name.split_once(':') {
        let label = Label::parse(label).map_err(|_| "it is neither a key nor a label")?;
        return labeled(&document.copies, handle, label)
            .ok_or("no copy under the handle binds this label");
    }
    let label = Label::parse(name).map_err(|_| "it is neither a key nor a label")?;
    document
        .bindings
        .resolve(label)
        .map(ElementId::key)
        .ok_or("no node of the tree carries this label")
}

/// Where a finding is: its node's site, or, for a node the tree does not carry, its link's place
/// in the trace file.
enum Place<'a> {
    Node(&'a Site),
    Link(Option<Location>),
}

impl Place<'_> {
    fn fields(&self) -> Map<String, Value> {
        match self {
            Self::Node(site) => site.fields(),
            Self::Link(location) => site_fields(&TRACE, *location),
        }
    }
}

impl fmt::Display for Place<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Node(site) => site.fmt(formatter),
            Self::Link(Some(location)) => write!(formatter, "{TRACE}:{location}"),
            Self::Link(None) => formatter.write_str(TRACE),
        }
    }
}

/// What the report needs to name a node: its label and where it is written.
struct Report<'a> {
    document: &'a Document,
    sites: &'a Sites,
    /// The nodes of the document's copies, by key.
    foreign: Foreign<'a>,
}

impl Report<'_> {
    /// A node's label, or a node of a copy's as `<handle>:<label>`.
    fn label(&self, key: Key) -> Option<String> {
        if let Some(label) = self.document.bindings.label_of_key(key) {
            return Some(label.to_string());
        }
        let label = self.foreign.label(key)?;
        Some(format!("{}:{label}", self.foreign.copy(key)?.handle))
    }

    /// A node by its label, or its key while it has none.
    fn name(&self, key: Key) -> String {
        self.label(key).unwrap_or_else(|| key.to_string())
    }

    fn place(&self, finding: &TraceFinding) -> Place<'_> {
        match self.sites.get(finding.node) {
            Some(site) => Place::Node(site),
            None => Place::Link(finding.link.map(Location::At)),
        }
    }

    fn print(&self, reconciled: &Reconciled, accepted: &[Key], recorded: usize) {
        for key in accepted {
            outln!("accepted {}", self.name(*key));
        }
        if recorded > 0 {
            let tests = if recorded == 1 { "test" } else { "tests" };
            outln!("recorded the body of {recorded} {tests}");
        }
        for finding in &reconciled.findings {
            let label = self.label(finding.node).unwrap_or_else(|| "-".to_owned());
            outln!(
                "{}: {} {}: {label}: {}",
                self.place(finding),
                finding.severity(),
                finding.rule,
                finding.message
            );
        }
        outln!("{}", summary(reconciled));
    }

    fn document(
        &self,
        tests: Vec<Value>,
        reconciled: &Reconciled,
        accepted: &[Key],
        recorded: usize,
        outcome: &str,
    ) -> Value {
        let findings: Vec<Value> = reconciled
            .findings
            .iter()
            .map(|finding| {
                let mut fields = self.place(finding).fields();
                fields.insert("rule".to_owned(), json!(finding.rule.as_str()));
                fields.insert("severity".to_owned(), json!(finding.severity().as_str()));
                fields.insert("key".to_owned(), json!(finding.node.to_string()));
                fields.insert("label".to_owned(), json!(self.label(finding.node)));
                fields.insert("message".to_owned(), json!(finding.message));
                if let Some(test) = &finding.test {
                    fields.insert(
                        "test".to_owned(),
                        json!({ "file": test.file, "name": test.name }),
                    );
                }
                Value::Object(fields)
            })
            .collect();
        let accepted: Vec<String> = accepted.iter().map(ToString::to_string).collect();
        let mut fields = json!({
            "findings": findings,
            "inScope": reconciled.in_scope,
            "linked": reconciled.linked,
            "accepted": accepted,
            "recorded": recorded,
        });
        fields["tests"] = Value::Array(tests);
        json::result(SCHEMA, outcome, fields, Vec::new())
    }
}

/// Each test of each link, in the order of the trace file: its node, file and name, whether it
/// was located, and the first and last line of each of its locations.
fn tests(trace: &Trace, reconciled: &Reconciled, for_view: bool) -> Vec<Value> {
    let mut listed = Vec::new();
    for (link, found) in trace.links.iter().zip(&reconciled.found) {
        let Evidence::Tests(tests) = &link.evidence else {
            continue;
        };
        for (test, found) in tests.iter().zip(found) {
            listed.push(test_entry(link.node, test, found, for_view));
        }
    }
    listed
}

fn test_entry(key: Key, test: &trace::Test, found: &Found, for_view: bool) -> Value {
    let mut fields = json!({
        "key": key.to_string(),
        "file": test.file,
        "name": test.name,
        "located": matches!(found, Found::Located { .. }),
    });
    if let Found::Located { lines, .. } = found {
        if for_view && lines.iter().all(|location| location.on_demand) {
            fields["onDemand"] = json!(true);
        }
        let locations: Vec<Value> = lines
            .iter()
            .map(|lines| json!({ "firstLine": lines.first, "lastLine": lines.last }))
            .collect();
        fields["locations"] = Value::Array(locations);
    }
    fields
}

/// The counts: nodes in scope, how many a link names, and the findings of each rule.
fn summary(reconciled: &Reconciled) -> String {
    let counts: Vec<String> = TraceRule::ALL
        .iter()
        .map(|rule| {
            let count = reconciled
                .findings
                .iter()
                .filter(|finding| finding.rule == *rule)
                .count();
            format!("{rule} {count}")
        })
        .collect();
    format!(
        "{} of {} nodes in scope linked; {}",
        reconciled.linked,
        reconciled.in_scope,
        counts.join(", ")
    )
}
