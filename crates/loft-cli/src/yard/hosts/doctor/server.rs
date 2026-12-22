//! Separate lock ownership from a response on the recorded port.
use super::{Report, safe_version};
use crate::machine::{network::local_stream, yard_connection::LocalServer};
use crate::yard::{page, serve};
use loft_ports::lock;
use serde_json::Value;
use std::time::Duration;
use yardlog_store::home::{Home, HomeFile};

const PROBE: Duration = Duration::from_secs(1);

pub(super) fn inspect(report: &mut Report, home: &Home, port: u16) {
    let paused = serve::automatic_starts_paused(home).ok();
    if paused.is_none() {
        report.unknown("pause");
    }
    if paused == Some(true) {
        report.note(
            "pause",
            "stopped",
            "Automatic starts are paused. Resolve any port conflict before running loft yard start to resume.",
        );
    }
    let state = server(report, home, port, paused == Some(true));
    if state.is_none() {
        report.unknown("server");
    }
    match serve::recent_history(home) {
        None => report.unknown("history"),
        Some((_, summary)) if summary.is_empty() => {
            report.note("history", "empty", "No recent startup records.");
        }
        Some((true, summary)) if paused == Some(false) && state == Some(State::Offline) => {
            report.fault(
                "history",
                "failed",
                format!("{summary} Check the port and home permissions, then run loft yard start."),
            );
        }
        Some((_, summary)) => report.note("history", "recorded", summary),
    }
}

#[derive(PartialEq, Eq)]
enum State {
    Offline,
    Other,
}

fn registration(report: &mut Report, home: &Home) -> Option<bool> {
    let bytes = match home.read(HomeFile::Server) {
        Ok(None) => return Some(false),
        Ok(Some(bytes)) => bytes,
        Err(_) => {
            report.unknown("registration");
            return None;
        }
    };
    let Ok(record) = serde_json::from_slice::<serde_json::Map<String, Value>>(&bytes) else {
        report.unknown("registration");
        return None;
    };
    if let Some(version) = record
        .get("version")
        .and_then(Value::as_str)
        .and_then(safe_version)
    {
        report.note(
            "registration",
            "recorded",
            format!("Registered Loft {version}."),
        );
        if record.get("instance").and_then(Value::as_str).is_none() && record.contains_key("port") {
            let message =
                "An older binary can restart Yard despite a stop. Update Loft in every launcher.";
            report.note("legacy", "warning", message);
        }
    } else {
        report.unknown("registration");
    }
    if let Some(port) = record
        .get("port")
        .and_then(Value::as_u64)
        .and_then(|n| u16::try_from(n).ok())
        .filter(|p| *p > 0)
    {
        report.note(
            "registered-port",
            "recorded",
            format!("Last registered port {port}."),
        );
    }
    listeners(report, record.get("listen"));
    Some(true)
}

fn server(report: &mut Report, home: &Home, port: u16, paused: bool) -> Option<State> {
    let owner = lock::is_held(&home.dir().join(page::SERVER_LOCK)).ok();
    if let Some(held) = owner {
        report.note(
            "server-lock",
            if held { "held" } else { "free" },
            "Yard page server lock.",
        );
    } else {
        report.unknown("server-lock");
    }
    let registered = registration(report, home);
    if owner == Some(true) && registered.is_none() {
        return None;
    }
    if owner? {
        match page::running(home).ok()? {
            None => report.note(
                "server",
                "starting",
                format!("Waiting for a port. Requested port {port}."),
            ),
            Some(running) => probe(report, home, &running),
        }
        return Some(State::Other);
    }
    match local_stream(port, PROBE) {
        Ok(_) => {
            let message = format!(
                "Another listener uses port {port}. Leave it running and choose a free port with loft yard start --port."
            );
            report.fault("server", "occupied", message);
            return Some(State::Other);
        }
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {}
        Err(error) => {
            let reason = match error.kind() {
                std::io::ErrorKind::PermissionDenied => "Access denied. Retry outside the sandbox.",
                std::io::ErrorKind::TimedOut => {
                    "No answer within one second. Retry before choosing a port."
                }
                _ => "Connection unavailable. Check local network access.",
            };
            report.note("server", "unknown", format!("Port {port}. {reason}"));
            // The lock is free even though port availability is unknown.
            return Some(State::Offline);
        }
    }
    if paused {
        report.note(
            "server",
            "stopped",
            format!("Yard was deliberately stopped. Run loft yard start to resume on port {port}."),
        );
    } else if registered == Some(true) {
        report.note(
            "server",
            "stale",
            format!("Only a stale registration remains. Run loft yard start to serve port {port}."),
        );
    } else {
        report.note(
            "server",
            "absent",
            format!("No server on port {port}. Run loft yard start when needed."),
        );
    }
    Some(State::Offline)
}

fn unknown_health(report: &mut Report, port: u16) {
    let message = format!(
        "Cannot verify port {port}. Retry after any shutdown or registration change, or outside the sandbox if access is blocked."
    );
    report.note("server", "unknown", message);
}

fn probe(report: &mut Report, home: &Home, running: &page::Running) {
    use page::post::ProbeFailure;
    let port = running.port;
    let legacy = running.instance.is_none();
    let result = if legacy {
        let version = safe_version(&running.version);
        let result = LocalServer::check_legacy_version(port, version);
        // A replacement may have registered on the same port during the probe.
        if page::running(home).ok().flatten().as_ref() != Some(running) {
            return unknown_health(report, port);
        }
        if version.is_none() && matches!(result, Err(ProbeFailure::Unknown)) {
            return report.note(
                "server",
                "unknown",
                format!("Cannot read the registered version for port {port}. Check server.json in the selected Yard home."),
            );
        }
        result
    } else {
        page::post::probe(home, running, PROBE).map(drop)
    };
    match result {
        Ok(()) if legacy => {
            let message =
                format!("Port {port} answers HTTP without instance verification. Update Loft.");
            report.note("server", "legacy", message);
        }
        Ok(()) => report.note(
            "server",
            "healthy",
            format!("Verified Yard over HTTP on port {port}."),
        ),
        Err(ProbeFailure::TokenUnavailable | ProbeFailure::Unknown) => unknown_health(report, port),
        Err(ProbeFailure::Mismatch) => {
            let message = format!(
                "The listener on port {port} did not match the registered Yard instance. Check the home and port before retrying."
            );
            report.fault("server", "occupied", message);
        }
        Err(ProbeFailure::Unresponsive) => {
            let message = format!(
                "Could not verify Yard on port {port}. Check the server process and retry with loft yard start."
            );
            report.fault("server", "unresponsive", message);
        }
    }
}

fn listeners(report: &mut Report, saved: Option<&Value>) {
    let Some(addresses) = saved.and_then(Value::as_array) else {
        return;
    };
    for address in addresses {
        match address.as_str().map(serve::exposure) {
            Some(serve::Exposure::Local) => {}
            Some(serve::Exposure::Specific(ip)) => {
                let message = format!(
                    "Anyone who can reach {ip} can read the page and answer questions when this address is active."
                );
                report.note("listeners", "network", message);
            }
            Some(serve::Exposure::Wildcard) => {
                let action =
                    "Run loft yard serve for loopback or use --listen with a specific address.";
                let message = format!("A wildcard is unsafe. {action}");
                report.fault("listeners", "wildcard", message);
            }
            _ => report.unknown("listeners"),
        }
    }
}
