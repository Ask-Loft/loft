//! Which exported items are findings: those of a checked crate that no occurrence refers to,
//! apart from the items a trait or a data type's shape gives their use.

use plant_unused_exports::{CHECKED, Finding, findings};
use scip::types::symbol_information::Kind;

use crate::index::{Item, Written, item, symbol};

/// The names of the findings of `written` over the checked crates.
fn found(written: Written) -> Vec<String> {
    findings(&written.index(), CHECKED)
        .into_iter()
        .map(|finding| finding.name)
        .collect()
}

/// An exported function `name` of `krate`.
fn function(krate: &str, name: &str) -> Item {
    item(
        krate,
        &format!("{name}()."),
        Kind::Function,
        &format!("pub fn {name}()"),
    )
}

#[test]
fn an_exported_function_type_constant_or_inherent_method_that_no_code_refers_to_is_reported() {
    let path = "crates/yardlog/src/record.rs";
    let written = Written::default()
        .define(path, 3, &function("yardlog", "lone"))
        .define(
            path,
            5,
            &item("yardlog", "Shape#", Kind::Struct, "pub struct Shape"),
        )
        .define(
            path,
            7,
            &item("yardlog", "LIMIT.", Kind::Constant, "pub const LIMIT: u8"),
        )
        .define(
            path,
            9,
            &item(
                "yardlog",
                "impl#[Shape]size().",
                Kind::Method,
                "pub fn size(&self) -> u8",
            ),
        );
    assert_eq!(found(written), ["lone", "Shape", "LIMIT", "size"]);
}

#[test]
fn an_item_that_its_crate_does_not_export_is_not_reported() {
    let written = Written::default().define(
        "crates/yardlog/src/record.rs",
        3,
        &item(
            "yardlog",
            "inner().",
            Kind::Function,
            "pub(crate) fn inner()",
        ),
    );
    assert_eq!(found(written), Vec::<String>::new());
}

#[test]
fn an_exported_item_that_a_test_of_any_crate_refers_to_is_not_reported() {
    let written = Written::default()
        .define(
            "crates/loft-ports/src/lib.rs",
            3,
            &function("loft-ports", "lone"),
        )
        .define(
            "crates/loft-ports/src/lib.rs",
            5,
            &function("loft-ports", "inline"),
        )
        .refer(
            "crates/loft-cli/tests/machine/mod.rs",
            &symbol("loft-ports", "lone()."),
        )
        .refer(
            "crates/loft-ports/src/journal/tests.rs",
            &symbol("loft-ports", "inline()."),
        );
    assert_eq!(found(written), Vec::<String>::new());
}

#[test]
fn an_exported_item_that_code_of_another_crate_refers_to_is_not_reported() {
    let written = Written::default()
        .define(
            "crates/loft-common/src/lib.rs",
            3,
            &function("loft-common", "lone"),
        )
        .refer(
            "crates/loftspec/src/base/mod.rs",
            &symbol("loft-common", "lone()."),
        );
    assert_eq!(found(written), Vec::<String>::new());
}

#[test]
fn an_unused_export_of_each_internal_crate_and_each_plant_crate_is_reported() {
    let written = CHECKED.iter().fold(Written::default(), |written, krate| {
        written.define(
            &format!("crates/{krate}/src/lib.rs"),
            3,
            &function(krate, "lone"),
        )
    });
    let reported: Vec<String> = findings(&written.index(), CHECKED)
        .into_iter()
        .map(|finding| finding.path)
        .collect();
    let mut every: Vec<String> = CHECKED
        .iter()
        .map(|krate| format!("crates/{krate}/src/lib.rs"))
        .collect();
    every.sort_unstable();
    assert_eq!(reported, every);
    for krate in [
        "yardlog",
        "yardlog-store",
        "loft-ports",
        "loft-common",
        "software-plant",
    ] {
        assert!(CHECKED.contains(&krate), "{krate}");
    }
}

#[test]
fn no_item_of_loftspec_loftspec_store_or_loft_cli_is_reported() {
    let written = ["loftspec", "loftspec-store", "loft-cli"].iter().fold(
        Written::default(),
        |written, krate| {
            written.define(
                &format!("crates/{krate}/src/lib.rs"),
                3,
                &function(krate, "lone"),
            )
        },
    );
    assert_eq!(found(written), Vec::<String>::new());
}

#[test]
fn an_item_declared_in_a_trait_and_a_method_of_a_trait_s_implementation_are_not_reported() {
    let path = "crates/yardlog-store/src/store.rs";
    let krate = "yardlog-store";
    let written = Written::default()
        .define(
            path,
            3,
            &item(krate, "Store#", Kind::Trait, "pub trait Store"),
        )
        .define(
            path,
            4,
            &item(
                krate,
                "Store#load().",
                Kind::TraitMethod,
                "pub fn load(&self)",
            ),
        )
        .define(
            path,
            5,
            &item(krate, "Store#roots().", Kind::Method, "pub fn roots(&self)"),
        )
        .define(
            path,
            9,
            &item(
                krate,
                "impl#[Files][Store]load().",
                Kind::Method,
                "fn load(&self)",
            ),
        )
        .refer("crates/loft-cli/src/main.rs", &symbol(krate, "Store#"));
    assert_eq!(found(written), Vec::<String>::new());
}

#[test]
fn a_field_of_a_struct_and_a_variant_of_an_enum_are_not_reported() {
    let path = "crates/yardlog/src/record.rs";
    let written = Written::default()
        .define(
            path,
            3,
            &item("yardlog", "Shape#", Kind::Struct, "pub struct Shape"),
        )
        .define(
            path,
            4,
            &item("yardlog", "Shape#width.", Kind::Field, "pub width: u8"),
        )
        .define(
            path,
            6,
            &item("yardlog", "Turn#", Kind::Enum, "pub enum Turn"),
        )
        .define(
            path,
            7,
            &item("yardlog", "Turn#Left#", Kind::EnumMember, "Left"),
        )
        .refer("crates/loft-cli/src/main.rs", &symbol("yardlog", "Shape#"))
        .refer("crates/loft-cli/src/main.rs", &symbol("yardlog", "Turn#"));
    assert_eq!(found(written), Vec::<String>::new());
}

#[test]
fn a_finding_names_the_file_and_the_line_of_the_item_s_name() {
    let written = Written::default().define(
        "crates/yardlog/src/record.rs",
        12,
        &function("yardlog", "lone"),
    );
    assert_eq!(
        findings(&written.index(), CHECKED),
        [Finding {
            path: "crates/yardlog/src/record.rs".to_owned(),
            line: 12,
            name: "lone".to_owned(),
        }]
    );
}
