//! The cleaning of a text: the account's name in a home directory's path becomes `user`, and every
//! other text stays as it is.

use std::borrow::Cow;

use yardlog::codec::connected::cleaning::clean;

/// Holds that each text of `cases` becomes the one beside it, and that cleaning it again changes
/// nothing.
pub(super) fn holds(cases: &[(&str, &str)]) {
    for (text, cleaned) in cases {
        assert_eq!(clean(text), *cleaned, "{text}");
        assert_eq!(clean(cleaned), *cleaned, "{text}, cleaned again");
    }
}

/// Holds that each of `texts` stays as it is, and is borrowed.
pub(super) fn stay(texts: &[&str]) {
    for text in texts {
        let cleaned = clean(text);
        assert_eq!(cleaned, *text);
        assert!(matches!(cleaned, Cow::Borrowed(_)), "{text}");
    }
}

#[test]
fn the_name_under_each_folder_that_holds_home_directories_becomes_user() {
    holds(&[
        ("/Users/ada", "/Users/user"),
        ("/Users/ada/x", "/Users/user/x"),
        ("/home/ada/x", "/home/user/x"),
        ("/var/home/ada/x", "/var/home/user/x"),
        (
            "/System/Volumes/Data/Users/ada/x",
            "/System/Volumes/Data/Users/user/x",
        ),
        ("`/Users/ada`", "`/Users/user`"),
        ("**/Users/ada/x**", "**/Users/user/x**"),
        ("+/Users/ada/x", "+/Users/user/x"),
        ("-/Users/ada/x", "-/Users/user/x"),
        ("<cwd>/Users/ada/x</cwd>", "<cwd>/Users/user/x</cwd>"),
        (">/home/ada/out.txt", ">/home/user/out.txt"),
        ("host:/home/ada/x", "host:/home/user/x"),
        ("--config=/home/ada/x", "--config=/home/user/x"),
        ("(/Users/ada/x)", "(/Users/user/x)"),
        ("a\n/Users/ada/x", "a\n/Users/user/x"),
        ("/usr/bin:/Users/ada/bin", "/usr/bin:/Users/user/bin"),
        ("/Users/ada /home/grace", "/Users/user /home/user"),
    ]);
}

#[test]
fn the_name_under_users_on_a_windows_drive_becomes_user() {
    holds(&[
        (r"C:\Users\ada\x", r"C:\Users\user\x"),
        (r"D:\Users\ada", r"D:\Users\user"),
        (r"c:\users\ada\x", r"c:\users\user\x"),
        (r"C:\USERS\ada\x", r"C:\USERS\user\x"),
        ("C:/Users/ada/x", "C:/Users/user/x"),
        (r"C:\\Users\\ada\\x", r"C:\\Users\\user\\x"),
        (r"\\?\C:\Users\ada\x", r"\\?\C:\Users\user\x"),
    ]);
}

#[test]
fn the_name_under_a_drive_s_folder_becomes_user() {
    holds(&[
        ("/c/Users/ada/x", "/c/Users/user/x"),
        ("/D/Users/ada/x", "/D/Users/user/x"),
        ("/mnt/c/Users/ada/x", "/mnt/c/Users/user/x"),
        ("/mnt/d/Users/ada", "/mnt/d/Users/user"),
    ]);
}

