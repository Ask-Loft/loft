//! Serialize decisions about the server, separately from the lock held while serving.
//! Only the process prepared to serve can request a handoff.
mod history;
pub(in crate::yard) use history::recent_history;
mod launch;
pub mod page_command;
mod transition;
#[cfg(windows)]
pub(super) mod windows;

pub(super) use launch::launch;
pub(super) use transition::select;

use super::{AGAIN, DEFAULT_PORT, ServeArgs, Started, WAITING, address, did_not_stop, discovery};
use crate::finish::Finished;
use crate::out::{errln, format::Output};
use crate::yard::{
    clock,
    failure::{Failure, end},
    page,
};
use clap::Args;
use loft_ports::clock::Clock as _;
use loft_ports::lock::{self, Locked};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;
use yardlog::Agent;
use yardlog_store::home::{Home, HomeFile};

#[derive(Args)]
pub struct StartArgs {
    /// Port to use when no server is running.
    #[arg(long, default_value_t = DEFAULT_PORT)]
    port: u16,
    #[command(flatten)]
    output: Output,
}

pub(super) struct Budget(pub(super) Duration);

impl Budget {
    pub(super) fn new() -> Self {
        Self(clock().elapsed() + WAITING)
    }

    fn left(&self) -> Duration {
        self.0.saturating_sub(clock().elapsed())
    }

    fn wait(&self, running: Option<&page::Running>) -> Result<(), Failure> {
        clock().wait(self.pause().ok_or_else(|| did_not_stop(running))?);
        Ok(())
    }

    /// Waits before the next try for the page server's lock, which `running` or another server
    /// that starts or ends still holds.
    fn wait_for_server(&self, home: &Home, running: Option<&page::Running>) -> Result<(), Failure> {
        let pause = self.pause().ok_or_else(|| did_not_stop(running))?;
        clock().wait_for_lock(&home.dir().join(page::SERVER_LOCK), pause);
        Ok(())
    }

    /// How long to wait before the next try, or none once the time is up.
    fn pause(&self) -> Option<Duration> {
        let left = self.left();
        (!left.is_zero()).then(|| AGAIN.min(left))
    }

    fn acquire(&self, home: &Home) -> Result<Locked, Failure> {
        self.acquire_named(home, "lifecycle.lock")
    }

    fn acquire_named(&self, home: &Home, name: &str) -> Result<Locked, Failure> {
        let path = home.dir().join(name);
        loop {
            if let Some(lock) = lock::try_lock(&path)? {
                return Ok(lock);
            }
            let pause = self.pause().ok_or_else(|| Failure::one("stop",
                format!("Yard timed out waiting for {name}. Check the process manually and run `loft yard doctor`.")
            ))?;
            clock().wait_for_lock(&path, pause);
        }
    }
}

fn running(server: &page::Running) -> Started {
    Started::Running(
        json!({"port":server.port,"version":server.version,"url":address(server.port)}),
    )
}

/// The arguments that join the page server that runs, or start one on `port` in the background.
fn joining(port: u16) -> ServeArgs {
    ServeArgs {
        host: String::new(),
        session: None,
        tree: None,
        join: true,
        replace: false,
        port,
        listen: Vec::new(),
        background: true,
        independent: None,
        remaining_ms: None,
        #[cfg(windows)]
        receipt: None,
        output: Output { format: None },
    }
}

/// Joins the page server for the session of `agent`, as `loft yard serve --join --background`
/// does for a host's adapter: the session is recorded as heard, `tree` is served, and one is
/// started on `port` where none runs, unless the person stopped it. It takes no longer than
/// `within`, for a hook that its host ends after a time of its own.
///
/// # Errors
///
/// The session or the tree cannot be recorded, or no page server came to serve in time.
pub fn join(agent: &Agent, tree: &Path, port: u16, within: Duration) -> Result<(), Failure> {
    let args = ServeArgs {
        host: agent.host.clone(),
        session: Some(agent.session.clone()),
        tree: Some(tree.to_owned()),
        ..joining(port)
    };
    super::start_by(&args, Budget(clock().elapsed() + within)).map(|_| ())
}

fn ensure(port: u16, explicit: bool, budget: &Budget) -> Result<Option<Value>, Failure> {
    if port == 0 {
        return Err(Failure::Usage("--port must be between 1 and 65535".into()));
    }
    let home = Home::from_env().ok_or_else(Failure::no_home)?;
    if explicit {
        let _guard = budget.acquire(&home)?;
        home.remove(HomeFile::Paused)?;
    }
    match launch(&home, &joining(port), budget)? {
        Started::Running(fields) => Ok(Some(fields)),
        Started::Stopped => Ok(None),
        Started::Serving(..) => unreachable!("only a successor serves"),
    }
}

