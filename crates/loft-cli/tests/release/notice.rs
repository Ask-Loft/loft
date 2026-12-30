//! `NOTICE` (the Feature "Releases"), as it gives each third-party work that the binary embeds
//! for the Yard page: the files of the page's `vendor/` folder, each with its license beside it,
//! and the libraries that ELK's script compiles in.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;

use sha2::Digest;

use crate::common::skill::disclosure::single_spaced;
use crate::common::workflow::read;
use crate::common::{listed, workspace};

const VENDOR: &str = "crates/loft-cli/yard-page/vendor";

/// A third-party work of [`VENDOR`], as the README beside it records it.
struct Work {
    /// The file that `loft` embeds.
    file: &'static str,
    /// Its license, beside it.
    license: &'static str,
    /// Words that its license holds and no other license here does.
    terms: &'static str,
    /// The name that `NOTICE` gives its release, before the version.
    name: &'static str,
    /// The version of its release.
    version: &'static str,
    /// The copyright that `NOTICE` names it by.
    copyright: &'static str,
    /// The npm package that the README takes the file from, whose tarball is named for it and
    /// [`Work::version`].
    package: &'static str,
    /// The script that vendors it, where one does, which fetches the release its `VERSION=`
    /// names.
    script: Option<&'static str>,
    /// Where `NOTICE` and the README say to get its source code, where its license asks for that.
    sources: &'static [&'static str],
}

impl Work {
    /// The release that the README and `NOTICE` name it by.
    fn release(&self) -> String {
        format!("{} {}", self.name, self.version)
    }

    /// The npm tarball that the README names beside the file's digest.
    fn tarball(&self) -> String {
        format!("{}-{}.tgz", self.package, self.version)
    }

    /// The bytes that the README gives the SHA-256 of: the file's, decompressed where it is kept
    /// compressed, as gzip's magic number at its start tells.
    fn bytes(&self) -> Vec<u8> {
        let kept = fs::read(workspace().join(VENDOR).join(self.file)).unwrap();
        if !kept.starts_with(&[0x1f, 0x8b]) {
            return kept;
        }
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(kept.as_slice())
            .read_to_end(&mut bytes)
            .unwrap();
        bytes
    }
}

const WORKS: [Work; 3] = [
    Work {
        file: "elk.bundled.js.gz",
        license: "elk.LICENSE",
        terms: "Eclipse Public License - v 2.0",
        name: "elkjs",
        version: "0.12.1",
        copyright: "Copyright (c) 2017, 2021 Kiel University and others",
        package: "elkjs",
        script: Some("scripts/vendor-elk.sh"),
        sources: &[
            "https://github.com/kieler/elkjs/tree/0.12.1",
            // The release of the Eclipse Layout Kernel that elkjs compiles, as elkjs's release
            // notes name it.
            "https://github.com/eclipse-elk/elk/tree/v0.12.1",
        ],
    },
    Work {
        file: "inter-latin.woff2",
        license: "inter.LICENSE",
        terms: "SIL OPEN FONT LICENSE Version 1.1",
        name: "@fontsource-variable/inter",
        version: "5.3.0",
        copyright: "Copyright 2016 The Inter Project Authors",
        package: "inter",
        script: None,
        sources: &[],
    },
    Work {
        file: "mermaid.min.js.gz",
        license: "mermaid.LICENSE",
        terms: "Permission is hereby granted, free of charge",
        name: "Mermaid",
        version: "11.17.2",
        copyright: "Copyright (c) 2014 - 2022 Knut Sveidqvist",
        package: "mermaid",
        script: Some("scripts/vendor-mermaid.sh"),
        sources: &[],
    },
];

/// A library that elkjs compiles into ELK's script, which keeps none of its notices.
struct Library {
    /// The release that the README and `NOTICE` name it by.
    release: &'static str,
    /// The copyright that `NOTICE` names it by.
    copyright: &'static str,
    /// The root of its Java packages, which the script names.
    package: &'static str,
    /// Where `NOTICE` and the README say to get its source code under the Eclipse Public License;
    /// none for a library under the Apache License 2.0, whose text is `LICENSE`.
    sources: &'static [&'static str],
}

/// The root of ELK's own Java packages, which its script names.
const ELK_PACKAGE: &str = "org.eclipse.elk";

