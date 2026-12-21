//! A native background hook owns liveness, delivery and recovery of the shared server.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use loft_ports::lock;
use serde_json::{Value, json};
use yardlog_store::home::Home;

use super::state::Files;
use super::translate::{Hook, HookKind};
use super::{Result, classify_event, commands};
use crate::machine::version::{VERSION, Version};
use crate::yard::connected::flush;
use crate::yard::page::post::post;
use flushing::Flushing;

const BEAT: Duration = Duration::from_secs(5);
const LIFETIME: Duration = Duration::from_hours(24);

pub fn run(hook: &Hook, port: u16, socket: Option<&PathBuf>) -> Result<Value> {
    let files = Files::of_session(hook.session())?;
    let Some(_worker) = ownership(&files.0.join("worker.lock"))? else {
        return Ok(json!({}));
    };
    resume(&files, hook)?;
    let home = Home::from_env().ok_or("no machine home for Yard")?;
    let clock = crate::yard::clock();
    let mut flushing = Flushing::default();
    let mut observer = super::usage::observer::Observer::default();
    let mut notifications = super::delivery::notification_worker::Monitor::default();
    // Learned on each beat; looked up between beats only while no page server is known or
    // the known one refused a post.
    let mut page_port = None;
    drive(clock, |beat| {
        let state = files.peek(|state| state)?;
        let accounted = observer.tick(
            &files,
            &state.usage.active,
            socket.map(PathBuf::as_path),
            clock,
        )?;
        if !state.stopped {
            notifications.tick(
                &files,
                &state.notifications,
                socket.map(PathBuf::as_path),
                port,
                clock,
            )?;
        }
        if beat && !state.stopped {
            let running = crate::yard::page::running(&home).map_err(|e| e.to_string())?;
            page_port = running.as_ref().map(|running| running.port);
            let heard = json!({"host":"codex","session":hook.session()});
            let live = running.as_ref().is_some_and(|server| {
                Version::parse(&server.version) >= Version::parse(VERSION)
                    && post(&home, server.port, "/api/heard", &heard)
            });
            if !live {
                let outcome = start_server(hook, port);
                page_port = outcome
                    .as_ref()
                    .and_then(|result| u16::try_from(result["port"].as_u64()?).ok());
                let failed =
                    page_port.is_none() && outcome.is_none_or(|doc| doc["outcome"] != "stopped");
                warning(&files, failed.then_some(port))?;
            } else if state.warned_port.is_some() {
                warning(&files, None)?;
            }
            if let Some(current) = page_port {
                let _ = post(&home, current, "/api/register", &json!({"tree":hook.dir()}));
            }
        }
        if !state.stopped {
            flushing.tick(
                clock,
                beat,
                || {
                    flush::due(
                        &flush::mode(),
                        crate::connect::remote::now().unwrap_or_default(),
                    )
                },
                || {
                    commands::flush(hook.dir())?
                        .spawn()
                        .map_err(|e| e.to_string())
                },
            );
        }
        let queued = !state.events.is_empty() || !state.in_flight.is_empty();
        if queued || accounted || state.stopped {
            deliver(&files, &home, &mut page_port)?;
        }
        Ok(!state.stopped)
    })?;
    Ok(json!({}))
}

// Concurrent background startup may precede the ordinary prompt handler. A canceled nudge
// cannot clear a previous session end, even when Codex launches both handlers at once.
fn resume(files: &Files, hook: &Hook) -> Result<()> {
    if matches!(
        hook.kind(),
        HookKind::SessionStart | HookKind::UserPromptSubmit
    ) {
        files.update(|state| {
            let generated = state
                .notifications
                .is_notification(hook.thread(), hook.0["prompt"].as_str().unwrap_or_default());
            if !generated {
                state.stopped = false;
            }
            Ok(())
        })?;
    }
    Ok(())
}

fn drive(
    clock: &impl loft_ports::clock::Clock,
    mut tick: impl FnMut(bool) -> Result<bool>,
) -> Result<()> {
    let began = clock.elapsed();
    let mut until_beat = began;
    while clock.elapsed().saturating_sub(began) < LIFETIME {
        let beat = clock.elapsed() >= until_beat;
        if !tick(beat)? {
            break;
        }
        if beat {
            until_beat = clock.elapsed() + BEAT;
        }
        clock.wait(Duration::from_millis(100));
    }
    Ok(())
}