pub fn start_command(args: &StartArgs) -> Finished {
    end(
        "loft-yard-start/1",
        args.output.json(),
        ensure(args.port, true, &Budget::new()).and_then(|fields| {
            fields.map(|fields| ("running", fields)).ok_or_else(|| {
                Failure::one(
                    "stop",
                    "Yard was stopped during startup. Run `loft yard start` to resume.",
                )
            })
        }),
        |_, fields| {
            format!(
                "Yard of loft {} serves port {} at {}",
                fields["version"].as_str().unwrap_or_default(),
                fields["port"],
                fields["url"].as_str().unwrap_or_default()
            )
        },
    )
}

pub fn stop_command(output: &Output) -> Finished {
    end(
        "loft-yard-stop/1",
        output.json(),
        stop().map(|()| ("stopped", json!({}))),
        |_, _| "Yard stopped. Live streams closed. Run `loft yard start` to resume.".into(),
    )
}

fn stop() -> Result<(), Failure> {
    let budget = Budget::new();
    let home = Home::from_env().ok_or_else(Failure::no_home)?;
    let _guard = budget.acquire(&home)?;
    let admission = budget.acquire_named(&home, "startup.lock")?;
    home.write(
        HomeFile::Paused,
        json!({"stop":uuid::Uuid::new_v4().to_string()})
            .to_string()
            .as_bytes(),
    )?;
    drop(admission);
    let mut asked = None;
    let mut request: Option<Vec<u8>> = None;
    loop {
        match page::quiet(&home)? {
            Ok(_lock) => {
                if let Some(ours) = request {
                    home.remove_stop_request(&ours)?;
                }
                return Ok(());
            }
            Err(Some(server)) if asked.is_none() => {
                check_target(&server)?;
                request = Some(discovery::request_stop(&home, true, &server)?);
                asked = Some(server);
            }
            Err(_) => {}
        }
        budget.wait_for_server(&home, asked.as_ref())?;
    }
}

/// Capture the stop generation before checking the tree. A later stop always wins,
/// including when the same startup arrives through both native Codex hooks.
pub struct Startup {
    home: Home,
    observed: Option<Vec<u8>>,
}

impl Startup {
    pub fn observe() -> Option<Self> {
        let home = Home::from_env()?;
        let observed = home.read(HomeFile::Paused).ok()?;
        Some(Self { home, observed })
    }

    pub fn admit(self, host: &str, session: &str) -> Result<(), Failure> {
        use sha2::{Digest as _, Sha256};
        let key = yardlog::actor::identity::session_key(host, session);
        if !self
            .home
            .mark_startup(&Sha256::digest(format!("session:{key}")).into())?
        {
            return Ok(());
        }
        let Some(observed) = self.observed else {
            return Ok(());
        };
        // A contended startup lock must neither lose this start nor let its replay
        // resume a later stop. Leave a receipt only for the generation we observed.
        if let Some(_guard) = lock::try_lock(&self.home.dir().join("startup.lock"))? {
            if self.home.read(HomeFile::Paused)?.as_deref() == Some(&observed) {
                self.home.remove(HomeFile::Paused)?;
            }
        } else {
            self.home.mark_startup(&resume_key(&observed))?;
        }
        Ok(())
    }
}

fn resume_key(observed: &[u8]) -> [u8; 32] {
    use sha2::{Digest as _, Sha256};
    Sha256::new()
        .chain_update(b"resume:")
        .chain_update(observed)
        .finalize()
        .into()
}

/// A startup can leave a receipt while another process holds the lifecycle lock.
/// Observers must not consume the receipt or remove the matching stop.
pub(in crate::yard) fn automatic_starts_paused(home: &Home) -> Result<bool, Failure> {
    let Some(observed) = home.read(HomeFile::Paused)? else {
        return Ok(false);
    };
    Ok(!home.startup_recorded(&resume_key(&observed))?)
}

// Only remove the pause under the lifecycle lock, which excludes another stop.
fn paused(home: &Home, budget: Option<&Budget>) -> Result<bool, Failure> {
    let Some(observed) = home.read(HomeFile::Paused)? else {
        return Ok(false);
    };
    if !home.startup_recorded(&resume_key(&observed))? {
        return Ok(true);
    }
    let _guard = budget.map(|b| b.acquire(home)).transpose()?;
    if home.read(HomeFile::Paused)?.as_deref() == Some(&observed) {
        home.remove(HomeFile::Paused)?;
        return Ok(false);
    }
    Ok(home.read(HomeFile::Paused)?.is_some())
}

fn check_target(server: &page::Running) -> Result<(), Failure> {
    if server.instance.is_none() {
        errln!(
            "An older Loft binary can restart Yard despite this stop. Update it before resuming."
        );
        if server.pid.is_none() {
            return Err(Failure::one(
                "stop",
                "The older server has no process ID. Stop it manually and run `loft yard doctor`.",
            ));
        }
    }
    Ok(())
}
