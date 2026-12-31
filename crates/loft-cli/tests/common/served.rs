//! A page server run by `loft yard serve` for a test, in front of the git simulator, and a small
//! HTTP client that speaks to it over the loopback interface, or at another address of the
//! machine. The client lives in the tests, not in `loft`, which opens no connection of its own but
//! through its network client.

use std::cell::RefCell;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::ops::Range;
use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc;
use std::time::Duration;
use std::{fs, thread};

use serde_json::Value;
use software_plant::Clock;

use crate::common::yard::Yard;
use crate::common::{EPOCH, schema, within, workspace};

pub const LOOPBACK: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// Above Yard's ports and below the default ephemeral ranges on Linux, macOS and Windows.
const TEST_PORTS: Range<u16> = 20_000..30_000;

/// A loopback UDP socket reserves the number across tests while leaving TCP free for the server.
/// Release claims when the test thread exits so a shared runner won't exhaust its descriptors.
pub fn free_port() -> u16 {
    occupied_port().1
}

/// Dropping the listener frees TCP for a retry while the test keeps its claim.
pub fn occupied_port() -> (TcpListener, u16) {
    let offset = getrandom::u32().unwrap() % u32::from(TEST_PORTS.end - TEST_PORTS.start);
    claim_from(TEST_PORTS.start + u16::try_from(offset).unwrap())
}

fn claim_from(first: u16) -> (TcpListener, u16) {
    thread_local! {
        static CLAIMS: RefCell<Vec<UdpSocket>> = const { RefCell::new(Vec::new()) };
    }
    for port in (first..TEST_PORTS.end).chain(TEST_PORTS.start..first) {
        match claim_port(port) {
            Ok((claim, listener)) => {
                CLAIMS.with_borrow_mut(|claims| claims.push(claim));
                return (listener, port);
            }
            Err(error) if busy(&error) => {}
            Err(error) => panic!("cannot check test port {port}: {error}"),
        }
    }
    panic!("no free test port in {TEST_PORTS:?}")
}

fn busy(error: &io::Error) -> bool {
    // Winsock can report WSAEACCES for an exclusively held or excluded port.
    error.kind() == io::ErrorKind::AddrInUse
        || (cfg!(windows) && error.kind() == io::ErrorKind::PermissionDenied)
}

fn claim_port(port: u16) -> io::Result<(UdpSocket, TcpListener)> {
    let address = SocketAddr::new(LOOPBACK, port);
    let claim = UdpSocket::bind(address)?;
    // On macOS a specific bind can coexist with a wildcard listener. Check without listening.
    #[cfg(unix)]
    {
        use socket2::{Domain, Socket, Type};
        let probe = Socket::new(Domain::IPV4, Type::STREAM, None)?;
        probe.set_reuse_address(true)?;
        probe.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
    }
    // Some tests add --listen ::1. An unavailable IPv6 stack is fine.
    if let Err(error) = TcpListener::bind(("::1", port))
        && busy(&error)
    {
        return Err(error);
    }
    Ok((claim, TcpListener::bind(address)?))
}

#[test]
fn a_second_test_cannot_claim_the_port_before_the_page_server_starts() {
    let yard = Yard::new();
    let port = free_port();
    assert!((20_000..30_000).contains(&port));
    let other = claim_from(port).1;
    assert_ne!(other, port);
    let server = Served::start_on(&yard, port, &[]);
    let second = Yard::new();
    let another = Served::start_on(&second, other, &[]);
    assert_eq!(server.get("/").status, 200);
    assert_eq!(another.get("/").status, 200);
}

#[test]
fn a_port_taken_after_selection_is_reported_by_serve_and_skipped_by_the_next_test() {
    let yard = Yard::new();
    let take_after_pick = || {
        let port = free_port();
        (TcpListener::bind((LOOPBACK, port)).unwrap(), port)
    };
    let (_other, port) = thread::spawn(take_after_pick).join().unwrap();
    // The test thread released its claim even though the TCP listener outlived it.
    let released = || UdpSocket::bind((LOOPBACK, port)).is_ok();
    assert!(within(Duration::from_secs(1), released));
    let output = yard.run(&["serve", "--port", &port.to_string()]);
    assert_eq!(output.status.code(), Some(1));
    let failed = crate::common::yard::document("serve", &output);
    let error = &failed["errors"][0];
    assert_eq!(error["kind"], "port");
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains(&format!("port {port} is held by another program"))
    );

    let next = claim_from(port).1;
    assert_ne!(next, port);
}

/// A UDP socket's `connect` only picks the route, so no packet leaves the machine to learn the
/// address it would use.
pub fn machine_address() -> IpAddr {
    let socket = UdpSocket::bind("0.0.0.0:0").unwrap();
    socket
        .connect("192.0.2.1:9")
        .expect("the machine has a route beside the loopback interface");
    let address = socket.local_addr().unwrap().ip();
    assert!(
        !address.is_loopback() && !address.is_unspecified(),
        "the machine has no address besides the loopback interface: {address}"
    );
    address
}

/// A running page server, stopped when the test drops it.
pub struct Served {
    pub child: Child,
    pub port: u16,
    pub home: PathBuf,
    /// The document `loft yard serve` printed once it served.
    pub started: Value,
}

/// A response: its status, its head and its body.
pub struct Reply {
    pub status: u16,
    pub head: String,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&self.body)))
    }
}

/// The first line `child` prints on its standard output, as JSON, within 10 seconds.
pub fn first_document(child: &mut Child) -> Value {
    let stdout = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send(line);
    });
    let Ok(line) = receiver.recv_timeout(Duration::from_secs(10)) else {
        let _ = child.kill();
        panic!("`loft yard serve` printed nothing within 10 seconds");
    };
    serde_json::from_str(&line).unwrap_or_else(|_| panic!("not a document: {line:?}"))
}

