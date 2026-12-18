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
    let paused = home.read(HomeFile::Paused).map(|p| p.is_some()).ok();
    if paused.is_none() {
        report.unknown("pause");
    }
    if paused == Some(true) {
        report.note(
            "pause",
            "stopped",
            "Automatic starts are paused. Run loft yard start to resume.",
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
        Some((true, summary)) if paused == Some(false) && state == Some(false) => {
            report.fault(
                "history",
                "failed",
                format!("{summary} Check the port and home permissions, then run loft yard start."),
            );
        }
        Some((_, summary)) => report.note("history", "recorded", summary),
    }
}

fn server(report: &mut Report, home: &Home, port: u16, paused: bool) -> Option<bool> {
    let held = lock::is_held(&home.dir().join(page::SERVER_LOCK)).ok()?;
    report.note(
        "server-lock",
        if held { "held" } else { "free" },
        "Yard page server lock.",
    );
    let record = match home.read(HomeFile::Server) {
        Ok(None) => None,
        result => {
            let registration = result.ok().flatten().and_then(|bytes| {
                serde_json::from_slice::<serde_json::Map<String, Value>>(&bytes).ok()
            });
            if registration.is_none() {
                report.unknown("registration");
                if held {
                    return None;
                }
            }
            registration
        }
    };
    if let Some(record) = &record {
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
            if record.get("instance").and_then(Value::as_str).is_none()
                && record.contains_key("port")
            {
                let message = "An older binary can restart Yard despite a stop. Update Loft in every launcher.";
                report.note("legacy", "warning", message);
            }
        } else {
            report.unknown("registration");
        }
        listeners(report, record.get("listen"));
    }
    if held {
        match page::running(home).ok()? {
            None => report.note(
                "server",
                "starting",
                format!("Waiting for a port. Requested port {port}."),
            ),
            Some(running) => return Some(probe(report, home, &running)),
        }
        return Some(false);
    }
    if local_stream(port, PROBE).is_ok() {
        let message = format!(
            "Another listener uses port {port}. Leave it running and choose a free port with loft yard start --port."
        );
        report.fault("server", "occupied", message);
    } else if paused {
        report.note(
            "server",
            "stopped",
            format!("Yard was deliberately stopped. Run loft yard start to resume on port {port}."),
        );
    } else if record.is_some() {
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
    Some(false)
}

fn probe(report: &mut Report, home: &Home, running: &page::Running) -> bool {
    use page::post::ProbeFailure;
    let port = running.port;
    if running.instance.is_none() {
        if LocalServer::answers_version(port) {
            report.note(
                "server",
                "legacy",
                format!("Port {port} answers HTTP without instance verification. Update Loft."),
            );
            return true;
        }
    } else {
        match page::post::probe(home, running, PROBE) {
            Ok(_) => {
                report.note(
                    "server",
                    "healthy",
                    format!("Verified Yard over HTTP on port {port}."),
                );
                return true;
            }
            Err(ProbeFailure::Unknown) => {
                report.note(
                    "server",
                    "unknown",
                    format!("Verification data for port {port} is missing, changed or unreadable."),
                );
                return false;
            }
            Err(ProbeFailure::Mismatch) => {
                let message = format!(
                    "The listener on port {port} did not match the registered Yard instance. Check the home and port before retrying."
                );
                report.fault("server", "occupied", message);
                return false;
            }
            Err(ProbeFailure::Unresponsive) => {}
        }
    }
    let message = format!(
        "Could not verify Yard on port {port}. Check the server process and retry with loft yard start."
    );
    report.fault("server", "unresponsive", message);
    false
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
