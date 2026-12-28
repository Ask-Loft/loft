//! The entries of a monitoring binding's `reads` and `counts`: the values each lists, told from
//! the patterns, and each departure from an entry's shape.

use loftspec::base::monitoring::{Choice, ListedValue, Values};

use super::{EXAMPLE, example_with, read, refused};

const LISTED: &str = "      - dimension: status\n        not:\n          - 4xx\n          - 503\n";

fn exact(text: &str) -> ListedValue {
    ListedValue::Exact(text.to_owned())
}

fn pattern(text: &str) -> ListedValue {
    ListedValue::Pattern(text.to_owned())
}

/// The dimension an entry names and the values it lists.
fn parts(choice: &Choice) -> (&str, &Values) {
    (choice.dimension.as_str(), &choice.values)
}

/// The one entry of a binding's `reads` whose `is` lists `values` as they are written.
fn listing(values: &str) -> Vec<ListedValue> {
    let text = example_with("          - lists\n          - lists/shared\n", values);
    match read(&text).bindings.remove(0).reads.remove(0).values {
        Values::Is(values) => values,
        other @ Values::Not(_) => panic!("{other:?}"),
    }
}

#[test]
fn an_entry_reads_its_dimension_and_the_values_it_lists() {
    let bindings = read(EXAMPLE).bindings;
    let reads: Vec<_> = bindings[0].reads.iter().map(parts).collect();
    let is = Values::Is(vec![exact("lists"), exact("lists/shared")]);
    let not = Values::Not(vec![pattern("4xx"), exact("503")]);
    assert_eq!(reads, [("route", &is), ("status", &not)]);
    let country: Vec<_> = bindings[1].reads.iter().map(parts).collect();
    assert_eq!(country, [("country", &Values::Not(vec![exact("")]))]);
    assert_eq!(Choice::FIELDS, ["dimension", "is", "not"]);
}

#[test]
fn a_listed_value_that_begins_with_a_digit_and_holds_only_digits_and_an_x_is_a_pattern() {
    for text in ["5xx", "50x", "1x1", "0x", "5xxxx"] {
        assert_eq!(listing(&format!("          - {text}\n")), [pattern(text)]);
    }
}

#[test]
fn any_other_listed_value_stands_for_itself() {
    for text in [
        "503",
        "xx",
        "x05",
        "5XX",
        "5x-",
        "5xx ok",
        "true",
        "-5x",
        "5.x",
        "5\u{665}x",
        "\u{665}xx",
        "\u{e9}clair",
    ] {
        assert_eq!(listing(&format!("          - {text}\n")), [exact(text)]);
    }
    assert_eq!(listing("          - \"\"\n"), [exact("")]);
    assert_eq!(listing("          - \" 5xx\"\n"), [exact(" 5xx")]);
}

#[test]
fn a_listed_value_in_double_quotes_means_what_it_means_without_them() {
    for text in ["5xx", "503", "lists/shared"] {
        let quoted = listing(&format!("          - \"{text}\"\n"));
        assert_eq!(quoted, listing(&format!("          - {text}\n")));
    }
}

#[test]
fn an_entry_that_breaks_its_shape_is_an_error() {
    let entry = |entry: &str| example_with(LISTED, entry);
    let list = "        not:\n          - 503\n";
    refused(
        &entry(&format!(
            "      - dimension: status\n        ^in: a\n{list}"
        )),
        "the field `in` is not one the Format defines here",
    );
    refused(
        &entry("      - ^not:\n          - 503\n"),
        "the field `dimension` is required",
    );
    refused(
        &entry("      - ^dimension: status\n"),
        "an entry holds neither `is` nor `not`",
    );
    refused(
        &entry(&format!(
            "      - ^dimension: status\n        is:\n          - 200\n{list}"
        )),
        "an entry holds both `is` and `not`",
    );
    refused(&entry("      - ^status\n"), "expected a mapping");
}

#[test]
fn a_blank_item_among_the_listed_values_is_an_error() {
    let blank = |field: &str| {
        let list = format!("        {field}:\n          - 4xx\n          -^\n");
        example_with(LISTED, &format!("      - dimension: status\n{list}"))
    };
    refused(&blank("is"), "expected a scalar on one line");
    refused(&blank("not"), "expected a scalar on one line");
}

#[test]
fn two_entries_of_one_list_that_name_one_dimension_are_an_error_at_the_second() {
    let twice = |name: &str| format!("`{name}` stands twice among the dimensions of the list");
    refused(
        &example_with("      - dimension: status\n", "      - dimension: ^route\n"),
        &twice("route"),
    );
    refused(
        &example_with(
            "          - timeout\n",
            "          - timeout\n      - dimension: ^outcome\n        not:\n          - done\n",
        ),
        &twice("outcome"),
    );
    // One entry of `reads` and one of `counts` may name it.
    let shared = read(&example_with(
        "      - dimension: country\n",
        "      - dimension: outcome\n",
    ));
    assert_eq!(shared.bindings.len(), 3);
}

#[test]
fn a_value_listed_twice_is_an_error_at_the_second_whatever_its_quotes() {
    let twice = |value: &str| format!("`{value}` stands twice among the values of the list");
    let is = "          - lists\n          - lists/shared\n";
    refused(
        &example_with(is, "          - lists\n          - ^lists\n"),
        &twice("lists"),
    );
    refused(
        &example_with(is, "          - 5xx\n          - ^\"5xx\"\n"),
        &twice("5xx"),
    );
    refused(
        &example_with(
            "          - 4xx\n          - 503\n",
            "          - \"503\"\n          - 4xx\n          - ^503\n",
        ),
        &twice("503"),
    );
}

#[test]
fn a_pattern_and_a_value_that_matches_it_may_stand_in_one_list() {
    let listed = listing("          - 5xx\n          - 503\n");
    assert_eq!(listed, [pattern("5xx"), exact("503")]);
}
