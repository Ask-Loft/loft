//! The fixture cache of the Software Plant: a test that needs a costly fixture asks for it by a
//! name and the inputs it is built from, and the cache builds it once into an entry on disk that
//! every later request of the build, from any test process, gets as it is.
//!
//! nextest runs each test in a process of its own, so a fixture kept in a `OnceLock` is built
//! again by every test; an entry of this cache is built once for all of them. An entry lives at
//! `<root>/<name>/<digest of the inputs>`. Its builder holds the name's lock, builds into a
//! directory named `.building` and renames it into place, so no process ever
//! sees half an entry. Under the same lock it removes the name's other entries and whatever an
//! interrupted build left behind, so a name keeps its newest entry alone. Inputs that differ
//! between the tests of one run belong in the name, not only in the inputs.
//!
//! This crate is equipment of the repository: it is never published and never a dependency of a
//! published crate.

use std::collections::hash_map::DefaultHasher;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::hash::Hasher;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

/// The file under a name's directory whose lock its builders take.
const LOCK: &str = ".lock";
/// The directory an entry is built in. Only the name's lock holder builds, and it clears what
/// an interrupted build left before it starts, so one name serves every build.
const BUILDING: &str = ".building";

/// What a fixture is built from: each input is labeled and its bytes added to one digest.
#[derive(Debug, Clone, Default)]
pub struct Inputs(DefaultHasher);

impl Inputs {
    /// The same inputs with `bytes`, labeled `label`, added.
    #[must_use]
    pub fn bytes(mut self, label: &str, bytes: &[u8]) -> Self {
        for part in [label.as_bytes(), bytes] {
            self.0.write_usize(part.len());
            self.0.write(part);
        }
        self
    }

    /// The same inputs with the content of the file at `path` added, labeled by its file name,
    /// so that a copy of the file elsewhere gives the same inputs. The file is read a piece at
    /// a time: a fixture is often built from a binary of tens of megabytes.
    ///
    /// # Panics
    ///
    /// The file cannot be read.
    #[must_use]
    pub fn file(self, path: &Path) -> Self {
        let label = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        self.content(&label, path)
    }

    /// The same inputs with every file beneath the directory `dir` added in a stable order, each
    /// labeled by its path below `dir`. A symbolic link adds the path it names, not what lies
    /// there, so a link that names nothing or one of its own directories is an input like any.
    ///
    /// # Panics
    ///
    /// The directory or one of its files cannot be read.
    #[must_use]
    pub fn tree(self, dir: &Path) -> Self {
        let mut files = Vec::new();
        beneath(dir, &mut files);
        files.sort();
        files.iter().fold(self, |inputs, path| {
            let label = path.strip_prefix(dir).unwrap_or(path).display().to_string();
            match fs::read_link(path) {
                Ok(target) => inputs.bytes(&label, target.display().to_string().as_bytes()),
                Err(_) => inputs.content(&label, path),
            }
        })
    }

    /// The same inputs with the content of the file at `path`, labeled `label`, added.
    fn content(mut self, label: &str, path: &Path) -> Self {
        let mut file = File::open(path).unwrap_or_else(|error| unreadable(path, &error));
        let length = file
            .metadata()
            .unwrap_or_else(|error| unreadable(path, &error))
            .len();
        self.0.write_usize(label.len());
        self.0.write(label.as_bytes());
        self.0.write_u64(length);
        let mut piece = vec![0; 1 << 16];
        loop {
            match file.read(&mut piece) {
                Ok(0) => return self,
                Ok(read) => self.0.write(&piece[..read]),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => unreadable(path, &error),
            }
        }
    }

    /// The digest that names the inputs' entry.
    fn digest(&self) -> String {
        format!("{:016x}", self.0.clone().finish())
    }
}

/// A cache whose entries lie under one directory.
#[derive(Debug, Clone)]
pub struct Cache {
    root: PathBuf,
}

impl Cache {
    /// The cache under `root`.
    #[must_use]
    pub fn at(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    /// The cache of the build that made the running test: `fixture-cache` in the directory of
    /// its profile, beside `deps`, where Cargo puts the test binaries.
    ///
    /// # Panics
    ///
    /// The running executable cannot be named.
    #[must_use]
    pub fn of_the_build() -> Self {
        let exe = env::current_exe().expect("the running test names its executable");
        let dir = exe.parent().expect("the executable lies in a directory");
        let profile = if dir.ends_with("deps") {
            dir.parent().unwrap_or(dir)
        } else {
            dir
        };
        Self::at(&profile.join("fixture-cache"))
    }

    /// The entry of `name` for `inputs`, which `build` fills in a fresh directory the first time
    /// it is asked for.
    ///
    /// # Panics
    ///
    /// The cache's directory cannot be written or locked, or `build` panics; a build that panics
    /// leaves no entry.
    pub fn entry(&self, name: &str, inputs: &Inputs, build: impl FnOnce(&Path)) -> PathBuf {
        let dir = self.root.join(name);
        let entry = dir.join(inputs.digest());
        if entry.is_dir() {
            return entry;
        }
        fs::create_dir_all(&dir).expect("the cache's directory is created");
        // Not truncated: on Windows, truncating a file another process has locked fails.
        let lock = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(dir.join(LOCK))
            .expect("the lock file opens");
        lock.lock().expect("the lock is taken");
        if entry.is_dir() {
            return entry;
        }
        clear(&dir);
        let building = Building(dir.join(BUILDING));
        fs::create_dir_all(&building.0).expect("the entry's directory is created");
        build(&building.0);
        fs::rename(&building.0, &entry).expect("the built entry is put in place");
        entry
    }
}

/// The entry of `name` for `inputs` in the cache of the build: see [`Cache::entry`].
pub fn cached(name: &str, inputs: &Inputs, build: impl FnOnce(&Path)) -> PathBuf {
    Cache::of_the_build().entry(name, inputs, build)
}

/// Removes every entry of the name's directory `dir` and every directory a build left, keeping
/// the lock; its builder holds the lock, so nothing else reads or builds there.
fn clear(dir: &Path) {
    for item in fs::read_dir(dir).expect("the cache's directory is read") {
        let path = item.expect("the cache's directory is read").path();
        if path.file_name().is_some_and(|name| name != LOCK) {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

/// A directory being built, removed if its build ends without putting it in place.
struct Building(PathBuf);

impl Drop for Building {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every file and symbolic link beneath the directory `dir`, added to `files`; a link is never
/// followed.
fn beneath(dir: &Path, files: &mut Vec<PathBuf>) {
    for item in fs::read_dir(dir).unwrap_or_else(|error| unreadable(dir, &error)) {
        let item = item.unwrap_or_else(|error| unreadable(dir, &error));
        let path = item.path();
        let kind = item
            .file_type()
            .unwrap_or_else(|error| unreadable(&path, &error));
        if kind.is_dir() {
            beneath(&path, files);
        } else {
            files.push(path);
        }
    }
}

/// Stops the test: an input at `path` cannot be read.
fn unreadable(path: &Path, error: &std::io::Error) -> ! {
    panic!("{} cannot be read: {error}", path.display())
}
