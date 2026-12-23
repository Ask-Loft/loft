//! The Markdown of Yard Log's blocks as the page shows it: rendered to HTML here, by `loft`, so
//! that the page never renders Markdown itself. comrak renders it, a port of cmark-gfm, so that a
//! bare address in a block's Markdown is linked where GitHub links it. Any HTML the Markdown holds
//! is shown as text, so that no element a block names is made in the page, and `links` decides
//! which links stay. A fenced code block marked `mermaid` stays a code block of that language,
//! which the page draws as a diagram. The names of the nodes a `loft` view reports are rendered
//! the same way, each on one line, with no bare address linked.

mod links;

use comrak::{Arena, Options};
use serde_json::Value;

/// The Markdown fields of a stage's or a block's body and of a run, each with the field its HTML is
/// given in:
/// a note's, an approval's and a plan's Markdown, a question's context, a stage's goal, a
/// decision's consequence, a task's detail, a `loft` block's note, an aim, a thing an intent or an
/// answer names and its reason, and the summary of a check's run.
const FIELDS: [(&str, &str); 10] = [
    ("markdown", "html"),
    ("context", "contextHtml"),
    ("goal", "goalHtml"),
    ("consequence", "consequenceHtml"),
    ("detail", "detailHtml"),
    ("note", "noteHtml"),
    ("aim", "aimHtml"),
    ("what", "whatHtml"),
    ("because", "becauseHtml"),
    ("summary", "summaryHtml"),
];

fn options(autolink: bool) -> Options<'static> {
    let mut options = Options::default();
    options.extension.autolink = autolink;
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    // An id for each heading, so that a link within the page can reach it; prefixed as GitHub
    // prefixes it, so that it never takes an id of the page itself.
    options.extension.header_id_prefix = Some("user-content-".to_owned());
    // Shown as text rather than dropped, so a reader sees what the Markdown holds.
    options.render.escape = true;
    options
}

fn render(markdown: &str, autolink: bool) -> String {
    let options = options(autolink);
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, markdown, &options);
    links::keep_safe(root);
    let mut html = String::new();
    comrak::format_html(root, &options, &mut html).expect("writing to a String never fails");
    html
}

/// `markdown` as HTML.
pub fn to_html(markdown: &str) -> String {
    render(markdown, true)
}

/// `markdown` as HTML for one line, such as a node's name: the inside of the one paragraph it
/// makes, or none where it makes anything else.
pub fn to_inline_html(markdown: &str) -> Option<String> {
    let html = render(markdown, false);
    let inner = html.strip_prefix("<p>")?.strip_suffix("</p>\n")?;
    (!inner.contains("</p>")).then(|| inner.to_owned())
}

/// Gives each Markdown field of every version of every block and stage in a read document, and of
/// every run of a check, its HTML beside it, and the name of each spec node its Assembly gives.
pub fn render_document(document: &mut Value) {
    if let Some(nodes) = document.pointer_mut("/yardLog/assembly/nodes") {
        render_names(nodes);
    }
    let Some(stages) = document.get_mut("stages").and_then(Value::as_array_mut) else {
        return;
    };
    for stage in stages {
        render_record(stage);
        if let Some(blocks) = stage.get_mut("blocks").and_then(Value::as_array_mut) {
            blocks.iter_mut().for_each(render_record);
        }
        if let Some(runs) = stage.get_mut("runs").and_then(Value::as_array_mut) {
            runs.iter_mut().for_each(render_fields);
        }
    }
}

/// Renders the bodies of a record's current version and of each of its versions.
fn render_record(record: &mut Value) {
    if let Some(body) = record.pointer_mut("/version/body") {
        render_body(body);
    }
    if let Some(versions) = record.get_mut("versions").and_then(Value::as_array_mut) {
        for version in versions {
            if let Some(body) = version.get_mut("body") {
                render_body(body);
            }
        }
    }
}

/// The lists of a body whose items hold Markdown fields: a question's options, the parts of an
/// intent and those of a spec diff's answer.
const LISTS: [&str; 6] = ["options", "aims", "keeps", "leavesOut", "answers", "open"];

