//! The page's files, built into `loft` from `crates/loft-cli/yard-page/` and served as they are
//! kept there: the page is browser-native, with no build step, so the files `loft` was built with
//! are the files the browser runs. Each file is listed once here, by the path the page server
//! serves it at. A file kept compressed is served as it is kept, its encoding named.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

/// One file of the page.
pub struct Asset {
    /// The path the page server serves it at, without its leading `/`.
    pub path: &'static str,
    /// Its media type.
    pub kind: &'static str,
    /// The content coding `body` is kept in, if it is kept compressed.
    pub encoding: Option<&'static str>,
    pub body: &'static [u8],
}

/// The file the page server serves at `/`.
pub const INDEX: &str = "index.html";

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const TEXT: &str = "text/plain; charset=utf-8";
const FONT: &str = "font/woff2";

/// The page's file at `path` under `yard-page/`, of the media type `kind`; or, with `gzip`, the
/// file kept as `path.gz` and served at `path`.
macro_rules! asset {
    ($path:literal, $kind:expr) => {
        Asset {
            path: $path,
            kind: $kind,
            encoding: None,
            body: include_bytes!(concat!("../../../yard-page/", $path)),
        }
    };
    ($path:literal, $kind:expr, gzip) => {
        Asset {
            path: $path,
            kind: $kind,
            encoding: Some("gzip"),
            body: include_bytes!(concat!("../../../yard-page/", $path, ".gz")),
        }
    };
}

