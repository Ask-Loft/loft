//! A single readiness line travels over a private pipe. The child never needs a reply,
//! including when the caller disappears in the middle of a replacement.
use super::history::History;
use super::{Budget, Failure, ServeArgs, Started, discovery, page, running};
use crate::yard::connected::mode;
use crate::yard::serve::listener;
use serde_json::Value;
use std::process::{Command, Stdio};
use std::time::Duration;
use yardlog_store::home::{Home, HomeFile};

pub(in crate::yard::serve) fn launch(
    home: &Home,
    args: &ServeArgs,
    budget: &Budget,
) -> Result<Started, Failure> {
    if super::paused(home, Some(budget))? {
        return Ok(Started::Stopped);
    }
    if args.join {
        super::transition::saved(&page::last_listen(home)?)?;
    }
    if !args.replace
        && let Some(server) = page::running(home)?
    {
        let order = discovery::against_ours(&server.version);
        if (order.is_gt()
            || order.is_eq() && (args.join || server.listen == listener::recorded(&args.listen)))
            && page::post::healthy(home, &server, budget.left().min(Duration::from_secs(1)))
        {
            return Ok(running(&server));
        }
    }
    let failure = || launch_failure(args.port);
    let mut command = successor(args).map_err(|_| failure())?;
    let report = begin(
        home,
        args.port,
        args.session.is_some(),
        budget,
        &mut command,
    )?;

    match report["outcome"].as_str() {
        Some("stopped") => Ok(Started::Stopped),
        Some("serving" | "running") => {
            if let Some(server) = page::running(home)?
                && report["port"] == server.port
                && page::post::healthy(home, &server, budget.left().min(Duration::from_secs(1)))
            {
                return Ok(running(&server));
            }
            Err(failure())
        }
        _ => {
            let error = &report["errors"][0];
            let Some(message) = error["message"].as_str() else {
                return Err(failure());
            };
            Err(Failure::one(
                error["kind"].as_str().unwrap_or("port"),
                message,
            ))
        }
    }
}

/// Serialize the spawn itself, but release the lock before the successor takes it.
fn begin(
    home: &Home,
    port: u16,
    automatic: bool,
    budget: &Budget,
    command: &mut Command,
) -> Result<Value, Failure> {
    let guard = budget.acquire(home)?;
    let history = History::read(home);
    history.allow(port, automatic)?;
    if budget.left() < Duration::from_secs(1) {
        return Err(Failure::one(
            "port",
            format!(
                "Too little time to launch and verify Yard on port {port}. Run `loft yard start` again."
            ),
        ));
    }
    let before = home.read(HomeFile::History).ok();
    command
        .arg("--remaining-ms")
        .arg(budget.left().as_millis().to_string());
    let pending = Pending::spawn(command).map_err(|_| {
        history.launch_failed(home, port, automatic);
        launch_failure(port)
    })?;
    drop(guard);
    if let Some(report) = pending.wait(budget) {
        return Ok(report);
    }
    // A child can exit before it records a result. Do not overwrite another
    // attempt or wait past the deadline for a successor still in transition.
    if let Some(_guard) = loft_ports::lock::try_lock(&home.dir().join("lifecycle.lock"))?
        && home.read(HomeFile::History).ok() == before
        && home.read(HomeFile::Paused)?.is_none()
    {
        History::read(home).launch_failed(home, port, automatic);
    }
    Err(launch_failure(port))
}

#[cfg(windows)]
use super::windows::Pending;

#[cfg(unix)]
struct Pending(std::process::Child);

#[cfg(unix)]
impl Pending {
    fn spawn(command: &mut Command) -> std::io::Result<Self> {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0).spawn().map(Self)
    }

    fn wait(self, budget: &Budget) -> Option<Value> {
        use std::io::{BufRead as _, BufReader};
        let mut child = self.0;
        let stdout = child.stdout.take()?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(stdout).read_line(&mut line);
            let _ = tx.send(line);
            let _ = child.wait();
        });
        let line = rx.recv_timeout(budget.left()).ok()?;
        serde_json::from_str(&line).ok()
    }
}

/// The command that becomes the page server. It goes without the two variables of connected mode,
/// so that the token of the session or command that starts it does not stay in a process that
/// outlives them. On Windows the process gets this one's whole environment, and there, as in the
/// foreground, the page server reads neither ([`mode::go_without_variables`]).
fn successor(args: &ServeArgs) -> std::io::Result<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args([
            "yard",
            "serve",
            "--independent",
            if args.session.is_some() {
                "automatic"
            } else {
                "command"
            },
            "--format",
            "json",
            "--port",
            &args.port.to_string(),
        ])
        .env_remove(mode::ENDPOINT)
        .env_remove(mode::TOKEN)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if args.join {
        command.arg("--join");
    }
    if args.replace {
        command.arg("--replace");
    }
    for ip in listener::recorded(&args.listen) {
        command.arg("--listen").arg(ip);
    }
    Ok(command)
}

fn launch_failure(port: u16) -> Failure {
    Failure::one(
        "port",
        format!(
            "Could not launch Yard on port {port}. Run `loft yard start` outside the host, then `loft yard doctor`."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_denied_launch_names_the_port_and_the_external_start_command_without_process_output() {
        let mut command = Command::new(
            std::env::temp_dir()
                .join("missing-private-directory")
                .join("loft"),
        );
        let home = Home::at(std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()));
        let Err(Failure::Stopped(error)) = begin(&home, 7511, true, &Budget::new(), &mut command)
        else {
            panic!("a missing launcher succeeded");
        };
        let text = error.lines.join(" ");
        assert!(
            text.contains("7511") && text.contains("loft yard start") && text.contains("outside")
        );
        assert!(!text.contains("private-directory"));
        let history = home.read(HomeFile::History).unwrap().unwrap();
        let log: Value = serde_json::from_slice(&history).unwrap();
        assert_eq!(log[0]["category"], "launch");
        assert!(begin(&home, 7511, true, &Budget::new(), &mut command).is_err());
        assert_eq!(home.read(HomeFile::History).unwrap().unwrap(), history);
        std::fs::remove_dir_all(home.dir()).unwrap();
    }

    #[test]
    fn the_page_server_s_process_is_started_without_the_two_variables_of_connected_mode() {
        let command = successor(&super::super::joining(7511)).unwrap();
        let removed: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_owned())
            .collect();
        assert_eq!(removed, [mode::ENDPOINT, mode::TOKEN]);
    }

    #[cfg(unix)]
    #[test]
    fn an_early_exit_without_a_receipt_delays_automatic_retries() {
        let home = Home::at(std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()));
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .arg("--invalid-option")
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let budget = Budget::new();
        assert!(begin(&home, 7511, true, &budget, &mut command).is_err());
        let delayed = History::read(&home).delayed();
        std::fs::remove_dir_all(home.dir()).unwrap();
        assert!(delayed);
    }

    #[test]
    fn a_late_launch_refuses_to_spawn_without_a_readiness_window() {
        let home = Home::at(std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()));
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .arg("--invalid-option")
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut budget = Budget::new();
        budget.0 = Duration::ZERO;
        let result = begin(&home, 7511, true, &budget, &mut command);
        std::fs::remove_dir_all(home.dir()).unwrap();
        assert!(
            matches!(result,Err(Failure::Stopped(stop)) if stop.lines.join(" ").contains("time"))
        );
    }
}
