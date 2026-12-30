//! `loft yard page` (the Give the Yard page's address Feature): the address of the branch's Yard
//! Log on the page, with a line on what the page shows, or that no page server serves it.

mod browser;
mod doctor;
mod home;
mod lifecycle;
mod unheard;

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::path::Path;
use std::process::Output;

use crate::common::served::Served;
use serde_json::json;

use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};

/// Runs `loft yard page` as a person would, printing words, not JSON.
fn words(yard: &Yard) -> Output {
    yard.scratch
        .loft_with(&["yard", "page"], Some(&yard.git), &yard.clock)
}

#[test]
fn the_page_command_gives_the_address_that_names_the_worktree_and_its_branch() {
    let yard = Yard::new();
    let server = Served::start(&yard, &[]);
    let output = yard.run(&["page"]);
    assert!(output.status.success());
    let page = document("page", &output);
    let tree = page["tree"].as_str().unwrap().replace('/', "%2F");
    assert_eq!(page["outcome"], "page");
    assert_eq!(page["branch"], "feat/shelf");
    assert_eq!(
        page["page"],
        json!({
            "available": true,
            "port": server.port,
            "url": format!("http://127.0.0.1:{}/#tree={tree}&branch=feat%2Fshelf",server.port),
        })
    );
}

#[test]
fn the_page_command_says_what_the_page_shows_and_suggests_opening_the_address() {
    let yard = Yard::new();
    let server = Served::start(&yard, &[]);
    let output = words(&yard);
    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success());
    assert!(
        printed.contains(&format!(
            "The Yard page for feat/shelf shows its Yard Log in full: http://127.0.0.1:{}/#tree=",
            server.port
        )),
        "{printed}"
    );
    assert!(printed.contains("Open it in your browser."), "{printed}");
}

#[test]
fn the_page_command_writes_no_file_of_the_tree() {
    let yard = Yard::new();
    let before = snapshot(&yard.scratch.0);
    let _server = Served::start(&yard, &[]);
    assert!(yard.run(&["page"]).status.success());
    assert_eq!(snapshot(&yard.scratch.0), before);
}

#[test]
fn after_a_deliberate_stop_page_explains_how_to_resume_and_exits_one() {
    let yard = Yard::new();
    assert!(yard.run(&["stop"]).status.success());
    let output = yard.run(&["page"]);
    assert_eq!(output.status.code(), Some(1));
    let page = document("page", &output);
    assert_eq!(page["outcome"], "unavailable");
    assert_eq!(page["page"], json!({ "available": false, "port": 7411 }));
    let output = words(&yard);
    let printed = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(printed.contains("deliberately stopped"), "{printed}");
    assert!(printed.contains("`loft yard start`"), "{printed}");
    assert!(!printed.contains("http"), "{printed}");
}

/// Sets the modes of the home's files, then of the home itself.
#[cfg(unix)]
fn set_modes(home: &Path, files: u32, dir: u32) {
    let set = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode));
    for file in ["server.json", "server.lock", "trees.json"] {
        set(&home.join(file), files).unwrap();
    }
    set(home, dir).unwrap();
}

#[cfg(unix)]
#[test]
fn where_the_page_server_already_serves_the_tree_a_run_that_may_not_write_the_home_gives_the_address()
 {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    let server = Served::start(&yard, &[]);
    let tree = yard.scratch.0.canonicalize().unwrap();
    let trees = json!({ "trees": [tree.display().to_string()] });
    fs::write(home.join("trees.json"), format!("{trees:#}\n")).unwrap();
    set_modes(&home, 0o444, 0o555);
    let refused = fs::write(home.join("probe"), "").is_err();
    let output = yard.run(&["page"]);
    set_modes(&home, 0o644, 0o755);
    if !refused {
        eprintln!("skipped: the home stays writable for this user, as for root");
        return;
    }
    let page = document("page", &output);
    assert_eq!(page["outcome"], "page", "{page}");
    assert_eq!(page["page"]["port"], server.port);
}

#[cfg(unix)]
#[test]
fn where_a_running_page_server_does_not_serve_the_tree_the_command_names_its_port_and_says_so() {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    let server = Served::start(&yard, &[]);
    fs::write(home.join("trees.json"), "{\n  \"trees\": []\n}\n").unwrap();
    set_modes(&home, 0o444, 0o555);
    let refused = fs::write(home.join("probe"), "").is_err();
    let output = yard.run(&["page"]);
    let printed = words(&yard);
    set_modes(&home, 0o644, 0o755);
    if !refused {
        eprintln!("skipped: the home stays writable for this user, as for root");
        return;
    }
    assert_eq!(output.status.code(), Some(1));
    let page = document("page", &output);
    assert_eq!(page["outcome"], "unavailable");
    assert_eq!(
        page["page"],
        json!({ "available": false, "port": server.port })
    );
    assert_eq!(printed.status.code(), Some(1));
    let printed = String::from_utf8(printed.stdout).unwrap();
    assert!(
        printed.contains(&format!("port {}", server.port)),
        "{printed}"
    );
    assert!(
        printed.contains("does not serve this tree yet"),
        "{printed}"
    );
    assert!(!printed.contains("http"), "{printed}");
    assert!(!printed.contains("loft yard serve"), "{printed}");
}
