//! `NOTICE` (the Feature "Releases"), as it gives each third-party work that the binary embeds
//! for the Yard page. Those works are the files of the page's `vendor/` folder other than its
//! README and the licenses, each named by its file name up to the first `.` or `-`, with its
//! license beside it as `<name>.LICENSE`.

use std::collections::BTreeSet;

use crate::common::skill::disclosure::{names, single_spaced};
use crate::common::workflow::read;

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
    names(VENDOR)
        .into_iter()
        .filter(|file| file != "README.md" && !file.ends_with(".LICENSE"))
        .map(|file| file.split(['.', '-']).next().unwrap().to_owned())
        .collect()
}

#[test]
fn the_notices_hold_the_whole_license_of_every_work_the_page_vendors() {
    let works = works();
    assert!(!works.is_empty());
    let notice = read("NOTICE");
    for work in &works {
        let license = read(format!("{VENDOR}/{work}.LICENSE"));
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
    let readme = single_spaced(&read(format!("{VENDOR}/README.md")));
    let notice = single_spaced(&read("NOTICE"));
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

/// The tag of the Eclipse Layout Kernel that elkjs's release compiles, as elkjs's release notes
/// name it.
const ELK_KERNEL: &str = "v0.12.1";

#[test]
fn the_notices_say_where_to_get_elk_s_source_under_its_license() {
    let (_, release, _) = NAMED.iter().find(|(work, ..)| *work == "elk").unwrap();
    let version = release.strip_prefix("elkjs ").unwrap();
    let readme = single_spaced(&read(format!("{VENDOR}/README.md")));
    let notice = single_spaced(&read("NOTICE"));
    let statement = "source code is available under the Eclipse Public License 2.0";
    assert!(
        notice.contains(statement),
        "NOTICE does not say {statement}"
    );
    for source in [
        format!("https://github.com/kieler/elkjs/tree/{version}"),
        format!("https://github.com/eclipse-elk/elk/tree/{ELK_KERNEL}"),
    ] {
        assert!(
            readme.contains(&source),
            "the README does not name {source}"
        );
        assert!(notice.contains(&source), "NOTICE does not name {source}");
    }
}
