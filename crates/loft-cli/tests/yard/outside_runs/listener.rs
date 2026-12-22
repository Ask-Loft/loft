//! A listener on the registered port that inspects the recorder's probes and
//! controls when the page server's lock becomes free.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Child, Output};
use std::time::{Duration, Instant};

use hmac::{Hmac, Mac};
use serde_json::{Value, json};

use super::{counts, input, request, run_of};
use crate::common::eventually;
use crate::common::yard::Yard;

pub(super) const TOKEN: &str = "private-token";

/// The only probe the listener on the registered port expects.
pub(super) enum Listener<'a> {
    Version(&'a str),
    Health { version: &'a str, instance: &'a str },
    PublicHealth { version: &'a str, instance: &'a str },
    NoProof { version: &'a str, instance: &'a str },
    Unavailable,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Expect {
    Retry,
    ReleaseBeforeReply,
    Refusal,
}

impl Listener<'_> {
    fn answer(&self, request: &str) -> (&'static str, Value) {
        if let Self::Version(version) = self {
            assert!(request.starts_with("GET /api/version "));
            return ("200 OK", json!({"loft": version, "protocol": 4}));
        }
        assert!(request.starts_with("GET /api/health "));
        let challenge = request
            .lines()
            .find_map(|line| line.strip_prefix("Yard-Challenge: "));
        if let Self::PublicHealth { version, instance } = self {
            assert!(challenge.is_none());
            return ("200 OK", json!({"instance": instance, "version": version}));
        }
        let challenge = challenge.expect("a proof was requested");
        if let Self::NoProof { version, instance } = self {
            return ("200 OK", json!({"instance": instance, "version": version}));
        }
        let Self::Health { version, instance } = self else {
            return ("503 Service Unavailable", Value::Null);
        };
        let mut proof = Hmac::<sha2::Sha256>::new_from_slice(TOKEN.as_bytes()).unwrap();
        proof.update(format!("yard-health-v1\0{instance}\0{challenge}").as_bytes());
        let proof = format!("{:x}", proof.finalize().into_bytes());
        (
            "200 OK",
            json!({"instance": instance, "version": version, "proof": proof}),
        )
    }

    /// Release the lock during the indicated probe, or keep it held for a refusal.
    pub(super) fn record(
        self,
        yard: &Yard,
        registered: &str,
        instance: Option<&str>,
        token: Option<&str>,
        expect: Expect,
    ) -> Output {
        let home = yard.scratch.home().join(".yard");
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
        let mut named = json!({"version": registered, "port": socket.local_addr().unwrap().port()});
        if let Some(id) = instance {
            named["instance"] = json!(id);
        }
        fs::write(home.join("server.json"), named.to_string()).unwrap();
        if let Some(token) = token {
            fs::write(home.join("token"), token).unwrap();
        }
        let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
        let started = Instant::now();
        let mut child = yard.spawn_with(
            &["usage", "--input", &input(yard, &run)],
            &[("LOFT_CLOCK", "passing")],
        );
        if expect == Expect::ReleaseBeforeReply {
            assert!(self.probe(&socket, &mut child, || drop(held)));
        } else {
            assert!(self.probe(&socket, &mut child, || {}));
            if expect == Expect::Retry {
                assert!(self.probe(&socket, &mut child, || drop(held)));
            }
        }
        // The first valid answer must suffice unless the probe could have
        // expired while the fixture was descheduled. Inspect queued retries too.
        let could_expire = started.elapsed() >= Duration::from_secs(1);
        while self.probe(&socket, &mut child, || {}) {
            assert!(
                expect != Expect::Refusal || could_expire,
                "probed a matching older server again"
            );
        }
        child.wait_with_output().unwrap()
    }

    fn probe(&self, socket: &TcpListener, child: &mut Child, before_reply: impl FnOnce()) -> bool {
        let mut peer = None;
        assert!(eventually(|| {
            let exited = child.try_wait().unwrap().is_some();
            peer = match socket.accept() {
                Ok(pair) => Some(pair),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => None,
                Err(e) => panic!("accept: {e}"),
            };
            peer.is_some() || exited
        }));
        let Some((mut stream, _)) = peer else {
            return false;
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut request = String::new();
        let mut reader = BufReader::new(&stream);
        while !request.ends_with("\r\n\r\n") {
            assert_ne!(reader.read_line(&mut request).unwrap(), 0);
        }
        assert!(!request.contains(TOKEN) && !request.contains("Authorization"));
        assert!(!request.contains("wrong-token"));
        assert_eq!(reader.buffer(), b"");
        let (status, reply) = self.answer(&request);
        let reply = reply.to_string();
        before_reply();
        let response = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{reply}",
            reply.len()
        );
        match response.and_then(|()| stream.read(&mut [0])) {
            Ok(n) => assert_eq!(n, 0, "data after probe"),
            Err(error) => assert!(matches!(
                error.kind(),
                io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
            )),
        }
        true
    }
}