mod flushing;
#[cfg(test)]
mod tests;

/// The worker starts the page server only to recover one, so it joins whatever page server of
/// its version runs by then, as one a Claude Code session started on the addresses it names.
fn serve_args(session: &str, dir: &str) -> [String; 9] {
    [
        "serve",
        "--host",
        "codex",
        "--session",
        session,
        "--tree",
        dir,
        "--join",
        "--background",
    ]
    .map(str::to_owned)
}

fn warning(files: &Files, port: Option<u16>) -> Result<()> {
    files.update(|state|{
        if state.warned_port!=port{
            state.warned_port=port;
            state.page_warning=port.map(|p|format!("Yard could not start or verify the page server on port {p}. Run `loft yard doctor`."));
        }
        Ok(())
    })
}

fn start_server(hook: &Hook, port: u16) -> Option<Value> {
    let args = serve_args(hook.session(), hook.dir());
    let output = commands::command(hook.dir(), &args, port)
        .ok()?
        .stdin(Stdio::null())
        .output()
        .ok()?;
    serde_json::from_slice(&output.stdout).ok()
}

/// Flushes the outbox to the known page server, looking it up first where none is known.
fn deliver(files: &Files, home: &Home, page_port: &mut Option<u16>) -> Result<()> {
    if page_port.is_none() {
        *page_port = crate::yard::page::running(home)
            .ok()
            .flatten()
            .map(|running| running.port);
    }
    let Some(known) = *page_port else {
        return Ok(());
    };
    let mut accepted = true;
    flush(files, |body| {
        accepted = post(home, known, "/api/events", body);
        accepted
    })?;
    // A refused post looks the server up again on the next tick.
    if !accepted {
        *page_port = None;
    }
    Ok(())
}

/// Detaches a persisted batch while posting, so new hooks append to a separate queue. A crash
/// leaves that batch available for replay; a failed post restores it ahead of newer events.
/// Each queued request is classified by the adapter's rule as the batch is detached, so that one
/// queued before cache writes were classified is posted as the adapter now gives it, and the
/// stored batch is posted again byte for byte. Where the page server holds one in its earlier
/// form, it rejects the classified one and counts it once.
fn flush(files: &Files, post: impl FnOnce(&Value) -> bool) -> Result<()> {
    let detached = files.update(|state| {
        for event in state.in_flight.iter_mut().chain(&mut state.events) {
            classify_event(event);
        }
        if state.in_flight.is_empty() {
            if state.events.is_empty() {
                return Ok(None);
            }
            state.in_flight = std::mem::take(&mut state.events);
            state.in_flight_dropped = std::mem::take(&mut state.dropped);
            if state.in_flight_dropped > 0 {
                state.in_flight[0]["dropped"] = json!(state.in_flight_dropped);
            }
        }
        Ok(Some(state.in_flight.clone()))
    })?;
    let Some(body) = detached else {
        return Ok(());
    };
    let accepted = post(&json!(body));
    files.update(|state| {
        // Identified payloads must survive a lost acknowledgment byte-for-byte, including
        // their drop report. Later hooks keep appending to the separate pending queue.
        if !accepted
            && state
                .in_flight
                .iter()
                .any(|event| event.get("eventId").is_some())
        {
            return Ok(());
        }
        if !accepted {
            let mut restored = std::mem::take(&mut state.in_flight);
            restored.append(&mut state.events);
            state.events = restored;
            state.dropped += state.in_flight_dropped;
            state.trim();
        }
        state.in_flight.clear();
        state.in_flight_dropped = 0;
        Ok(())
    })
}

fn ownership(path: &std::path::Path) -> Result<Option<lock::Locked>> {
    use loft_ports::clock::Clock as _;
    let clock = loft_ports::clock::SystemClock::default();
    loop {
        if let Some(worker) = lock::try_lock(path).map_err(|e| e.to_string())? {
            return Ok(Some(worker));
        }
        // A read-only probe briefly shares the lock. Only an exclusive holder
        // proves that another worker already owns this session.
        if lock::is_held(path).map_err(|e| e.to_string())? {
            return Ok(None);
        }
        if clock.elapsed() >= Duration::from_secs(1) {
            return Err("The worker lock is unavailable. Run `loft yard doctor`.".into());
        }
        clock.wait(Duration::from_millis(5));
    }
}
