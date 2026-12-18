//! A single readiness line travels over a private pipe. The child never needs a reply,
//! including when the caller disappears in the middle of a replacement.
use super::{Budget, Failure, ServeArgs, Started, discovery, page, running};
use crate::yard::serve::listener;
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use yardlog_store::home::{Home, HomeFile};

pub(in crate::yard::serve) fn launch(home: &Home, args: &ServeArgs) -> Result<Started, Failure> {
    let budget = Budget::new();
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
            && page::post::healthy(home, &server, Duration::from_secs(1))
        {
            return Ok(running(&server));
        }
    }
    let failure = || launch_failure(args.port);
    let mut command = successor(args).map_err(|_| failure())?;
    let mut child = spawn(&mut command, args.port)?;
    let stdout = child.stdout.take().ok_or_else(failure)?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = tx.send(line);
        let _ = child.wait();
    });
    let line = rx.recv_timeout(budget.left()).map_err(|_| failure())?;
    let report: Value = serde_json::from_str(&line).map_err(|_| failure())?;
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

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB.
    command.creation_flags(0x0000_0008 | 0x0000_0200 | 0x0100_0000);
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
    detach(&mut command);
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

fn spawn(command: &mut Command, port: u16) -> Result<std::process::Child, Failure> {
    command.spawn().map_err(|_| launch_failure(port))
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
        let Err(Failure::Stopped(error)) = spawn(&mut command, 7511) else {
            panic!("a missing launcher succeeded");
        };
        let text = error.lines.join(" ");
        assert!(
            text.contains("7511") && text.contains("loft yard start") && text.contains("outside")
        );
        assert!(!text.contains("private-directory"));
    }
}