#[test]
fn a_folder_s_name_made_from_a_whole_path_keeps_its_start_alone() {
    holds(&[
        (
            "~/.claude/projects/-Users-ada-Projects-shelf/a.jsonl",
            "~/.claude/projects/-Users-user/a.jsonl",
        ),
        ("/tmp/work/-home-ada-shelf/a", "/tmp/work/-home-user/a"),
        (
            r"projects\C--Users-ada-shelf\a",
            r"projects\C--Users-user\a",
        ),
        ("projects/d--Users-ada", "projects/d--Users-user"),
        ("projects/C--users-ada-shelf", "projects/C--users-user"),
        ("projects/C--USERS-ada-shelf", "projects/C--USERS-user"),
        (
            "projects/-var-home-ada-shelf/a",
            "projects/-var-home-user/a",
        ),
        (
            "projects/-System-Volumes-Data-Users-ada-shelf/a",
            "projects/-System-Volumes-Data-Users-user/a",
        ),
        ("projects/-c-Users-ada-shelf/a", "projects/-c-Users-user/a"),
        ("projects/-D-Users-ada", "projects/-D-Users-user"),
        (
            "projects/-mnt-c-Users-ada-shelf/a",
            "projects/-mnt-c-Users-user/a",
        ),
        (r"projects\-mnt-d-Users-ada", r"projects\-mnt-d-Users-user"),
    ]);
    stay(&[
        "fix-home-order-spec/a",
        "--home-dir/a",
        "x -Users-ada-shelf/a",
        "x -var-home-ada-shelf/a",
        "x -System-Volumes-Data-Users-ada-shelf/a",
        "x -mnt-c-Users-ada-shelf/a",
        "x C--Users-ada-shelf/a",
    ]);
}

#[test]
fn a_folder_s_name_made_from_a_path_on_a_drive_holds_no_spaces() {
    holds(&[
        ("/tmp/-c-Users-ada reads/x", "/tmp/-c-Users-user reads/x"),
        (
            "/tmp/-mnt-c-Users-ada reads/x",
            "/tmp/-mnt-c-Users-user reads/x",
        ),
        ("/tmp/C--Users-ada reads/x", "/tmp/C--Users-user reads/x"),
    ]);
}

#[test]
fn a_path_whose_separators_are_percent_encoded_is_cleaned_as_the_path_it_stands_for() {
    holds(&[
        (
            "http://127.0.0.1:7411/#tree=%2FUsers%2Fada%2Fx&branch=feat%2Fhome",
            "http://127.0.0.1:7411/#tree=%2FUsers%2Fuser%2Fx&branch=feat%2Fhome",
        ),
        (
            "[page](http://127.0.0.1:7411/#tree=%2FUsers%2Fada)",
            "[page](http://127.0.0.1:7411/#tree=%2FUsers%2Fuser)",
        ),
        ("tree=%2fhome%2fada", "tree=%2fhome%2fuser"),
        (
            "tree=%2FSystem%2FVolumes%2FData%2FUsers%2Fada%2Fx",
            "tree=%2FSystem%2FVolumes%2FData%2FUsers%2Fuser%2Fx",
        ),
        (
            "tree=C%3A%5CUsers%5CAda%20Reader%5Cx",
            "tree=C%3A%5CUsers%5Cuser%5Cx",
        ),
        (
            "tree=C%3A%5C%5CUsers%5C%5Cada%5C%5Cx",
            "tree=C%3A%5C%5CUsers%5C%5Cuser%5C%5Cx",
        ),
        ("tree=%2FUsers%2Fzo%C3%AB%2Fx", "tree=%2FUsers%2Fuser%2Fx"),
        ("%2F%55sers%2Fnina%2Fx", "%2F%55sers%2Fuser%2Fx"),
        ("/%55sers/nina", "/%55sers/user"),
        ("/h%6Fme/nina/x", "/h%6Fme/user/x"),
        ("file:///%68ome/nina/x", "file:///%68ome/user/x"),
    ]);
    stay(&["src%2Fpages%2Fhome%2Fhero.ts", "80% of a%20text"]);
}

#[test]
fn in_an_address_of_another_scheme_than_http_the_path_starts_after_the_host() {
    holds(&[
        ("file:///Users/ada/x", "file:///Users/user/x"),
        ("file:///home/ada", "file:///home/user"),
        ("FILE:///home/ada", "FILE:///home/user"),
        (
            "file:///System/Volumes/Data/Users/ada/x",
            "file:///System/Volumes/Data/Users/user/x",
        ),
        ("vscode://file/Users/ada/x", "vscode://file/Users/user/x"),
        ("ssh://git@host/home/ada/x", "ssh://git@host/home/user/x"),
        ("file:///C:/Users/Ada%20Reader/x", "file:///C:/Users/user/x"),
    ]);
    stay(&["vscode://file/src/home/hero.ts"]);
}

