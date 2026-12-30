//! Where the account's name ends and where a path starts, in the forms a sentence, a command and
//! an address give them: a second path after the first, words after a name on a drive, separators
//! in a row, and a name that starts as a line break written out does.

use yardlog::codec::connected::cleaning::clean;

use super::cleaning::{holds, stay};

#[test]
fn a_path_on_a_drive_leaves_the_path_after_it_to_be_cleaned_by_itself() {
    holds(&[
        (
            "cp -r /mnt/c/Users/ada /home/ada/backup",
            "cp -r /mnt/c/Users/user /home/user/backup",
        ),
        (
            "cp /c/Users/ada  /Users/grace/x",
            "cp /c/Users/user  /Users/user/x",
        ),
        (r"C:\Users\ada \x", r"C:\Users\user \x"),
        (r"C:\Users\ada .\x", r"C:\Users\user .\x"),
    ]);
}

#[test]
fn the_words_after_a_name_on_a_drive_stay_where_a_separator_of_another_kind_follows_them() {
    holds(&[
        (
            r"C:\Users\ada and src/main.rs",
            r"C:\Users\user and src/main.rs",
        ),
        (
            r"C:\\Users\\ada and src/main.rs",
            r"C:\\Users\\user and src/main.rs",
        ),
        (
            r"/mnt/c/Users/ada and src\main.rs",
            r"/mnt/c/Users/user and src\main.rs",
        ),
        (
            "C%3A%5CUsers%5Cada and src%2Fmain.rs",
            "C%3A%5CUsers%5Cuser and src%2Fmain.rs",
        ),
    ]);
}

#[test]
fn a_name_with_spaces_goes_whole_before_a_separator_of_the_kind_that_stands_before_it() {
    holds(&[
        (r"C:\Users\Ada Smith\src", r"C:\Users\user\src"),
        (r"C:\\Users\\Ada Smith\\src", r"C:\\Users\\user\\src"),
        ("C:/Users/Ada Smith/src", "C:/Users/user/src"),
        (r"C:\Users\ada and docs\x", r"C:\Users\user\x"),
    ]);
}

#[test]
fn in_an_address_the_path_starts_at_the_last_of_the_separators_after_the_host() {
    holds(&[
        ("sqlite:////Users/ada/x.db", "sqlite:////Users/user/x.db"),
        ("file:////home/ada", "file:////home/user"),
        ("file://///home/ada", "file://///home/user"),
        ("vscode://file//Users/ada/x", "vscode://file//Users/user/x"),
        ("file:///Users/ada", "file:///Users/user"),
    ]);
    stay(&[
        "https:////home/feed",
        "https://example.com//home/feed",
        "vscode://file/src//home/hero.ts",
    ]);
}

#[test]
fn a_name_after_users_on_a_drive_is_no_line_break_written_out_before_another_drive() {
    holds(&[
        (
            r"docker run -v C:\Users\tj:/work img",
            r"docker run -v C:\Users\user:/work img",
        ),
        (r"d:\\users\\nc:\\x", r"d:\\users\\user:\\x"),
        (r"C:\Users\rd:/x", r"C:\Users\user:/x"),
        (r"C:\Users\nC:\Users\ada", r"C:\Users\nC:\Users\user"),
        (r"C:\Users\n/home/ada", r"C:\Users\n/home/user"),
        (
            r"C:\Users\nfile:///home/ada",
            r"C:\Users\nfile:///home/user",
        ),
    ]);
}

#[test]
fn cleaning_again_changes_nothing_in_any_text_of_a_path_s_parts() {
    let parts = [
        "/",
        r"\",
        r"\n",
        "://",
        "C:",
        "Users",
        "/home/",
        r"C:\Users\",
        "ada",
        " ",
        ".",
        "x",
    ];
    let mut texts = vec![String::new()];
    for _ in 0..5 {
        texts = texts
            .iter()
            .flat_map(|text| parts.map(|part| format!("{text}{part}")))
            .collect();
    }
    for text in texts {
        let cleaned = clean(&text);
        assert_eq!(clean(&cleaned), cleaned, "{text}");
    }
}
