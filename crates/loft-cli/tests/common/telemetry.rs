//! What the telemetry tests share: runs of `loft` with telemetry on, sending to the Software
//! Plant's collector simulator, and the events it received; and the switches that keep every other
//! run from the network.

use std::fs;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use software_plant::http::Request;
use software_plant::{Clock, Collector, GitScenario};

use crate::common::{EPOCH, Scratch, schema};

/// The schema every event follows.
pub const EVENT_SCHEMA: &str = crate::schema_json!("telemetry-event");

/// Switches telemetry and the update check off for `command` and points both services at a
/// closed port on the loopback interface, as `.cargo/config.toml` does for every process Cargo
/// starts. A test that clears the environment calls it again, since clearing removes them too.
pub fn offline(command: &mut Command) -> &mut Command {
    command
        .env("LOFT_TELEMETRY", "off")
        .env("LOFT_UPDATE_CHECK", "off")
        .env("LOFT_TELEMETRY_ENDPOINT", CLOSED)
        .env("LOFT_UPDATE_ENDPOINT", CLOSED)
}

/// An address on the loopback interface where nothing listens.
pub const CLOSED: &str = "http://127.0.0.1:9";

/// The variables that name a proxy, which would carry a run's requests away from the loopback
/// interface: [`isolate`](crate::common::isolate) removes them, so that no proxy is named.
pub const PROXIES: [&str; 8] = [
    "ALL_PROXY",
    "all_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "NO_PROXY",
    "no_proxy",
];

/// The HTTP client a contract suite sends its scenarios with: an error status is an answer, not
/// a failure, and no scenario waits longer than ten seconds.
pub fn client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into()
}

/// The time the network client gives a run's requests, after which it drops them without a word:
/// `LIMIT` in `src/machine/network.rs`.
pub const LIMIT: Duration = Duration::from_millis(500);

/// The most runs a test makes to see one request arrive.
pub const RUNS: usize = 5;

/// Makes `run` until `received` finds in what it gives that a request arrived, at most [`RUNS`]
/// times, and gives the last. A busy machine can hold a run past [`LIMIT`], and `loft` then
/// drops its request, so only a run that lasted that long is made again: one that ended sooner
/// had the time to send and did not. `run` starts a service of its own each time, so what one
/// run sent is never counted with another's.
pub fn until_received<T>(run: impl Fn() -> T, received: impl Fn(&T) -> bool) -> T {
    let mut made = 0;
    loop {
        let started = Instant::now();
        let given = run();
        made += 1;
        if made == RUNS || received(&given) || started.elapsed() < LIMIT {
            return given;
        }
    }
}

/// A run and what the collector received from it.
pub struct Sent {
    pub output: Output,
    /// Every request, whether or not it held an event the collector accepted.
    pub requests: Vec<Request>,
    pub events: Vec<Value>,
}

impl Sent {
    /// The run that gave `output`, the only one to send to `collector`.
    pub fn of(output: Output, collector: &Collector) -> Self {
        Self {
            output,
            requests: collector.requests(),
            events: events(collector),
        }
    }
}

/// What `run` gives, sending to the collector `start` starts, with that collector, made again as
/// [`until_received`] says while it received nothing.
pub fn received_by<T>(
    start: impl Fn() -> Collector,
    run: impl Fn(&Collector) -> T,
) -> (T, Collector) {
    until_received(
        || {
            let collector = start();
            (run(&collector), collector)
        },
        |(_, collector)| !collector.requests().is_empty(),
    )
}

/// The run `run` makes, sending to an accepting collector, as [`received_by`] makes it.
pub fn sent_by(run: impl Fn(&Collector) -> Output) -> Sent {
    let (output, collector) = received_by(Collector::accepting, run);
    Sent::of(output, &collector)
}

/// Switches telemetry on for `command`, as when `LOFT_TELEMETRY` is unset, and points it at
/// `address`.
pub fn sending<'a>(command: &'a mut Command, address: &str) -> &'a mut Command {
    command
        .env_remove("LOFT_TELEMETRY")
        .env("LOFT_TELEMETRY_ENDPOINT", address)
}

/// Switches the update check on for `command`, as when `LOFT_UPDATE_CHECK` is unset, and points
/// it at the release feed at `address`.
pub fn asking<'a>(command: &'a mut Command, address: &str) -> &'a mut Command {
    command
        .env_remove("LOFT_UPDATE_CHECK")
        .env("LOFT_UPDATE_ENDPOINT", address)
}