/// Every file of the page. A `const` can duplicate the embedded files at each use.
pub static ASSETS: &[Asset] = &[
    asset!("index.html", HTML),
    asset!("yard.css", CSS),
    asset!("app.js", JS),
    asset!("leads.js", JS),
    asset!("dom.js", JS),
    asset!("drawing/icons.js", JS),
    asset!("drawing/kept.js", JS),
    asset!("drawing/repaint.js", JS),
    asset!("drawing/strip.js", JS),
    asset!("drawing/time.js", JS),
    asset!("drawing/total.js", JS),
    asset!("route.js", JS),
    asset!("format.js", JS),
    asset!("agents.js", JS),
    asset!("delegates.js", JS),
    asset!("prefs.js", JS),
    asset!("activity/blocks.js", JS),
    asset!("activity/consult-line.js", JS),
    asset!("activity/consultation.js", JS),
    asset!("activity/consulted.js", JS),
    asset!("activity/decision-bar.js", JS),
    asset!("activity/gantt.js", JS),
    asset!("activity/lanes.js", JS),
    asset!("activity/log.js", JS),
    asset!("activity/timeline.js", JS),
    asset!("activity/token-counts.js", JS),
    asset!("activity/tokens.js", JS),
    asset!("activity/until.js", JS),
    asset!("activity/waiting.js", JS),
    asset!("activity/yard-log.js", JS),
    asset!("answers/answering.js", JS),
    asset!("answers/answers.js", JS),
    asset!("answers/api.js", JS),
    asset!("answers/comment.js", JS),
    asset!("answers/inherited.js", JS),
    asset!("answers/question-card.js", JS),
    asset!("answers/question-form.js", JS),
    asset!("assembly/assembly.js", JS),
    asset!("assembly/build/answered.js", JS),
    asset!("assembly/build/bar.js", JS),
    asset!("assembly/build/build.js", JS),
    asset!("assembly/build/change.js", JS),
    asset!("assembly/build/criteria.js", JS),
    asset!("assembly/build/groups.js", JS),
    asset!("assembly/build/impact.js", JS),
    asset!("assembly/build/measure.js", JS),
    asset!("assembly/build/opening.js", JS),
    asset!("assembly/build/points.js", JS),
    asset!("assembly/build/steps.js", JS),
    asset!("assembly/build/touched.js", JS),
    asset!("assembly/column.js", JS),
    asset!("assembly/costs.js", JS),
    asset!("assembly/cycle.js", JS),
    asset!("assembly/documents.js", JS),
    asset!("assembly/graph/draw.js", JS),
    asset!("assembly/graph/graph.js", JS),
    asset!("assembly/graph/key.js", JS),
    asset!("assembly/graph/layout.js", JS),
    asset!("assembly/graph/model.js", JS),
    asset!("assembly/graph/replay.js", JS),
    asset!("assembly/graph/scene.js", JS),
    asset!("assembly/graph/subagents.js", JS),
    asset!("assembly/graph/text.js", JS),
    asset!("assembly/graph/tips.js", JS),
    asset!("assembly/head/controls.js", JS),
    asset!("assembly/head/figures.js", JS),
    asset!("assembly/head/head.js", JS),
    asset!("assembly/head/measures.js", JS),
    asset!("assembly/checks.js", JS),
    asset!("assembly/line.js", JS),
    asset!("assembly/marks.js", JS),
    asset!("assembly/qa/proof.js", JS),
    asset!("assembly/qa/qa.js", JS),
    asset!("assembly/record.js", JS),
    asset!("assembly/records.js", JS),
    asset!("assembly/ship.js", JS),
    asset!("assembly/split.js", JS),
    asset!("diagrams/diagrams.js", JS),
    asset!("diagrams/emphasis.js", JS),
    asset!("diagrams/flowchart-svg.js", JS),
    asset!("diagrams/flowchart.js", JS),
    asset!("diagrams/layout.js", JS),
    asset!("diagrams/scale.js", JS),
    asset!("diagrams/spec-diagram.js", JS),
    asset!("diagrams/spec-graph.js", JS),
    asset!("diagrams/spec-svg.js", JS),
    asset!("diagrams/zoom.js", JS),
    asset!("loft/decision.js", JS),
    asset!("loft/findings.js", JS),
    asset!("loft/index.js", JS),
    asset!("loft/publish.js", JS),
    asset!("loft/spec-change.js", JS),
    asset!("loft/trace-list.js", JS),
    asset!("loft/trace.js", JS),
    asset!("loft/words.js", JS),
    asset!("shell/change.js", JS),
    asset!("shell/dock.js", JS),
    asset!("shell/latest.js", JS),
    asset!("shell/listing.js", JS),
    asset!("shell/modal.js", JS),
    asset!("shell/repositories.js", JS),
    asset!("shell/separator.js", JS),
    asset!("shell/side-width.js", JS),
    asset!("shell/trees.js", JS),
    // Mermaid, which draws the page's diagrams, as its release ships it, kept compressed, with its
    // license; `vendor/README.md` names the release.
    asset!("vendor/mermaid.min.js", JS, gzip),
    asset!("vendor/mermaid.LICENSE", TEXT),
    // ELK, which lays the page's flowcharts out, as its release ships it, kept compressed, with
    // its license; `vendor/README.md` names the release.
    asset!("vendor/elk.bundled.js", JS, gzip),
    asset!("vendor/elk.LICENSE", TEXT),
    // Inter, the Loft website's typeface, in its variable Latin cut, with its license.
    asset!("vendor/inter-latin.woff2", FONT),
    asset!("vendor/inter.LICENSE", TEXT),
];

impl Asset {
    /// The file's entity tag: a digest of the bytes it is built from, worked out once.
    pub fn tag(&self) -> &'static str {
        static TAGS: OnceLock<Vec<String>> = OnceLock::new();
        let tags = TAGS.get_or_init(|| {
            ASSETS
                .iter()
                .map(|asset| {
                    let mut hasher = DefaultHasher::new();
                    asset.body.hash(&mut hasher);
                    format!("\"{:016x}\"", hasher.finish())
                })
                .collect()
        });
        let at = ASSETS
            .iter()
            .position(|asset| asset.path == self.path)
            .expect("an asset is one of the page's files");
        &tags[at]
    }
}

/// A digest of every file of the page, worked out once: the same for every build of `loft` that
/// holds the same files at the same paths, whatever its version.
pub fn digest() -> &'static str {
    static DIGEST: OnceLock<String> = OnceLock::new();
    DIGEST.get_or_init(|| {
        let mut hasher = DefaultHasher::new();
        for asset in ASSETS {
            (asset.path, asset.tag()).hash(&mut hasher);
        }
        format!("{:016x}", hasher.finish())
    })
}

/// The file of the page served at `path`, `/` naming the page itself.
pub fn find(path: &str) -> Option<&'static Asset> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { INDEX } else { path };
    ASSETS.iter().find(|asset| asset.path == path)
}
