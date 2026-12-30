//! The stream of events an open page follows, read as a test needs it: up to an event by its name,
//! from when the page server follows the files, and up to a change that says what a test expects.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{BRANCH, Yard};
use crate::common::served::Served;

/// Reads the stream until an event named `name` arrives, and says whether one did.
pub fn stream_until(reader: &mut impl BufRead, name: &str) -> bool {
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return false,
            Ok(_) if line.trim_end() == format!("event: {name}") => return true,
            Ok(_) => {}
        }
    }
}

/// The page's stream, once `served` follows `yard`'s files: its first look only takes note of them
/// as they are, so new files are put beside the session files of the Yard Log of [`BRANCH`] until
/// the server tells of one. Without the extension `.yaml`, `loft` reads none as a session's.
pub fn followed_stream(yard: &Yard, served: &Served) -> BufReader<TcpStream> {
    let port = served.port;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let request = format!("GET /api/stream HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let wait = Some(Duration::from_millis(300));
    stream.set_read_timeout(wait).unwrap();
    let mut reader = BufReader::new(stream);
    assert!((0..100).any(|_| stream_until(&mut reader, "hello")));
    let tokens = yard.folder(BRANCH).join("tokens");
    fs::create_dir_all(&tokens).unwrap();
    let told = (0..100).any(|n| {
        fs::File::create(tokens.join(format!("probe-{n}"))).unwrap();
        stream_until(&mut reader, "change")
    });
    assert!(told, "the page server told of none of 100 new files");
    reader
}

/// Reads the stream until a change whose data is `wanted` arrives, for `limit` in all, and gives
/// that data: changes left over from the files of [`followed_stream`] may come first.
pub fn expect_change(
    reader: &mut BufReader<TcpStream>,
    limit: Duration,
    wanted: impl Fn(&Value) -> bool,
) -> Value {
    let none = format!("no such change within {} seconds", limit.as_secs());
    let deadline = Instant::now() + limit;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "{none}");
        reader.get_ref().set_read_timeout(Some(left)).unwrap();
        let mut line = String::new();
        let read = reader.read_line(&mut line);
        assert!(matches!(read, Ok(1..)), "{none}");
        if let Some(data) = line.strip_prefix("data: ") {
            let change = serde_json::from_str(data).unwrap();
            if wanted(&change) {
                return change;
            }
        }
    }
}

/// Whether `change` names the Yard Log of `branch` as changed in its own files, and not only in
/// those its sessions keep.
pub fn names_log(change: &Value, branch: &str) -> bool {
    let mut logs = change["logs"].as_array().into_iter().flatten();
    logs.any(|log| log["branch"] == branch && log["log"] == true)
}
