//! Windows must not pass the host's inheritable handles to the server. Instead of
//! inheriting a readiness pipe, the successor opens a short-lived receipt in this
//! Yard home. Windows deletes it when the last handle closes, even on cancellation.
use super::{Budget, Failure, Home, Started};
use serde_json::{Value, json};
use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::os::windows::fs::OpenOptionsExt as _;
use std::process::Command;
use uuid::Uuid;
use winsafe::{CreateProcess, STARTUPINFO, co::CREATE};

fn path(id: Uuid) -> io::Result<std::path::PathBuf> {
    let home = Home::from_env().ok_or(io::ErrorKind::NotFound)?;
    Ok(home.dir().join(format!("startup-{id}.json")))
}

pub(super) struct Pending {
    id: Uuid,
    _receipt: File,
}

impl Pending {
    pub(super) fn spawn(command: &Command) -> io::Result<Self> {
        const DELETE_ON_CLOSE: u32 = 0x0400_0000;
        let id = Uuid::new_v4();
        let receipt = OpenOptions::new()
            .create_new(true)
            .write(true)
            .custom_flags(DELETE_ON_CLOSE)
            .open(path(id)?)?;
        let exe = command
            .get_program()
            .to_str()
            .ok_or(io::ErrorKind::InvalidInput)?;
        // The executable path goes to CreateProcess separately. Only fixed options,
        // numbers, IP literals and a UUID form the command line.
        let mut line = String::from("loft");
        for arg in command.get_args() {
            let word = arg.to_str().ok_or(io::ErrorKind::InvalidInput)?;
            if !word
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b':' | b'.'))
            {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            line.push(' ');
            line.push_str(word);
        }
        let line = format!("{line} --receipt {id}");
        let flags =
            CREATE::DETACHED_PROCESS | CREATE::NEW_PROCESS_GROUP | CREATE::BREAKAWAY_FROM_JOB;
        CreateProcess(
            Some(exe),
            Some(&line),
            None,
            None,
            false,
            flags,
            &[],
            None,
            &mut STARTUPINFO::default(),
        )
        .map_err(io::Error::other)?;
        Ok(Self {
            id,
            _receipt: receipt,
        })
    }

    pub(super) fn wait(self, budget: &Budget) -> Option<Value> {
        let path = path(self.id).ok()?;
        loop {
            if let Ok(bytes) = std::fs::read(&path)
                && let Ok(value) = serde_json::from_slice(&bytes)
            {
                return Some(value);
            }
            budget.wait(None).ok()?;
        }
    }
}

pub(in crate::yard::serve) fn report(id: Uuid, result: &Result<Started, Failure>) {
    let Ok(path) = path(id) else { return };
    let Ok(mut receipt) = OpenOptions::new().write(true).open(path) else {
        return;
    };
    let value = match result {
        Ok(Started::Stopped) => json!({"outcome":"stopped"}),
        Ok(Started::Serving(_, _, fields)) if fields["restored"] == true => {
            let port = &fields["port"];
            let message = format!(
                "Replacement failed. Service was restored on port {port}. Run `loft yard doctor`."
            );
            json!({"errors":[{"kind":"port","message":message}]})
        }
        Ok(Started::Serving(_, _, fields) | Started::Running(fields)) => {
            json!({"outcome":"running","port":fields["port"]})
        }
        Err(Failure::Stopped(stop)) => json!({"errors":stop.errors}),
        Err(_) => json!({"outcome":"error"}),
    };
    let _ = receipt.write_all(value.to_string().as_bytes());
}