/// Renders each Markdown field of a body, those of the items of its lists and the names of a
/// `loft` report.
fn render_body(body: &mut Value) {
    render_fields(body);
    let Some(fields) = body.as_object_mut() else {
        return;
    };
    for list in LISTS {
        if let Some(items) = fields.get_mut(list).and_then(Value::as_array_mut) {
            items.iter_mut().for_each(render_fields);
        }
    }
    if let Some(report) = fields.get_mut("report") {
        render_names(report);
    }
}

/// Gives each Markdown field of `value` its HTML beside it.
fn render_fields(value: &mut Value) {
    let Some(fields) = value.as_object_mut() else {
        return;
    };
    for (markdown, html) in FIELDS {
        if let Some(text) = fields.get(markdown).and_then(Value::as_str) {
            let rendered = to_html(text);
            fields.insert(html.to_owned(), Value::String(rendered));
        }
    }
}

/// The one-line fields of a `loft` report, each with the field its HTML is given in: a node's
/// name and the slots of a Requirement's statement.
const LINES: [(&str, &str); 4] = [
    ("name", "nameHtml"),
    ("condition", "conditionHtml"),
    ("system", "systemHtml"),
    ("shall", "shallHtml"),
];

/// Gives each node a `loft` report names, at any depth, the HTML of its name beside it, and each
/// statement the HTML of its slots, where each is one line of Markdown.
fn render_names(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (line, html) in LINES {
                let rendered = fields
                    .get(line)
                    .and_then(Value::as_str)
                    .and_then(to_inline_html);
                if let Some(rendered) = rendered {
                    fields.insert(html.to_owned(), Value::String(rendered));
                }
            }
            fields.values_mut().for_each(render_names);
        }
        Value::Array(items) => items.iter_mut().for_each(render_names),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_is_rendered_to_html() {
        assert_eq!(
            to_html("**two** kinds"),
            "<p><strong>two</strong> kinds</p>\n"
        );
    }

    #[test]
    fn html_a_block_holds_is_shown_as_text() {
        let html = to_html("<script>alert(1)</script>\n\nand <b>bold</b> inline");
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("<b>"), "{html}");
        assert!(html.contains("&lt;script&gt;"), "{html}");
        assert!(html.contains("&lt;b&gt;bold&lt;/b&gt;"), "{html}");
    }

    #[test]
    fn a_link_to_a_script_keeps_only_its_text() {
        let html = to_html("[click](javascript:alert(1)) and [site](https://example.com)");
        assert!(!html.contains("javascript"), "{html}");
        assert!(html.contains("click"), "{html}");
        assert!(
            html.contains("<a href=\"https://example.com\">site</a>"),
            "{html}"
        );
    }

    #[test]
    fn an_image_is_shown_as_a_link_to_it() {
        let html = to_html("![a shelf](https://example.com/shelf.png)");
        assert!(!html.contains("<img"), "{html}");
        assert!(html.contains("<a href=\"https://example.com/shelf.png\">a shelf</a>"));
    }

    #[test]
    fn a_code_span_in_a_name_is_rendered_as_code() {
        assert_eq!(
            to_inline_html("Written to `<ours>`.").as_deref(),
            Some("Written to <code>&lt;ours&gt;</code>.")
        );
    }

    #[test]
    fn html_a_name_holds_is_shown_as_text() {
        let html = to_inline_html("A <b>bold</b> name").unwrap_or_default();
        assert!(!html.contains("<b>"), "{html}");
        assert!(html.contains("&lt;b&gt;bold&lt;/b&gt;"), "{html}");
    }

    #[test]
    fn the_summary_of_a_run_is_given_as_html_beside_its_text() {
        let mut document = serde_json::json!({"stages": [{"runs": [
            {"check": "cargo test", "summary": "One test failed: `a_shelf_holds`."},
            {"check": "cargo test"}
        ]}]});
        render_document(&mut document);
        let runs = &document["stages"][0]["runs"];
        assert_eq!(runs[0]["summary"], "One test failed: `a_shelf_holds`.");
        assert_eq!(
            runs[0]["summaryHtml"],
            "<p>One test failed: <code>a_shelf_holds</code>.</p>\n"
        );
        assert!(runs[1].get("summaryHtml").is_none());
    }

    #[test]
    fn a_bare_address_in_every_markdown_field_is_drawn_as_a_link() {
        let mut document = serde_json::json!({"stages": [{
            "version": {"body": {"title": "Model", "goal": "Per https://example.com/goal"}},
            "blocks": [
                {"version": {"body": {"title": "Ship", "consequence": "See https://example.com/consequence"}}},
                {"version": {"body": {"title": "Fix", "detail": "See https://example.com/detail", "state": "done"}}},
                {"version": {"body": {"prompt": "Which?", "context": "See https://example.com/context",
                    "options": [{"label": "Top", "detail": "See https://example.com/option"}]}}},
                {"kind": "loft", "version": {"body": {"view": "trace", "note": "See https://example.com/note"}}},
                {"version": {"body": {"title": "Ship it?", "markdown": "See https://example.com/approval"}}},
                {"version": {"body": {"title": "The plan", "markdown": "See https://example.com/plan"}}}
            ]
        }]});
        render_document(&mut document);
        let stage = &document["stages"][0];
        let body = |index: usize| &stage["blocks"][index]["version"]["body"];
        let fields = [
            (&stage["version"]["body"]["goalHtml"], "goal"),
            (&body(0)["consequenceHtml"], "consequence"),
            (&body(1)["detailHtml"], "detail"),
            (&body(2)["contextHtml"], "context"),
            (&body(2)["options"][0]["detailHtml"], "option"),
            (&body(3)["noteHtml"], "note"),
            (&body(4)["html"], "approval"),
            (&body(5)["html"], "plan"),
        ];
        for (html, field) in fields {
            let html = html.as_str().unwrap_or_default();
            let address = format!("https://example.com/{field}");
            let expected = format!("<a href=\"{address}\">{address}</a>");
            assert!(html.contains(&expected), "{field}: {html}");
        }
    }

    #[test]
    fn a_bare_address_in_a_name_stays_text() {
        assert_eq!(
            to_inline_html("See https://example.com/x").as_deref(),
            Some("See https://example.com/x")
        );
    }

    #[test]
    fn a_name_of_more_than_one_line_is_left_as_its_text() {
        assert_eq!(to_inline_html("- one\n- two"), None);
        assert_eq!(to_inline_html("One.\n\nTwo."), None);
        assert_eq!(to_inline_html("# A heading"), None);
    }

    #[test]
    fn each_name_in_a_loft_report_gets_its_html() {
        let mut document = serde_json::json!({"stages": [{"blocks": [{"version": {"body": {
            "kind": "loft",
            "report": {"features": [{"name": "`loft merge-driver`",
                "criteria": [{"name": "It exits `0`."}, {"name": "- one\n- two"}]}]}
        }}}]}]});
        render_document(&mut document);
        let feature =
            &document["stages"][0]["blocks"][0]["version"]["body"]["report"]["features"][0];
        assert_eq!(feature["nameHtml"], "<code>loft merge-driver</code>");
        assert_eq!(
            feature["criteria"][0]["nameHtml"],
            "It exits <code>0</code>."
        );
        assert!(feature["criteria"][1].get("nameHtml").is_none());
        assert_eq!(feature["name"], "`loft merge-driver`");
    }

    #[test]
    fn the_name_of_each_spec_node_an_assembly_gives_gets_its_html() {
        let mut document = serde_json::json!({"stages": [], "yardLog": {"assembly": {
            "nodes": [{"key": "k1", "kind": "criterion", "name": "It exits `0`."}]
        }}});
        render_document(&mut document);
        let node = &document["yardLog"]["assembly"]["nodes"][0];
        assert_eq!(node["nameHtml"], "It exits <code>0</code>.");
        assert_eq!(node["name"], "It exits `0`.");
    }

    #[test]
    fn each_point_of_an_intent_and_each_reason_gets_its_html() {
        let mut document = serde_json::json!({"stages": [{"blocks": [{"version": {"body": {
            "aims": [{"number": 1, "aim": "A `shelf`.", "because": "Books *fall*."}],
            "keeps": [{"number": 2, "what": "The `floor`."}],
            "open": [{"what": "The paint.", "because": "The room decides."}]
        }}}]}]});
        render_document(&mut document);
        let body = &document["stages"][0]["blocks"][0]["version"]["body"];
        assert_eq!(body["aims"][0]["aimHtml"], "<p>A <code>shelf</code>.</p>\n");
        assert_eq!(
            body["aims"][0]["becauseHtml"],
            "<p>Books <em>fall</em>.</p>\n"
        );
        assert_eq!(
            body["keeps"][0]["whatHtml"],
            "<p>The <code>floor</code>.</p>\n"
        );
        assert_eq!(body["open"][0]["becauseHtml"], "<p>The room decides.</p>\n");
    }

    #[test]
    fn each_slot_of_a_statement_is_rendered_as_a_name_is() {
        let mut document = serde_json::json!({"stages": [{"blocks": [{"version": {"body": {
            "report": {"features": [{"requirements": [{"statement": {"form": "event_driven",
                "condition": "`loft yard write` runs", "system": "the `loft` command",
                "shall": "write `<ours>`."}}]}]}
        }}}]}]});
        render_document(&mut document);
        let statement = &document["stages"][0]["blocks"][0]["version"]["body"]["report"]["features"]
            [0]["requirements"][0]["statement"];
        assert_eq!(
            statement["conditionHtml"],
            "<code>loft yard write</code> runs"
        );
        assert_eq!(statement["systemHtml"], "the <code>loft</code> command");
        assert_eq!(statement["shallHtml"], "write <code>&lt;ours&gt;</code>.");
        assert_eq!(statement["form"], "event_driven");
        assert!(statement.get("formHtml").is_none());
    }

    #[test]
    fn every_markdown_field_of_a_stage_and_its_blocks_gets_its_html() {
        let mut document = serde_json::json!({"stages": [{
            "version": {"body": {"title": "Model", "goal": "The *store* reads"}},
            "blocks": [
                {"version": {"body": {"title": "Ship", "consequence": "Ships `b84b656`"}}},
                {"version": {"body": {"title": "Fix", "detail": "Also `5ddbbfe`", "state": "done"}}},
                {"version": {"body": {"view": "trace", "note": "Shows *what changed*"}}},
                {"version": {"body": {"prompt": "Which?", "options": [
                    {"label": "Top", "detail": "The **top** shelf"},
                    {"label": "Bottom"}
                ]}}}
            ]
        }]});
        render_document(&mut document);
        let stage = &document["stages"][0];
        let body = |index: usize| &stage["blocks"][index]["version"]["body"];
        assert_eq!(
            stage["version"]["body"]["goalHtml"],
            "<p>The <em>store</em> reads</p>\n"
        );
        assert_eq!(
            body(0)["consequenceHtml"],
            "<p>Ships <code>b84b656</code></p>\n"
        );
        assert_eq!(body(1)["detailHtml"], "<p>Also <code>5ddbbfe</code></p>\n");
        assert_eq!(body(2)["noteHtml"], "<p>Shows <em>what changed</em></p>\n");
        assert_eq!(
            body(3)["options"][0]["detailHtml"],
            "<p>The <strong>top</strong> shelf</p>\n"
        );
        assert!(body(3)["options"][1].get("detailHtml").is_none());
        assert_eq!(body(1)["detail"], "Also `5ddbbfe`");
    }

    #[test]
    fn html_in_a_task_s_detail_is_shown_as_text() {
        let mut document = serde_json::json!({"stages": [{"blocks": [
            {"version": {"body": {"title": "Fix", "detail": "a <b>bold</b> step", "state": "done"}}}
        ]}]});
        render_document(&mut document);
        let html = document["stages"][0]["blocks"][0]["version"]["body"]["detailHtml"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert!(!html.contains("<b>"), "{html}");
        assert!(html.contains("&lt;b&gt;bold&lt;/b&gt;"), "{html}");
    }

    #[test]
    fn a_heading_is_given_the_id_a_link_within_the_page_names_it_by() {
        let html = to_html("## Notes\n\nSee [the notes](#notes).");
        assert!(
            html.contains("<h2 id=\"user-content-notes\">Notes"),
            "{html}"
        );
        assert!(html.contains("<a href=\"#notes\">the notes</a>"), "{html}");
    }

    #[test]
    fn a_mermaid_block_stays_a_code_block_of_its_language() {
        let html = to_html("```mermaid\ngraph LR; A-->B\n```\n");
        assert!(html.contains("<code class=\"language-mermaid\">"), "{html}");
    }
}