/// The libraries compiled into ELK's script, as elkjs's `build.gradle` names them at its release.
const COMPILED_IN: [Library; 4] = [
    Library {
        release: "Guava 31.1",
        copyright: "Copyright (C) The Guava Authors",
        package: "com.google.common",
        sources: &[],
    },
    Library {
        release: "GWT 2.13.0",
        copyright: "Copyright Google Inc.",
        package: "com.google.gwt",
        sources: &[],
    },
    Library {
        release: "EMF for GWT 2.12.4",
        copyright: "Copyright (c) 2002-2012 IBM Corporation and others",
        package: "org.eclipse.emf",
        sources: &[
            "https://repo1.maven.org/maven2/com/genmymodel/emf/gwt/emf-common/2.12.4/emf-common-2.12.4-sources.jar",
            "https://repo1.maven.org/maven2/com/genmymodel/emf/gwt/emf-ecore/2.12.4/emf-ecore-2.12.4-sources.jar",
        ],
    },
    Library {
        release: "Xbase library 2.36.0",
        copyright: "Copyright (c) itemis AG and others",
        package: "org.eclipse.xtext",
        sources: &["https://github.com/eclipse-xtext/xtext/tree/v2.36.0"],
    },
];

/// [`WORKS`], once the files that git keeps in [`VENDOR`] are found to be exactly theirs and the
/// README. A file that git does not keep, such as one unpacked beside its archive, ships with no
/// release, so it is left out.
fn works() -> &'static [Work] {
    let prefix = format!("{VENDOR}/");
    let found: BTreeSet<String> = listed(&["--cached", "--", VENDOR])
        .iter()
        .map(|path| path.strip_prefix(&prefix).unwrap_or(path).to_owned())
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

/// The release that `script` fetches: the value of its line `VERSION=`.
fn vendored_version(script: &str) -> String {
    read(script)
        .lines()
        .find_map(|line| line.strip_prefix("VERSION="))
        .unwrap_or_else(|| panic!("{script} has no line VERSION="))
        .to_owned()
}

/// The roots of the Java packages under `org.eclipse` and `com.google` that `script` names, such
/// as `org.eclipse.emf`.
fn package_roots(script: &str) -> BTreeSet<String> {
    let mut roots = BTreeSet::new();
    for prefix in ["org.eclipse.", "com.google."] {
        for (at, _) in script.match_indices(prefix) {
            let root: String = script[at + prefix.len()..]
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                .collect();
            if !root.is_empty() {
                roots.insert(format!("{prefix}{root}"));
            }
        }
    }
    roots
}

#[test]
fn the_notices_hold_the_whole_license_of_every_work_the_page_vendors() {
    let notice = read("NOTICE");
    for work in works() {
        let license = read(format!("{VENDOR}/{}", work.license));
        assert!(
            license.contains(work.terms),
            "{} does not hold {}",
            work.license,
            work.terms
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
        if let Some(script) = work.script {
            let vendored = vendored_version(script);
            assert_eq!(
                vendored, work.version,
                "{script} vendors {} {vendored}",
                work.name
            );
        }
        let digest = format!("{:x}", sha2::Sha256::digest(work.bytes()));
        assert!(
            readme.contains(&digest),
            "the README records another SHA-256 of {} than {digest}",
            work.file
        );
        let tarball = work.tarball();
        assert!(readme.contains(&tarball), "the README names no {tarball}");
        let release = work.release();
        for text in [release.as_str(), work.copyright] {
            assert!(readme.contains(text), "the README does not record {text}");
            assert!(notice.contains(text), "NOTICE does not name {text}");
        }
    }
}

#[test]
fn the_notices_say_where_to_get_the_source_of_elk_and_of_each_library_compiled_into_it() {
    let elk = works()
        .iter()
        .find(|work| work.license == "elk.LICENSE")
        .expect("WORKS holds ELK, whose license is elk.LICENSE");
    let elkjs = format!("https://github.com/kieler/elkjs/tree/{}", elk.version);
    assert!(
        elk.sources.contains(&elkjs.as_str()),
        "ELK's sources do not name {elkjs}"
    );
    let script = String::from_utf8(elk.bytes()).unwrap();
    let compiled: BTreeSet<String> = COMPILED_IN
        .iter()
        .map(|library| library.package)
        .chain([ELK_PACKAGE])
        .map(str::to_owned)
        .collect();
    assert_eq!(
        package_roots(&script),
        compiled,
        "the libraries ELK's script names are those of COMPILED_IN"
    );
    let readme = single_spaced(&read(format!("{VENDOR}/README.md")));
    let notice = single_spaced(&read("NOTICE"));
    let statement = "source code is available under the Eclipse Public License";
    assert!(
        notice.contains(statement),
        "NOTICE does not say {statement}"
    );
    for library in &COMPILED_IN {
        assert!(
            readme.contains(library.release),
            "the README does not record {}",
            library.release
        );
        for text in [library.release, library.copyright] {
            assert!(notice.contains(text), "NOTICE does not name {text}");
        }
    }
    let sources = COMPILED_IN.iter().flat_map(|library| library.sources);
    for source in elk.sources.iter().chain(sources) {
        assert!(readme.contains(source), "the README does not name {source}");
        assert!(notice.contains(source), "NOTICE does not name {source}");
    }
}