#[test]
fn what_follows_the_name_in_a_path_stays_as_it_is() {
    holds(&[
        (
            "/Users/ada/Projects/ada/home/ada.txt",
            "/Users/user/Projects/ada/home/ada.txt",
        ),
        ("/Users/ada-/home/notes", "/Users/user/home/notes"),
        ("/home/ada:12:3", "/home/user:12:3"),
        (r"C:\Users\ada\Users\x", r"C:\Users\user\Users\x"),
    ]);
}

#[test]
fn a_name_is_its_letters_digits_and_marks_without_the_full_stop_that_closes_it() {
    holds(&[
        ("/Users/ada.b_c-d+e@f~9/x", "/Users/user/x"),
        ("/Users/zoë/x", "/Users/user/x"),
        ("/Users/zoe\u{308}/x", "/Users/user/x"),
        ("see /home/ada.", "see /home/user."),
        ("see /home/ada...", "see /home/user..."),
        ("/home/ada, then", "/home/user, then"),
        ("/home/ada reads", "/home/user reads"),
        ("/home/ada$x", "/home/user$x"),
    ]);
}

/// Names whose letters are written with marks of their own: in Devanagari, in Thai, in Cyrillic
/// with a breve apart from its letter, and in Hebrew with points.
const MARKED: [&str; 4] = [
    "\u{92a}\u{94d}\u{930}\u{93f}\u{92f}\u{93e}",
    "\u{e01}\u{e49}\u{e2d}\u{e07}",
    "\u{421}\u{435}\u{440}\u{433}\u{435}\u{438}\u{306}",
    "\u{5d3}\u{5bc}\u{5b8}\u{5df}",
];

#[test]
fn a_name_goes_whole_where_its_letters_are_written_with_marks_in_any_script() {
    for name in MARKED {
        holds(&[
            (&format!("/Users/{name}/x"), "/Users/user/x"),
            (&format!(r"C:\Users\{name}\x"), r"C:\Users\user\x"),
            (&format!("/tmp/-home-{name}-x/a"), "/tmp/-home-user/a"),
        ]);
    }
}

#[test]
fn a_path_starts_after_a_mark_that_stands_on_no_letter_as_after_an_emoji() {
    holds(&[
        ("\u{27a1}\u{fe0f}/home/ada", "\u{27a1}\u{fe0f}/home/user"),
        (
            "\u{2705}\u{fe0f}\u{20e3}/Users/ada/x",
            "\u{2705}\u{fe0f}\u{20e3}/Users/user/x",
        ),
        (
            "\u{27a1}\u{fe0f}C:\\Users\\ada",
            "\u{27a1}\u{fe0f}C:\\Users\\user",
        ),
        ("\u{fe0f}/home/ada", "\u{fe0f}/home/user"),
    ]);
}

#[test]
fn no_path_starts_at_a_separator_that_follows_a_letter_written_with_a_mark() {
    for letter in [
        "\u{915}\u{94d}",
        "\u{e01}\u{e49}",
        "\u{438}\u{306}",
        "\u{5d3}\u{5bc}",
    ] {
        stay(&[
            &format!("{letter}/home/hero.ts"),
            &format!("{letter}\u{301}\u{323}/home/hero.ts"),
            &format!(r"{letter}C:\Users\ada"),
        ]);
    }
}

