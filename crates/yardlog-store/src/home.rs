//! What belongs to the machine and not to a branch, in `~/.yard/` in the person's home
//! directory: the running page server, the trees it serves, when each session was last heard and
//! what its mod told of its events that are not recorded, the revision each agent last read, the sessions that continue others, the launches of T3
//! delegates, the worktrees each session wrote Yard Log in, the directory of each session's main
//! agent, the sessions that asked for Yard, the notices kept for each session about the other side
//! of a split, the control token, each session's events, the record of each Assembly that shipped
//! on the machine and, in connected mode, the outbox of versions not yet sent to Yard Server. Each file is written whole to a temporary file beside it and renamed
//! into place, so a reader never meets one half written; a change that reads a file and writes it
//! back holds the directory's lock while it does.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use loft_ports::sync::{read_if_present, remove_if_present, replace_synced};
use loft_ports::{io_error, lock};
use yardlog::assembly::sizing::shipped::Shipped;

use crate::YardStoreError;
use crate::outbox::Outbox;

/// The directory under the person's home directory.
pub const HOME_DIR: &str = ".yard";

/// The environment variable that moves the directory, given an absolute path.
pub const HOME_VARIABLE: &str = "LOFT_YARD_HOME";

/// A file of `~/.yard/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeFile {
    /// The running page server's port, process id, version and formats.
    Server,
    /// The trees the page server serves.
    Trees,
    /// When each session was last heard.
    Sessions,
    /// What each session's mod last told of its events that are not recorded.
    Unposted,
    /// The revision each agent last read.
    LastRead,
    /// The person's comments each agent's wait returned to it, by submission.
    Comments,
    /// The sessions that continue others.
    Continuations,
    /// The launches of T3 delegates and the launcher of each session that one linked.
    Delegates,
    /// The worktrees each session wrote Yard Log in.
    SessionTrees,
    /// The directory each session's main agent last named.
    SessionDirs,
    /// The sessions that asked for Yard where it waits to be asked.
    Asked,
    /// The notices kept for each session about the other side of a split, the oldest first.
    Notices,
    /// The page server's control token, readable only by the person's own account.
    Token,
    /// A newer page server's request that the running one stop.
    Stop,
    /// The last run of the flush for each address of Yard Server.
    Flush,
    /// Deliberate stop, independent of requests to replace a running instance.
    Paused,
    /// Bounded history of page server attempts.
    History,
}

impl HomeFile {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Server => "server.json",
            Self::Trees => "trees.json",
            Self::Sessions => "sessions.json",
            Self::Unposted => "unposted.json",
            Self::LastRead => "last-read.json",
            Self::Comments => "comments.json",
            Self::Continuations => "continuations.json",
            Self::Delegates => "delegates.json",
            Self::SessionTrees => "session-trees.json",
            Self::SessionDirs => "session-dirs.json",
            Self::Asked => "asked.json",
            Self::Notices => "notices.json",
            Self::Token => "token",
            Self::Stop => "stop.json",
            Self::Flush => "flush.json",
            Self::Paused => "paused.json",
            Self::History => "server-history.json",
        }
    }

    /// Whether only the person's own account may read the file.
    const fn private(self) -> bool {
        matches!(self, Self::Token)
    }
}

/// `~/.yard/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    dir: PathBuf,
}

