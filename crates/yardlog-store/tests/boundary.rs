//! `yardlog-store` stands beside `loftspec-store`, over `loft-ports`: it depends on no crate of
//! the Format and not on `loftspec-store`, reaches git only through `loft-ports`' runner, and
//! writes the files of Yard Log only through `loft-ports`' journal.

use std::fs;
use std::path::Path;

/// Each source file of the crate, by its path from `src/` with its parts separated by `/`, with
/// its text.
fn sources() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    gather(&src, "", &mut found);
    assert!(found.len() > 5, "the scan found {} files", found.len());
    found
}

/// Adds each source file under `dir`, whose path from `src/` is `prefix`, to `found`.
fn gather(dir: &Path, prefix: &str, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{prefix}{}", path.file_name().unwrap().to_string_lossy());
        if path.is_dir() {
            gather(&path, &format!("{name}/"), found);
        } else {
            found.push((name, fs::read_to_string(path).unwrap()));
        }
    }
}

/// The names the `[dependencies]` table of the manifest at `path` lists.
fn listed(path: &Path) -> Vec<String> {
    let manifest = fs::read_to_string(path).unwrap();
    manifest
        .lines()
        .skip_while(|line| line.trim() != "[dependencies]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split(['=', '.']).next())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The names the crate's own manifest's `[dependencies]` table lists.
fn dependencies() -> Vec<String> {
    listed(&Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
}

#[test]
fn the_store_of_yard_log_depends_on_no_crate_of_the_format_and_not_on_the_document_store() {
    let listed = dependencies();
    assert_eq!(listed, ["loft-ports", "thiserror", "yardlog"]);
    for (name, text) in sources() {
        for item in ["loftspec::", "loftspec_store"] {
            assert!(!text.contains(item), "{name} names {item}");
        }
    }
}

#[test]
fn the_store_of_yard_log_reaches_git_only_through_the_ports_runner() {
    for (name, text) in sources() {
        assert!(!text.contains("Command::new"), "{name} starts a command");
        if name != "git.rs" {
            assert!(!text.contains("Command"), "{name} names a command");
            assert!(!text.contains("loft_ports::git"), "{name} runs git");
        }
    }
}

#[test]
fn the_store_of_yard_log_writes_its_files_only_through_the_ports_journal() {
    let writes = [
        "fs::write",
        "File::create",
        "fs::rename",
        "OpenOptions",
        "remove_file",
    ];
    for (name, text) in sources() {
        // `~/.yard/` and the files of locks are the machine's, not Yard Log's; a session's token
        // totals and activity are its own, written outside Yard Log's lock and revision.
        if name == "home.rs" || name == "lock.rs" || name == "store/sessions.rs" {
            continue;
        }
        for call in writes {
            assert!(!text.contains(call), "{name} writes a file with {call}");
        }
    }
    let store = sources()
        .into_iter()
        .find(|(name, _)| name == "store/mod.rs")
        .unwrap()
        .1;
    assert!(store.contains(".save(&changes)"));
}

#[test]
fn the_model_beneath_the_store_of_yard_log_depends_on_no_crate_of_the_format_either() {
    let model = listed(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../yardlog/Cargo.toml"));
    assert!(model.contains(&"loft-common".to_owned()), "{model:?}");
    for krate in ["loftspec", "loftspec-store"] {
        assert!(
            !model.iter().any(|name| name == krate),
            "yardlog depends on {krate}"
        );
    }
}
