//! `NOTICE` (the Feature "Releases"), as it gives each third-party work that the binary embeds
//! for the Yard page: the files of the page's `vendor/` folder, each with its license beside it.

use std::collections::BTreeSet;

use crate::common::skill::disclosure::{names, single_spaced};
use crate::common::workflow::read;

const VENDOR: &str = "crates/loft-cli/yard-page/vendor";

/// A third-party work of [`VENDOR`], as the README beside it records it.
struct Work {
    /// The file that `loft` embeds.
    file: &'static str,
    /// Its license, beside it.
    license: &'static str,
    /// The release that `NOTICE` names it by, ending in the version of its [`Work::tarball`].
    release: &'static str,
    /// The copyright that `NOTICE` names it by.
    copyright: &'static str,
    /// The npm package that the README takes the file from, beside the file's digest.
    tarball: &'static str,
}

const WORKS: [Work; 3] = [
    Work {
        file: "elk.bundled.js.gz",
        license: "elk.LICENSE",
        release: "elkjs 0.12.1",
        copyright: "Copyright (c) 2017, 2021 Kiel University and others",
        tarball: "elkjs-0.12.1.tgz",
    },
    Work {
        file: "inter-latin.woff2",
        license: "inter.LICENSE",
        release: "@fontsource-variable/inter 5.3.0",
        copyright: "Copyright 2016 The Inter Project Authors",
        tarball: "inter-5.3.0.tgz",
    },
    Work {
        file: "mermaid.min.js.gz",
        license: "mermaid.LICENSE",
        release: "Mermaid 11.17.2",
        copyright: "Copyright (c) 2014 - 2022 Knut Sveidqvist",
        tarball: "mermaid-11.17.2.tgz",
    },
];

/// [`WORKS`], once the files of [`VENDOR`] are found to be exactly theirs and the README, leaving
/// out the hidden files that a file manager leaves in a folder.
fn works() -> &'static [Work] {
    let found: BTreeSet<String> = names(VENDOR)
        .into_iter()
        .filter(|name| !name.starts_with('.'))
        .collect();
    let listed: BTreeSet<String> = WORKS
        .iter()
        .flat_map(|work| [work.file, work.license])
        .chain(["README.md"])
        .map(str::to_owned)
        .collect();
    assert_eq!(
        found, listed,
        "each vendored file is a work of WORKS or its license"
    );
    &WORKS
}

#[test]
fn the_notices_hold_the_whole_license_of_every_work_the_page_vendors() {
    let notice = read("NOTICE");
    for work in works() {
        let license = read(format!("{VENDOR}/{}", work.license));
        assert!(
            license.contains("License"),
            "{} holds no license",
            work.license
        );
        assert!(
            notice.contains(license.trim_end()),
            "NOTICE does not hold the whole license of {}",
            work.file
        );
    }
}

#[test]
fn the_notices_name_every_work_the_page_vendors_with_its_release_and_copyright() {
    let readme = single_spaced(&read(format!("{VENDOR}/README.md")).replace('`', ""));
    let notice = single_spaced(&read("NOTICE"));
    for work in works() {
        let version = work.tarball.trim_end_matches(".tgz").rsplit('-').next();
        assert!(
            version.is_some_and(|version| work.release.ends_with(version)),
            "{} is not the release of {}",
            work.release,
            work.tarball
        );
        assert!(
            readme.contains(work.tarball),
            "the README names no {}",
            work.tarball
        );
        for text in [work.release, work.copyright] {
            assert!(readme.contains(text), "the README does not record {text}");
            assert!(notice.contains(text), "NOTICE does not name {text}");
        }
    }
}

/// The tag of the Eclipse Layout Kernel that elkjs's release compiles, as elkjs's release notes
/// name it.
const ELK_KERNEL: &str = "v0.12.1";

#[test]
fn the_notices_say_where_to_get_elk_s_source_under_its_license() {
    let elk = works().iter().find(|work| work.license == "elk.LICENSE");
    let version = elk
        .and_then(|elk| elk.release.strip_prefix("elkjs "))
        .unwrap();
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