/// Records that the notice was printed for the user of `scratch`, so that a run prints none.
pub fn seen(scratch: &Scratch) {
    let mut kept = scratch.setting("telemetry.json");
    kept["noticeShown"] = json!(true);
    fs::create_dir_all(scratch.config()).unwrap();
    fs::write(scratch.config().join("telemetry.json"), kept.to_string()).unwrap();
}

/// A switched concern as its tests run it: its variable, its subcommand and its schema.
pub struct Concern {
    pub variable: &'static str,
    pub command: &'static str,
    pub schema: &'static str,
}

/// Telemetry: `LOFT_TELEMETRY` and `loft telemetry`.
pub const TELEMETRY: Concern = Concern {
    variable: "LOFT_TELEMETRY",
    command: "telemetry",
    schema: crate::schema_json!("telemetry"),
};

/// The update check: `LOFT_UPDATE_CHECK` and `loft update-check`.
pub const UPDATE_CHECK: Concern = Concern {
    variable: "LOFT_UPDATE_CHECK",
    command: "update-check",
    schema: crate::schema_json!("update-check"),
};

impl Concern {
    /// Runs `loft <command> <args>` with the concern's variable set to `variable`, or unset.
    pub fn run(&self, scratch: &Scratch, variable: Option<&str>, args: &[&str]) -> Output {
        let mut command = scratch.command(None, &Clock::fixed(EPOCH));
        match variable {
            Some(value) => command.env(self.variable, value),
            None => command.env_remove(self.variable),
        };
        command.arg(self.command).args(args).output().unwrap()
    }

    /// The JSON document of `loft <command> <action> --format json`, checked against the
    /// concern's schema.
    pub fn report(&self, scratch: &Scratch, variable: Option<&str>, action: &str) -> Value {
        let output = self.run(scratch, variable, &[action, "--format", "json"]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        schema::conforming(&output.stdout, self.schema)
    }
}

/// The state a report gives: its outcome and what decided it.
pub fn state(document: &Value) -> (&str, &str) {
    (
        document["outcome"].as_str().unwrap(),
        document["decidedBy"].as_str().unwrap(),
    )
}

/// The `loft` command in `scratch` at [`EPOCH`], with git answering from `git` if given, and
/// telemetry on and sending to `collector`.
pub fn command(scratch: &Scratch, git: Option<&GitScenario>, collector: &Collector) -> Command {
    let mut command = scratch.command(git, &Clock::fixed(EPOCH));
    sending(&mut command, &collector.url());
    command
}

/// The first run of `loft check` of a user and in a checkout, the one that prints the notice and
/// draws the tokens, with its directory and its collector. A run made again has a user and a
/// checkout of its own, since a second run would find what the first had kept.
pub fn first_check(git: Option<&GitScenario>) -> (Scratch, Sent, Collector) {
    let ((scratch, output), collector) = received_by(Collector::accepting, |collector| {
        let scratch = Scratch::with_reading_list();
        let output = command(&scratch, git, collector)
            .arg("check")
            .output()
            .unwrap();
        (scratch, output)
    });
    let sent = Sent::of(output, &collector);
    (scratch, sent, collector)
}

/// Runs `loft <args>`, a command that sends an event, with telemetry on and the notice already
/// printed, and gives what an accepting collector received, as [`sent_by`] does.
pub fn sent(scratch: &Scratch, args: &[&str], git: Option<&GitScenario>) -> Sent {
    sent_with(scratch, args, git, &[])
}

/// [`sent`], with each of `variables` set.
pub fn sent_with(
    scratch: &Scratch,
    args: &[&str],
    git: Option<&GitScenario>,
    variables: &[(&str, &str)],
) -> Sent {
    seen(scratch);
    sent_by(|collector| {
        command(scratch, git, collector)
            .envs(variables.iter().copied())
            .args(args)
            .output()
            .unwrap()
    })
}

/// The events `collector` accepted, each parsed.
pub fn events(collector: &Collector) -> Vec<Value> {
    collector
        .events()
        .iter()
        .map(|bytes| serde_json::from_slice(bytes).unwrap())
        .collect()
}

/// The one event of a run, which made no other request.
pub fn the_event(sent: &Sent) -> &Value {
    assert_eq!(sent.requests.len(), 1, "{:?}", sent.output);
    assert_eq!(sent.events.len(), 1, "{:?}", sent.output);
    &sent.events[0]
}