#[test]
fn a_name_on_a_windows_drive_holds_spaces_where_a_separator_follows() {
    holds(&[
        (r"C:\Users\Ada Reader\x", r"C:\Users\user\x"),
        ("/c/Users/Ada Reader/x", "/c/Users/user/x"),
        ("/mnt/c/Users/Ada Reader/x", "/mnt/c/Users/user/x"),
        (r"C:\Users\ada and C:\Temp", r"C:\Users\user and C:\Temp"),
        (r"C:\Users\ada reads", r"C:\Users\user reads"),
        ("/Users/ada reads/x", "/Users/user reads/x"),
    ]);
}

#[test]
fn no_path_starts_at_a_separator_that_goes_on_what_stands_before_it() {
    for before in [
        "a", "é", "7", "_", ".", "…", "~", "@", "#", ")", "]", "}", "/", "\\",
    ] {
        stay(&[
            &format!("{before}/home/hero.ts"),
            &format!("{before}/Users/ada"),
            &format!("{before}/c/Users/ada"),
        ]);
    }
    stay(&[
        "test/pages/home/hero.ts",
        "./home/hero.ts",
        "../home/x",
        "@/home/hero.ts",
        "${root}/home/x",
        "src/Users/List.tsx",
        "x/var/home/ada",
        "feat/home/hero",
        "app/[locale]/home/page.tsx",
        "app/(site)/home/page.tsx",
    ]);
}

#[test]
fn a_path_starts_after_a_line_break_or_a_tab_written_out() {
    holds(&[
        (r"cwd:\n/Users/ada/x", r"cwd:\n/Users/user/x"),
        (r"cwd:\r/Users/ada/x", r"cwd:\r/Users/user/x"),
        (r"cwd:\t/Users/ada/x", r"cwd:\t/Users/user/x"),
        (r"cwd:\\n/Users/ada/x", r"cwd:\\n/Users/user/x"),
        (r"cwd:\nC:\\Users\\ada", r"cwd:\nC:\\Users\\user"),
        (r"/home/ada\n/home/grace", r"/home/user\n/home/user"),
    ]);
}

#[test]
fn a_drive_s_path_ends_at_a_line_break_written_out_before_the_next_path() {
    holds(&[
        (r"C:\\Users\nC:\\Users\\ada", r"C:\\Users\nC:\\Users\\user"),
        (
            r"C:\Users\ada reads\nC:\Temp",
            r"C:\Users\user reads\nC:\Temp",
        ),
    ]);
}

#[test]
fn an_address_starts_after_a_line_break_written_out_with_its_own_scheme() {
    holds(&[(r"cwd:\nfile:///Users/ada/x", r"cwd:\nfile:///Users/user/x")]);
    stay(&[r"see:\nhttps://example.com/home/feed"]);
}

#[test]
fn a_folder_whose_name_starts_as_a_line_break_or_a_tab_is_written_out_is_read_as_a_folder() {
    holds(&[
        (r"C:\Users\nina\x", r"C:\Users\user\x"),
        (r"C:\Users\t/.config/x", r"C:\Users\user/.config/x"),
        (r"C:\Users\rosa", r"C:\Users\user"),
    ]);
    stay(&[r"src\new/home/hero.ts", "an/home/hero.ts"]);
}

#[test]
fn no_path_starts_at_a_drive_s_letter_that_follows_a_letter_or_a_digit() {
    stay(&[r"abC:\Users\ada", r"1C:\Users\ada", r"éC:\Users\ada"]);
    holds(&[(r"_C:\Users\ada", r"_C:\Users\user")]);
}

#[test]
fn a_digit_names_no_drive() {
    stay(&[
        "/1/Users/ada/x",
        "/mnt/1/Users/ada/x",
        r"1:\Users\ada\x",
        "/tmp/-1-Users-ada/x",
        "/tmp/1--Users-ada/x",
    ]);
}

