//! `NOTICE` (the Feature "Releases"), as it gives each third-party work that the binary embeds
//! for the Yard page. Those works are the files of the page's `vendor/` folder other than its
//! README and the licenses, each named by its file name up to the first `.` or `-`, with its
//! license beside it as `<name>.LICENSE`.

use std::collections::BTreeSet;
use std::fs;

use crate::common::workflow::read;
use crate::common::workspace;

const VENDOR: &str = "crates/loft-cli/yard-page/vendor";

/// Each work of [`VENDOR`] by its name, with the release and the copyright that `NOTICE` names
/// it by, as the README beside the works records them.
const NAMED: [(&str, &str, &str); 3] = [
    (
        "elk",
        "elkjs 0.12.1",
        "Copyright (c) 2017, 2021 Kiel University and others",
    ),
    (
        "inter",
        "font version v20",
        "Copyright 2016 The Inter Project Authors",
    ),
    (
        "mermaid",
        "Mermaid 11.17.2",
        "Copyright (c) 2014 - 2022 Knut Sveidqvist",
    ),
];

/// The names of the works of [`VENDOR`].
fn works() -> BTreeSet<String> {
    let mut works = BTreeSet::new();
    for entry in fs::read_dir(workspace().join(VENDOR)).unwrap() {
        let file = entry.unwrap().file_name().into_string().unwrap();
        if file != "README.md" && !file.ends_with(".LICENSE") {
            works.insert(file.split(['.', '-']).next().unwrap().to_owned());
        }
    }
    works
}

/// `text` with each run of whitespace made one space, so that a phrase is found however its
/// lines wrap.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_notices_hold_the_whole_license_of_every_work_the_page_vendors() {
    let works = works();
    assert!(!works.is_empty());
    let notice = read("NOTICE");
    for work in &works {
        let path = workspace().join(VENDOR).join(format!("{work}.LICENSE"));
        let license = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{work} has no license beside it: {error}"));
        assert!(
            notice.contains(license.trim_end()),
            "NOTICE does not hold the whole license of {work}"
        );
    }
}

#[test]
fn the_notices_name_every_work_the_page_vendors_with_its_release_and_copyright() {
    let named: BTreeSet<String> = NAMED.iter().map(|(work, ..)| (*work).to_owned()).collect();
    assert_eq!(works(), named, "each vendored work needs its release here");
    let readme = flat(&read(format!("{VENDOR}/README.md")));
    let notice = flat(&read("NOTICE"));
    for (work, release, copyright) in NAMED {
        for text in [release, copyright] {
            assert!(readme.contains(text), "the README does not record {text}");
            assert!(
                notice.contains(text),
                "NOTICE does not name {work} by {text}"
            );
        }
    }
}

#[test]
fn the_notices_say_where_to_get_elk_s_source_under_its_license() {
    let readme = read(format!("{VENDOR}/README.md"));
    let version = readme
        .split("elkjs ")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .unwrap();
    let notice = read("NOTICE");
    let license = read(format!("{VENDOR}/elk.LICENSE"));
    let start = notice.find("elkjs").expect("NOTICE names elkjs");
    let length = notice[start..]
        .find(license.trim_end())
        .expect("NOTICE holds the license of elkjs after naming it");
    let entry = flat(&notice[start..start + length]);
    for text in [
        "source code is available under the Eclipse Public License 2.0".to_owned(),
        format!("https://github.com/kieler/elkjs/tree/{version}"),
        "https://github.com/eclipse-elk/elk".to_owned(),
    ] {
        assert!(entry.contains(&text), "NOTICE does not say {text}: {entry}");
    }
}