impl Served {
    /// Starts `loft yard serve` on a free port in `yard`'s tree, with `extra` arguments, and waits
    /// until it serves.
    pub fn start(yard: &Yard, extra: &[&str]) -> Self {
        Self::start_on(yard, free_port(), extra)
    }

    /// Starts `loft yard serve` on `port`.
    pub fn start_on(yard: &Yard, port: u16, extra: &[&str]) -> Self {
        Self::start_with(yard, port, &[], extra)
    }

    /// Starts `loft yard serve` on `port`, with `variables` set in its environment.
    pub fn start_with(yard: &Yard, port: u16, variables: &[(&str, &str)], extra: &[&str]) -> Self {
        let port_text = port.to_string();
        let mut args = vec!["serve", "--port", &port_text];
        args.extend_from_slice(extra);
        Self::of(yard.spawn_with(&args, variables), port, yard.scratch.home())
    }

    /// The page server `child` runs on `port`, once it serves.
    pub fn of(mut child: Child, port: u16, home: PathBuf) -> Self {
        let started = first_document(&mut child);
        assert_eq!(started["outcome"], "serving", "{started}");
        Self {
            child,
            port,
            home,
            started,
        }
    }

    /// The control token the page server keeps in `~/.yard/token`.
    pub fn token(&self) -> String {
        fs::read_to_string(self.home.join(".yard/token")).unwrap()
    }

    /// Sends `request`, whose head is complete but for its end, and reads the whole response.
    pub fn send(&self, head: &str, body: &[u8]) -> Reply {
        self.send_at(LOOPBACK, head, body)
    }

    pub fn takes_at(&self, address: IpAddr) -> bool {
        TcpStream::connect_timeout(&SocketAddr::new(address, self.port), Duration::from_secs(5))
            .is_ok()
    }

    pub fn version_at(&self, address: IpAddr) -> Reply {
        let host = SocketAddr::new(address, self.port);
        self.send_at(
            address,
            &format!("GET /api/version HTTP/1.1\r\nhost: {host}\r\n"),
            b"",
        )
    }

    pub fn send_at(&self, address: IpAddr, head: &str, body: &[u8]) -> Reply {
        let mut stream = TcpStream::connect((address, self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let request = format!(
            "{head}content-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        stream.write_all(body).unwrap();
        let mut whole = Vec::new();
        stream.read_to_end(&mut whole).unwrap();
        reply(&whole)
    }

    /// `GET path`, addressed to the page server.
    pub fn get(&self, path: &str) -> Reply {
        self.send(
            &format!("GET {path} HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n", self.port),
            b"",
        )
    }

    /// The stream of changes, asked for as an open page does and not yet read; each read of it
    /// is given up after `limit`.
    pub fn stream(&self, limit: Duration) -> BufReader<TcpStream> {
        let mut stream = TcpStream::connect((LOOPBACK, self.port)).unwrap();
        let request = format!(
            "GET /api/stream HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n\r\n",
            self.port
        );
        stream.write_all(request.as_bytes()).unwrap();
        stream.set_read_timeout(Some(limit)).unwrap();
        BufReader::new(stream)
    }

    /// `POST path` with `body` and the control token, as the mod sends it.
    pub fn post_as_mod(&self, path: &str, body: &Value) -> Reply {
        let head = format!(
            "POST {path} HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {}\r\n",
            self.port,
            self.token()
        );
        self.send(&head, body.to_string().as_bytes())
    }

    /// `POST path` with `body`, from the page the page server served.
    pub fn post_as_page(&self, path: &str, body: &Value) -> Reply {
        let head = format!(
            "POST {path} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\norigin: http://127.0.0.1:{port}\r\n",
            port = self.port
        );
        self.send(&head, body.to_string().as_bytes())
    }

    /// Waits up to `limit` for the page server's process to end, and says whether it did.
    pub fn ends_within(&mut self, limit: Duration) -> bool {
        within(limit, || self.child.try_wait().unwrap().is_some())
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn reply(whole: &[u8]) -> Reply {
    let split = whole
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or_else(|| panic!("no head in {:?}", String::from_utf8_lossy(whole)));
    let head = String::from_utf8_lossy(&whole[..split]).into_owned();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap();
    Reply {
        status,
        head,
        body: whole[split + 4..].to_vec(),
    }
}

/// `session` is heard `seconds` after [`EPOCH`], as its adapter joins the page server.
pub fn hear(yard: &mut Yard, session: &str, seconds: u64) {
    yard.clock = Clock::fixed(EPOCH + seconds);
    drop(Served::start(yard, &["--session", session]));
}

/// What a page server lists of `yard`'s only tree, under `kind`: its first Yard Log there.
pub fn listed(yard: &Yard, kind: &str) -> Value {
    let served = Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let listing = served.get("/api/trees").json();
    let entry = listing["repositories"][0]["trees"][0][kind][0].clone();
    assert!(entry.is_object(), "{listing}");
    entry
}

/// `yard`'s Yard Log of `branch` as the page reads it from `served`, held to the read schema.
pub fn log_of(yard: &Yard, served: &Served, branch: &str) -> Value {
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    log_at(served, &tree, branch)
}

/// [`log_of`], of the worktree whose top is `tree`.
pub fn log_at(served: &Served, tree: &str, branch: &str) -> Value {
    let reply = served.get(&format!("/api/log?tree={tree}&branch={branch}"));
    let schema = fs::read_to_string(workspace().join("schemas/yard-read.json")).unwrap();
    schema::conforming(&reply.body, &schema)
}
