//! The order of a run's work: the command's whole output first, then the telemetry notice where
//! one is due, and only then a request to the collector or to GitHub. Each test holds the request
//! open at a silent service and reads what the run had written by the time the request arrived.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::JoinHandle;
use std::time::Duration;

use software_plant::{Clock, Collector, ReleaseFeed};

use crate::common::telemetry::{asking, command, seen, until_received};
use crate::common::{EPOCH, Scratch, eventually};

/// What a run had written when a service first counted its request, and all it wrote.
struct Observed {
    stdout_then: String,
    stderr_then: String,
    stdout: String,
}

/// Collects everything `pipe` yields into a buffer shared with the test.
fn collect(mut pipe: impl Read + Send + 'static) -> (Arc<Mutex<Vec<u8>>>, JoinHandle<()>) {
    let buffer = Arc::new(Mutex::new(Vec::new()));
    let filled = Arc::clone(&buffer);
    let reader = thread::spawn(move || {
        let mut chunk = [0; 4096];
        while let Ok(read) = pipe.read(&mut chunk) {
            if read == 0 {
                break;
            }
            filled.lock().unwrap().extend_from_slice(&chunk[..read]);
        }
    });
    (buffer, reader)
}

fn text(buffer: &Mutex<Vec<u8>>) -> String {
    String::from_utf8(buffer.lock().unwrap().clone()).unwrap()
}

/// Runs `command`, whose services never answer, and gives what it had written when `asked`
/// first counted a request. A silent service holds the run until the network client's time
/// limit, so the readers are given a moment to take what the run wrote before it asked; what it
/// writes in that moment would be counted as written before. Gives nothing where the run had
/// ended by then, since what it wrote before it asked can no longer be told from the rest.
fn observe(command: &mut Command, asked: impl Fn() -> usize) -> Option<Observed> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    let (stdout, out_reader) = collect(child.stdout.take().unwrap());
    let (stderr, err_reader) = collect(child.stderr.take().unwrap());
    assert!(
        eventually(|| asked() > 0 || child.try_wait().unwrap().is_some()),
        "the run neither asked nor ended"
    );
    if child.try_wait().unwrap().is_some() {
        return None;
    }
    thread::sleep(Duration::from_millis(100));
    let (stdout_then, stderr_then) = (text(&stdout), text(&stderr));
    if child.try_wait().unwrap().is_some() {
        return None;
    }
    child.wait().unwrap();
    out_reader.join().unwrap();
    err_reader.join().unwrap();
    Some(Observed {
        stdout_then,
        stderr_then,
        stdout: text(&stdout),
    })
}

/// What `run` observes of a run its request still held, made again as [`until_received`] says.
fn observed(run: impl Fn() -> Option<Observed>) -> Observed {
    until_received(run, Option::is_some).expect("no run was held by its request")
}

#[test]
fn the_event_is_sent_after_the_command_has_written_its_output() {
    let scratch = Scratch::with_reading_list();
    seen(&scratch);
    let observed = observed(|| {
        let collector = Collector::silent();
        let mut command = command(&scratch, None, &collector);
        observe(command.args(["find", "shelf"]), || {
            collector.requests().len()
        })
    });
    assert_ne!(observed.stdout, "");
    assert_eq!(observed.stdout_then, observed.stdout);
}

#[test]
fn the_notice_is_printed_before_the_event_is_sent() {
    // Only the first run of a user prints the notice, so each run has a user of its own.
    let observed = observed(|| {
        let scratch = Scratch::with_reading_list();
        let collector = Collector::silent();
        let mut command = command(&scratch, None, &collector);
        observe(command.arg("check"), || collector.requests().len())
    });
    assert!(
        observed.stderr_then.contains("telemetry is on"),
        "{}",
        observed.stderr_then
    );
}

#[test]
fn github_is_asked_after_the_command_has_written_its_output() {
    let scratch = Scratch::with_reading_list();
    let observed = observed(|| {
        let feed = ReleaseFeed::silent();
        let mut command = scratch.command(None, &Clock::fixed(EPOCH));
        asking(&mut command, &feed.url()).args(["find", "shelf"]);
        observe(&mut command, || feed.requests().len())
    });
    assert_ne!(observed.stdout, "");
    assert_eq!(observed.stdout_then, observed.stdout);
}
