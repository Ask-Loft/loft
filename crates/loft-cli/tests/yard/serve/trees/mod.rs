//! What the page server tells a mod of the trees it serves: the real path of each, in its answer
//! to a session heard and to a tree registered, and the top of a tree registered as the request
//! spelled it.

mod base;
mod inherited;
mod running;
mod working_tree;

use std::io::{BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::json;

#[cfg(unix)]
use crate::common::Scratch;
use crate::common::served::Served;
use crate::common::yard::Yard;
use crate::yard::serve::logs::stream_until;

/// The stream an open page follows, past its `hello` and the page server's first look, each read
/// of it given up after 6 seconds.
pub fn open_page(served: &Served) -> BufReader<TcpStream> {
    let mut stream = TcpStream::connect(("127.0.0.1", served.port)).unwrap();
    let request = format!(
        "GET /api/stream HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n\r\n",
        served.port
    );
    stream.write_all(request.as_bytes()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(6)))
        .unwrap();
    let mut reader = BufReader::new(stream);
    assert!(stream_until(&mut reader, "hello"));
    std::thread::sleep(Duration::from_millis(600));
    reader
}

#[test]
fn the_answer_to_a_session_heard_names_the_real_path_of_each_tree_served() {
    let yard = Yard::new();
    let real = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let reply = served
        .post_as_mod("/api/heard", &json!({ "session": "s7" }))
        .json();
    assert_eq!(reply["trees"], json!([real]), "{reply}");
}

#[cfg(unix)]
#[test]
fn the_answer_to_a_tree_registered_names_its_top_by_its_real_path_and_as_spelled() {
    let yard = Yard::new();
    let served = Served::start(&yard, &[]);
    // A link to the tree: the request spells it one way, git names its real path.
    let links = Scratch::empty();
    let link = links.0.join("link");
    std::os::unix::fs::symlink(&yard.scratch.0, &link).unwrap();
    let real = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let spelled = link.display().to_string();
    let reply = served
        .post_as_mod("/api/register", &json!({ "tree": spelled }))
        .json();
    assert_eq!(reply["tree"], real.as_str(), "{reply}");
    assert_eq!(reply["spelled"], spelled.as_str(), "{reply}");
    assert_eq!(reply["trees"], json!([real]), "{reply}");
    let again = served
        .post_as_mod("/api/register", &json!({ "tree": real }))
        .json();
    assert!(again.get("spelled").is_none(), "{again}");
}

#[cfg(unix)]
#[test]
fn a_link_within_the_worktree_named_as_its_target_spells_no_top() {
    let mut yard = Yard::new();
    yard.git = yard.git.clone().below("crates/");
    std::fs::create_dir(yard.scratch.0.join("crates")).unwrap();
    let served = Served::start(&yard, &[]);
    // `<links>/crates` is `<tree>/crates`: its names end as the real path's do, but `<links>` is
    // not the top.
    let links = Scratch::empty();
    let link = links.0.join("crates");
    std::os::unix::fs::symlink(yard.scratch.0.join("crates"), &link).unwrap();
    let reply = served
        .post_as_mod(
            "/api/register",
            &json!({ "tree": link.display().to_string() }),
        )
        .json();
    let real = yard.scratch.0.canonicalize().unwrap().display().to_string();
    assert_eq!(reply["tree"], real.as_str(), "{reply}");
    assert!(reply.get("spelled").is_none(), "{reply}");
}
