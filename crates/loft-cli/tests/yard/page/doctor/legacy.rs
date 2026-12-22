//! A legacy registration has only the public version to compare with the listener.
use super::{check, doctor, report};
use crate::common::{Scratch, remote::Always, stdout};
use loft_ports::lock;
use serde_json::json;
use software_plant::http::{Answer, Request, Responder, Response, Server};
use std::fs;
use std::path::PathBuf;

fn listener(reply: impl Responder) -> (Server, u16) {
    let server = Server::start(reply);
    let port = server.url().rsplit_once(':').unwrap().1.parse().unwrap();
    (server, port)
}

fn version(version: &str) -> Response {
    Response::json(200, &json!({"loft": version, "protocol": 4}))
}

#[test]
fn a_different_version_on_a_legacy_port_identifies_an_unrelated_listener() {
    let scratch = Scratch::empty();
    let (server, port) = listener(Always(version("2.3.0")));
    let home = scratch.home().join(".yard");
    let _held = lock::lock(&home.join("server.lock")).unwrap();
    let record = json!({"port":port,"version":"2.2.0"}).to_string();
    fs::write(home.join("server.json"), &record).unwrap();
    fs::write(home.join("token"), "private-token").unwrap();
    let history = json!([{"first":3,"last":3,"port":port,"count":1,
        "version":"2.2.0","category":"bind","outcome":"error","operation":"start"}]);
    fs::write(home.join("server-history.json"), history.to_string()).unwrap();

    let doc = report(doctor(&scratch, port), true);
    let row = check(&doc, "server");
    assert_eq!(row["state"], "occupied");
    assert_eq!(row["fault"], true);
    assert!(
        row["detail"]
            .as_str()
            .unwrap()
            .contains("Check the home and port")
    );
    assert_eq!(check(&doc, "history")["state"], "recorded");
    assert!(!doc.to_string().contains("loft yard start"));

    fs::write(home.join("paused.json"), "{}").unwrap();
    let text = doctor(&scratch, port).output().unwrap();
    assert_eq!(text.status.code(), Some(1));
    assert!(stdout(&text).contains("! server [occupied]"));
    assert!(stdout(&text).contains(row["detail"].as_str().unwrap()));
    assert!(stdout(&text).contains("Resolve any port conflict"));
    assert_eq!(
        fs::read_to_string(home.join("server.json")).unwrap(),
        record
    );
    assert!(!home.join("stop.json").exists());
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    for request in requests {
        assert_eq!(request.method, "GET");
        assert_eq!(request.path, "/api/version");
        assert!(request.header("Authorization").is_none());
    }
}

#[test]
fn a_matching_version_leaves_a_legacy_listener_unverified() {
    let scratch = Scratch::empty();
    let (_server, port) = listener(Always(version("2.2.0")));
    let home = scratch.home().join(".yard");
    let _held = lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"port":port,"version":"2.2.0"}).to_string(),
    )
    .unwrap();
    let doc = report(doctor(&scratch, port), false);
    let row = check(&doc, "server");
    assert_eq!(row["state"], "legacy");
    assert!(
        row["detail"]
            .as_str()
            .unwrap()
            .contains("without instance verification")
    );
}

#[test]
fn unreadable_legacy_versions_do_not_establish_a_mismatch() {
    let scratch = Scratch::empty();
    let (server, port) = listener(Always(version("2.3.0")));
    let home = scratch.home().join(".yard");
    let _held = lock::lock(&home.join("server.lock")).unwrap();
    for (record, state) in [
        (json!({"port":port}), "starting"),
        (json!({"port":port,"version":42}), "starting"),
        (json!({"port":port,"version":"PRIVATE"}), "unknown"),
    ] {
        fs::write(home.join("server.json"), record.to_string()).unwrap();
        let doc = report(doctor(&scratch, port), false);
        assert_eq!(check(&doc, "registration")["state"], "unknown");
        assert_eq!(check(&doc, "server")["state"], state);
        if state == "unknown" {
            assert!(
                check(&doc, "server")["detail"]
                    .as_str()
                    .unwrap()
                    .contains("registered version")
            );
        }
        assert!(!doc.to_string().contains("PRIVATE"));
    }
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn a_legacy_probe_distinguishes_unavailable_evidence_from_an_unrelated_response() {
    let scratch = Scratch::empty();
    let home = scratch.home().join(".yard");
    let _held = lock::lock(&home.join("server.lock")).unwrap();
    for (status, registered, state, fault) in [
        (503, "2.2.0", "unknown", false),
        (503, "PRIVATE", "unknown", false),
        (200, "2.2.0", "occupied", true),
    ] {
        let (_server, port) = listener(Always(Response::json(status, &json!({}))));
        fs::write(
            home.join("server.json"),
            json!({"port":port,"version":registered}).to_string(),
        )
        .unwrap();
        let doc = report(doctor(&scratch, port), fault);
        let row = check(&doc, "server");
        assert_eq!(row["state"], state);
        if status == 503 {
            assert!(row["detail"].as_str().unwrap().contains("Retry"), "{row}");
        }
    }
}

#[test]
fn a_registration_change_during_a_legacy_probe_leaves_the_listener_unknown() {
    struct Replacement(PathBuf);
    impl Responder for Replacement {
        fn answer(&mut self, _: &Request) -> Answer {
            let mut record: serde_json::Value =
                serde_json::from_slice(&fs::read(&self.0).unwrap()).unwrap();
            record["version"] = json!("2.3.0");
            record["instance"] = json!("replacement");
            fs::write(&self.0, record.to_string()).unwrap();
            version("2.3.0").into()
        }
    }

    let scratch = Scratch::empty();
    let home = scratch.home().join(".yard");
    let _held = lock::lock(&home.join("server.lock")).unwrap();
    let path = home.join("server.json");
    let (server, port) = listener(Replacement(path.clone()));
    fs::write(path, json!({"port":port,"version":"2.2.0"}).to_string()).unwrap();
    let doc = report(doctor(&scratch, port), false);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(check(&doc, "server")["state"], "unknown");
}
