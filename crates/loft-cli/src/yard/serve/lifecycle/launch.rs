//! A single readiness line travels over a private pipe. The child never needs a reply,
//! including when the caller disappears in the middle of a replacement.
use super::history::History;
use super::{Budget, Failure, ServeArgs, Started, discovery, page, running};
use crate::yard::serve::listener;
#[cfg(any(test, unix))]
use serde_json::Value;
use std::process::{Command, Stdio};
use std::time::Duration;
use yardlog_store::home::{Home, HomeFile};

pub(in crate::yard::serve) fn launch(
    home: &Home,
    args: &ServeArgs,
    budget: &Budget,
) -> Result<Started, Failure> {
    if home.read(HomeFile::Paused)?.is_some() {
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
    let pending = begin(
        home,
        args.port,
        args.session.is_some(),
        budget,
        &mut command,
    )?;
    let report = pending.wait(budget).ok_or_else(failure)?;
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
) -> Result<Pending, Failure> {
    let _guard = budget.acquire(home)?;
    let history = History::read(home);
    history.allow(port, automatic)?;
    command
        .arg("--remaining-ms")
        .arg(budget.left().as_millis().to_string());
    Pending::spawn(command).map_err(|_| {
        history.launch_failed(home, port, automatic);
        launch_failure(port)
    })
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
}