#[test]
fn the_path_of_an_http_or_https_address_stays_as_it_is() {
    stay(&[
        "https://example.com/home/feed",
        "http://localhost:3000/home/feed",
        "HTTPS://example.com/home/feed",
        "+https://example.com/home/feed",
        "https://api.example.com/scim/v2/Users/42",
        "https://example.com/-home-order/x",
        "https://example.com/C:/Users/42",
        "https%3A%2F%2Fexample.com%2Fhome%2Ffeed",
        "https://example.com/#/home/settings",
    ]);
    holds(&[
        (
            "https://example.com/home/feed /home/ada",
            "https://example.com/home/feed /home/user",
        ),
        (
            "http://localhost/open?file=/home/ada/x",
            "http://localhost/open?file=/home/user/x",
        ),
    ]);
}

#[test]
fn users_and_home_without_a_name_after_them_stay_as_they_are() {
    stay(&[
        "/Users/<name>/x",
        "/home/$USER/x",
        "/Users/…/x",
        "/Users/*/x",
        "**/home/*.ts",
        "/Users/",
        "/home",
        "/home/..",
        "/homes/ada",
        "/UsersX/ada",
        "/users/42",
        r"C:\Users\",
        "/System/Volumes/Data",
        "home-line.ts",
        "ada@example.com",
    ]);
    for home in HOMES {
        for after in ["", "<name>", "/x"] {
            stay(&[&format!("{home}{after}")]);
        }
    }
}

/// The characters after which a path starts, none among them.
const STARTS: [&str; 17] = [
    "", " ", "\n", "\"", "'", "`", "(", "[", "<", "=", ":", ",", "-", "+", r"\n", r"\t", r"\\n",
];

/// The characters after which none does, and addresses, with a name of an account among them.
const GOES_ON: [&str; 8] = [
    "a",
    ".",
    "~",
    "/",
    "http://h",
    "/Users/http://h",
    "/home/42.://h",
    "/Users/ada-",
];

/// A home directory's path up to the name, in each form.
const HOMES: [&str; 20] = [
    "/Users/",
    "/home/",
    "/var/home/",
    "/System/Volumes/Data/Users/",
    "/c/Users/",
    "/mnt/c/Users/",
    r"C:\Users\",
    r"C:\\Users\\",
    "c:/users/",
    "%2FUsers%2F",
    "C%3A%5CUsers%5C",
    "%2FSystem%2FVolumes%2FData%2FUsers%2F",
    "file:///home/",
    "/-Users-",
    "/-var-home-",
    "/-System-Volumes-Data-Users-",
    r"\-c-Users-",
    "/-mnt-c-Users-",
    r"\C--Users-",
    "/c--users-",
];

const NAMES: [&str; 6] = ["ada", "Ada.R", "ada_", "ada-", "Ada Reader", "http"];

const FOLLOWS: [&str; 15] = [
    "",
    "/x",
    r"\x",
    ".",
    "./x",
    " x",
    " x/y",
    ":",
    "://h/home/x",
    "/home/x",
    ",/home/ada",
    r":C:\Users\ada\x",
    r"\nC:\Users\ada",
    r"\n/home/ada",
    r"\nhttp://h/home/x",
];

/// Cleans every combination of `before`, a home's path, a name and what follows, and gives each
/// text with what it became to `check`.
fn combined(before: &[&str], check: impl Fn(&str, &str)) {
    let ends = NAMES.map(|name| FOLLOWS.map(|after| format!("{name}{after}")));
    for before in before {
        for home in HOMES {
            for end in ends.iter().flatten() {
                let text = format!("{before}{home}{end}");
                check(&text, &clean(&text));
            }
        }
    }
}

#[test]
fn cleaning_a_cleaned_text_changes_nothing_whatever_stands_around_the_path() {
    let again = |text: &str, cleaned: &str| {
        assert_eq!(clean(cleaned), cleaned, "{text}");
    };
    combined(&STARTS, again);
    combined(&GOES_ON, again);
}

#[test]
fn the_name_is_in_no_text_whose_path_is_a_home_directory_s() {
    combined(&STARTS, |text, cleaned| {
        for name in ["ada", "Ada"] {
            assert!(!cleaned.contains(name), "{text} became {cleaned}");
        }
    });
}
