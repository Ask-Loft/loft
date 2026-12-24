//! A skill's text as an agent may come to read it: a file, then each file of a folder it routes
//! to, with white space made single so that a phrase reads across lines.

use std::fs;

use crate::common::workspace;

/// The text of `file` and of each file of `folder` after it, in the order of their names, with
/// every run of white space one space, so a phrase reads across lines.
pub fn disclosed(file: &str, folder: &str) -> String {
    let mut text = read(file);
    for name in names(folder) {
        text.push('\n');
        text.push_str(&read(&format!("{folder}/{name}")));
    }
    single_spaced(&text)
}

/// `text` with every run of white space one space, so a phrase reads across lines.
pub fn single_spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The names of the files of `folder`, sorted; none where it does not exist.
pub fn names(folder: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(workspace().join(folder)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The text of the repository's file at `path`.
pub fn read(path: &str) -> String {
    fs::read_to_string(workspace().join(path)).unwrap_or_else(|_| panic!("no {path}"))
}