impl Home {
    /// The directory `LOFT_YARD_HOME` names where it is absolute, else `~/.yard/` in the home
    /// directory of the person who runs `loft`, where one is known: a `loft` under development
    /// keeps a page server and session records of its own beside an installed one.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let moved = std::env::var_os(HOME_VARIABLE)
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute());
        moved.map(Self::at).or_else(|| {
            std::env::home_dir()
                .filter(|home| home.is_absolute())
                .map(|home| Self::at(home.join(HOME_DIR)))
        })
    }

    /// The directory `dir` in place of `~/.yard/`.
    #[must_use]
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    #[must_use]
    pub fn path(&self, file: HomeFile) -> PathBuf {
        self.dir.join(file.name())
    }

    /// The directory of the outbox of versions not yet sent to Yard Server, `outbox/`.
    #[must_use]
    pub fn outbox_dir(&self) -> PathBuf {
        self.dir.join("outbox")
    }

    /// The outbox of versions not yet sent to the Yard Server at `endpoint`.
    #[must_use]
    pub fn outbox(&self, endpoint: &str) -> Outbox {
        Outbox::new(self.outbox_dir(), endpoint)
    }

    /// Record the first observation of a session or the resumption of a particular
    /// stop generation. Creation is atomic even when another startup is in progress.
    ///
    /// # Errors
    ///
    /// The record cannot be created.
    pub fn mark_startup(&self, digest: &[u8; 32]) -> Result<bool, YardStoreError> {
        let path = self.startup_path(digest);
        fs::create_dir_all(self.dir.join("startups")).map_err(io_error(&self.dir))?;
        match fs::File::create_new(&path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(io_error(&path)(error).into()),
        }
    }

    /// Whether a session or stop generation was already recorded.
    ///
    /// # Errors
    ///
    /// The receipt cannot be inspected or is not a regular file.
    pub fn startup_recorded(&self, digest: &[u8; 32]) -> Result<bool, YardStoreError> {
        let path = self.startup_path(digest);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => Ok(true),
            Ok(_) => Err(io_error(&path)(io::ErrorKind::InvalidData.into()).into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(io_error(&path)(e).into()),
        }
    }

    fn startup_path(&self, digest: &[u8; 32]) -> PathBuf {
        use std::fmt::Write as _;
        let mut name = String::with_capacity(64);
        for byte in digest {
            write!(name, "{byte:02x}").expect("string write");
        }
        self.dir.join("startups").join(name)
    }

    /// A session's event log, `events/<session id>.jsonl`.
    #[must_use]
    pub fn events(&self, session: &str) -> PathBuf {
        self.dir.join("events").join(format!("{session}.jsonl"))
    }

    /// The directory of the records of the Assemblies that shipped on the machine, `shipped/`.
    #[must_use]
    pub fn shipped_dir(&self) -> PathBuf {
        self.dir.join("shipped")
    }

    /// Keeps the record of what the Assembly `shipped` took, shipped in the repository whose git
    /// common directory is `repository`, as `shipped/<key>.json`, under the directory's lock:
    /// whether it kept it. A record already kept for the Assembly is left as it is.
    ///
    /// # Errors
    ///
    /// The lock cannot be taken, or the record cannot be written.
    pub fn keep_shipped(
        &self,
        repository: &Path,
        shipped: &Shipped,
    ) -> Result<bool, YardStoreError> {
        let dir = self.shipped_dir();
        fs::create_dir_all(&dir).map_err(io_error(&dir))?;
        let _locked = lock::lock(&self.dir.join("lock"))?;
        let path = dir.join(format!("{}.json", shipped.key));
        if fs::symlink_metadata(&path).is_ok() {
            return Ok(false);
        }
        let record = shipped.record(&repository.to_string_lossy());
        replace_synced(&path, &record, false)?;
        Ok(true)
    }

    /// The records kept of the Assemblies that shipped in the repository whose git common
    /// directory is `repository`, by when each merged; one kept for another repository is left
    /// out, as is one that does not read.
    ///
    /// # Errors
    ///
    /// `shipped/` is there and cannot be read.
    pub fn shipped(&self, repository: &Path) -> Result<Vec<Shipped>, YardStoreError> {
        let dir = self.shipped_dir();
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io_error(&dir)(error).into()),
        };
        let repository = repository.to_string_lossy();
        let mut kept: Vec<Shipped> = (entries.filter_map(Result::ok))
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .filter_map(|path| Shipped::read_record(&fs::read(&path).ok()?))
            .filter(|(_, named)| *named == repository)
            .map(|(shipped, _)| shipped)
            .collect();
        kept.sort_by_key(|shipped| (shipped.merged_at, shipped.key));
        Ok(kept)
    }

    /// A file's bytes, or none where it is not there.
    ///
    /// # Errors
    ///
    /// The file cannot be read.
    pub fn read(&self, file: HomeFile) -> Result<Option<Vec<u8>>, YardStoreError> {
        Ok(read_if_present(&self.path(file))?)
    }

    /// Replaces a file with `bytes`, through a temporary file beside it renamed into place.
    ///
    /// # Errors
    ///
    /// The directory or the file cannot be written.
    pub fn write(&self, file: HomeFile, bytes: &[u8]) -> Result<(), YardStoreError> {
        fs::create_dir_all(&self.dir).map_err(io_error(&self.dir))?;
        Ok(replace_synced(&self.path(file), bytes, file.private())?)
    }

    /// Removes a file, where it is there.
    ///
    /// # Errors
    ///
    /// The file is there and cannot be removed.
    pub fn remove(&self, file: HomeFile) -> Result<(), YardStoreError> {
        Ok(remove_if_present(&self.path(file))?)
    }

    /// Discard this caller's stop request while it holds the server lock. A legacy
    /// writer can still race the comparison. Move the file before checking it again
    /// and restore a competing request only if no newer one has taken its place.
    ///
    /// # Errors
    ///
    /// A request cannot be read, moved, restored or removed.
    pub fn remove_stop_request(&self, ours: &[u8]) -> Result<(), YardStoreError> {
        let path = self.path(HomeFile::Stop);
        if read_if_present(&path)?.as_deref() != Some(ours) {
            return Ok(());
        }
        let claimed = self.dir.join(format!("stop-{}.tmp", std::process::id()));
        match fs::rename(&path, &claimed) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(io_error(&path)(error).into()),
        }
        if read_if_present(&claimed)?.as_deref() != Some(ours)
            && let Err(error) = fs::hard_link(&claimed, &path)
            && error.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(io_error(&path)(error).into());
        }
        Ok(remove_if_present(&claimed)?)
    }

    /// The sessions whose event logs `events/` holds, by their ids, in order.
    ///
    /// # Errors
    ///
    /// The folder is there and cannot be read.
    pub fn event_sessions(&self) -> Result<Vec<String>, YardStoreError> {
        let dir = self.dir.join("events");
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io_error(&dir)(error).into()),
        };
        let mut sessions = Vec::new();
        for entry in entries {
            let path = entry.map_err(io_error(&dir))?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "jsonl")
                && let Some(session) = path.file_stem().and_then(|stem| stem.to_str())
            {
                sessions.push(session.to_owned());
            }
        }
        sessions.sort();
        Ok(sessions)
    }

    /// A session's event log, or none where it has none.
    ///
    /// # Errors
    ///
    /// The log is there and cannot be read.
    pub fn read_events(&self, session: &str) -> Result<Option<Vec<u8>>, YardStoreError> {
        Ok(read_if_present(&self.events(session))?)
    }

    /// Replaces a session's event log with `bytes`, through a temporary file beside it renamed
    /// into place. A page server appends to the log without a lock, so the caller holds the page
    /// server's lock, `_server`, which keeps any page server from starting meanwhile.
    ///
    /// # Errors
    ///
    /// The log cannot be written.
    pub fn replace_events(
        &self,
        _server: &lock::Locked,
        session: &str,
        bytes: &[u8],
    ) -> Result<(), YardStoreError> {
        Ok(replace_synced(&self.events(session), bytes, false)?)
    }

    /// Appends `line` and a line break to a session's event log, creating the log where it is
    /// not there.
    ///
    /// # Errors
    ///
    /// The log cannot be created or written.
    pub fn append_event(&self, session: &str, line: &[u8]) -> Result<(), YardStoreError> {
        let path = self.events(session);
        let dir = path.parent().expect("the event log lies in a folder");
        fs::create_dir_all(dir).map_err(io_error(dir))?;
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(io_error(&path))?;
        let mut whole = line.to_vec();
        whole.push(b'\n');
        log.write_all(&whole).map_err(io_error(&path))?;
        Ok(())
    }

    /// Reads a file and writes back what `change` makes of it, with no other change to the file
    /// between, under `~/.yard/`'s lock; `change` given `None` where the file is not there, and
    /// returning `None` to leave it as it is.
    ///
    /// # Errors
    ///
    /// The lock cannot be taken, or the file cannot be read or written.
    pub fn update(
        &self,
        file: HomeFile,
        change: impl FnOnce(Option<Vec<u8>>) -> Option<Vec<u8>>,
    ) -> Result<(), YardStoreError> {
        self.update_with(file, change, |path| Ok(lock::lock(path)?))
    }

    /// As in [`Self::update`], with the caller's lock wait policy.
    ///
    /// # Errors
    ///
    /// The caller could not acquire the lock or the file could not be read or written.
    pub fn update_with<E: From<YardStoreError>>(
        &self,
        file: HomeFile,
        change: impl FnOnce(Option<Vec<u8>>) -> Option<Vec<u8>>,
        acquire: impl FnOnce(&Path) -> Result<lock::Locked, E>,
    ) -> Result<(), E> {
        let _locked = acquire(&self.dir.join("lock"))?;
        if let Some(bytes) = change(self.read(file)?) {
            self.write(file, &bytes)?;
        }
        Ok(())
    }
}
