//! The network client is the only part of `loft` that opens a network connection: no other
//! source file of the command line names the HTTP library or a socket, but the page server's
//! listener and a sign-in's, which take connections and open none. The client goes through the
//! proxy the environment names.

use std::fs;
use std::path::Path;

use software_plant::{Clock, ReleaseFeed};

use crate::common::telemetry::{LIMIT, asking, sent_with, the_event};
use crate::common::{CLOSED, EPOCH, Scratch};

fn sources(dir: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            found.push((path.display().to_string(), text));
        }
    }
}

#[test]
fn only_the_network_client_opens_a_connection() {
    let mut found = Vec::new();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for built_in in ["loft-cli", "loft-ports", "loftspec-store", "yardlog-store"] {
        sources(&crates.join(built_in).join("src"), &mut found);
    }
    assert!(found.len() > 10);
    let listeners = [
        Path::new("yard").join("serve").join("listener.rs"),
        Path::new("remote").join("signin").join("listener.rs"),
    ];
    for (path, text) in found {
        if path.ends_with("network.rs") {
            assert!(text.contains("ureq::"), "{path}");
            continue;
        }
        if listeners
            .iter()
            .any(|listener| Path::new(&path).ends_with(listener))
        {
            continue;
        }
        for name in ["ureq", "TcpStream", "UdpSocket", "std::net::"] {
            assert!(!text.contains(name), "{path} names {name}");
        }
    }
}

#[test]
fn the_tests_know_the_time_limit_the_network_client_holds() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/machine/network.rs");
    let declared = format!(
        "const LIMIT: Duration = Duration::from_millis({});",
        LIMIT.as_millis()
    );
    assert!(
        fs::read_to_string(path).unwrap().contains(&declared),
        "`LIMIT` of `tests/common/telemetry.rs` is not the network client's"
    );
}

/// The page server's listener, as kept in the repository.
fn listener() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/yard/serve/listener.rs");
    fs::read_to_string(path).unwrap()
}

#[test]
fn the_page_server_opens_no_network_connection() {
    let text = listener();
    assert_eq!(text.matches("::bind(").count(), 1, "one socket is bound");
    for name in ["::connect", ".connect(", "UdpSocket", "ureq"] {
        assert!(!text.contains(name), "the listener names {name}");
    }
}

/// A stand-in proxy: a server that records each request and answers every one with an error.
fn proxy() -> ReleaseFeed {
    ReleaseFeed::failing(502)
}

/// Runs `loft check` with the update check on, asking a closed port, with `variables` set.
fn through(variables: &[(&str, &str)]) {
    let scratch = Scratch::with_reading_list();
    let mut command = scratch.command(None, &Clock::fixed(EPOCH));
    asking(&mut command, CLOSED)
        .envs(variables.iter().copied())
        .arg("check")
        .output()
        .unwrap();
}

#[test]
fn a_named_proxy_carries_the_request() {
    for name in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"] {
        let proxy = proxy();
        through(&[(name, &proxy.url())]);
        let requests = proxy.requests();
        assert_eq!(requests.len(), 1, "{name}");
        assert!(
            requests[0].path.contains("127.0.0.1:9"),
            "{name}: {:?}",
            requests[0]
        );
    }
}

#[test]
fn the_first_proxy_variable_set_wins() {
    for (earlier, later) in [
        ("ALL_PROXY", "HTTPS_PROXY"),
        ("ALL_PROXY", "HTTP_PROXY"),
        ("HTTPS_PROXY", "HTTP_PROXY"),
    ] {
        let (first, second) = (proxy(), proxy());
        through(&[(earlier, &first.url()), (later, &second.url())]);
        assert_eq!(first.requests().len(), 1, "{earlier} before {later}");
        assert!(second.requests().is_empty(), "{earlier} before {later}");
    }
}

#[test]
fn a_named_collector_is_the_only_one_contacted() {
    let scratch = Scratch::with_reading_list();
    let proxy = proxy();
    let url = proxy.url();
    let variables = [("HTTPS_PROXY", url.as_str()), ("NO_PROXY", "127.0.0.1")];
    the_event(&sent_with(&scratch, &["check"], None, &variables));
    assert!(proxy.requests().is_empty(), "{:?}", proxy.requests());
}

#[test]
fn a_host_that_no_proxy_lists_is_reached_directly() {
    let proxy = proxy();
    through(&[("ALL_PROXY", &proxy.url()), ("NO_PROXY", "127.0.0.1")]);
    assert!(proxy.requests().is_empty());
}
