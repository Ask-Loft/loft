//! Putting a simulator in front of the binary under test, and the record of the calls it answers.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use plant_fixture_cache::{Inputs, cached};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::git::{GitScenario, LOCKS_FILE, SCENARIO_ENV, UNSCRIPTED_FILE};

/// How often a build is retried when another test process is re-linking its output.
const ATTEMPTS: usize = 5;

/// The simulator's `git` executable, built on first use by the Cargo that builds the tests into
/// the fixture cache, in a directory of its own: a search path that names the directory finds no
/// other simulator there.
///
/// # Panics
///
/// The executable cannot be built or copied.
#[must_use]
pub fn git_executable() -> &'static Path {
    &executables()[0]
}

/// The browser simulator's executable, built and kept as [`git_executable`] is.
///
/// # Panics
///
/// The executable cannot be built or copied.
#[must_use]
pub fn browser_executable() -> &'static Path {
    &executables()[1]
}

/// The toolchain simulator's executable, built and kept as [`git_executable`] is.
///
/// # Panics
///
/// The executable cannot be built or copied.
#[must_use]
pub fn toolchain_executable() -> &'static Path {
    &executables()[2]
}

/// The rust-analyzer simulator's executable, built and kept as [`git_executable`] is.
///
/// # Panics
///
/// The executable cannot be built or copied.
#[must_use]
pub(crate) fn analyzer_executable() -> &'static Path {
    &executables()[3]
}

/// Links `executable` to `path`, or copies it where no link can be made, and on macOS always
/// copies it. A file already at `path` is replaced, never written through: it may be a link to
/// the executable itself.
///
/// macOS assesses a new executable at its first launch by one of the paths that name it, and
/// kills the process when that path is gone by then. A file linked into each test's directory
/// has a path in each, which a test removes as it ends, so a test's simulator could be assessed
/// by another test's removed path and killed. There a copy, which APFS clones without copying
/// its data, gives each test a file that only its own path names.
///
/// # Panics
///
/// Neither a link nor a copy can be written.
pub(crate) fn place(executable: &Path, path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("the program's directory is created");
    }
    let _ = fs::remove_file(path);
    let linked = !cfg!(target_os = "macos") && fs::hard_link(executable, path).is_ok();
    if !linked {
        fs::copy(executable, path).expect("the simulator is copied");
    }
}

/// The directory, inside a scenario's, that holds the copies of a simulator that a search path
/// finds.
pub(crate) const BIN: &str = "bin";

/// Readies `dir` for a scenario of a simulator that a search path finds: an empty [`BIN`]
/// directory, which it gives, `scenario` as JSON in the file `scenario_file`, and no record of an
/// earlier scenario's calls in the file `calls_file`.
///
/// # Panics
///
/// The directory or the scenario cannot be written.
pub(crate) fn prepare(
    dir: &Path,
    scenario_file: &str,
    scenario: &impl Serialize,
    calls_file: &str,
) -> PathBuf {
    let bin = dir.join(BIN);
    let _ = fs::remove_dir_all(&bin);
    fs::create_dir_all(&bin).expect("the simulator's directory is created");
    let text = serde_json::to_string(scenario).expect("the scenario serializes");
    fs::write(dir.join(scenario_file), text).expect("the scenario is written");
    let _ = fs::remove_file(dir.join(calls_file));
    bin
}

/// Appends `value` to the record at `path` as one JSON line, in one write, so that the lines that
/// separate processes append at once never mix.
pub(crate) fn record(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let line = format!("{}\n", serde_json::to_string(value)?);
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}

/// Each value recorded at `path`, in order; none where nothing was recorded.
///
/// # Panics
///
/// A line is not a value that [`record`] wrote.
pub(crate) fn recorded<T: DeserializeOwned>(path: &Path) -> Vec<T> {
    fs::read_to_string(path)
        .map(|text| {
            text.lines()
                .map(|line| serde_json::from_str(line).expect("each line is a recorded value"))
                .collect()
        })
        .unwrap_or_default()
}

/// The simulators, by the names of their binaries.
const NAMES: [&str; 4] = ["git", "browser", "toolchain", "analyzer"];

/// The simulators' executables, `git`, `browser`, `toolchain` and `analyzer`, each at
/// `<name>/<name>` in the fixture cache's entry for the running test binary. The first process of
/// that binary fills it by building them in one run of Cargo: every process running Cargo would
/// queue on its build lock. The entry's inputs are what can change the executables without
/// relinking the test binary, the simulators' `src/bin` files, and the test binary itself, which
/// relinks whenever the simulators' library or anything beneath it changes.
fn executables() -> &'static [PathBuf; 4] {
    static BUILT: OnceLock<[PathBuf; 4]> = OnceLock::new();
    BUILT.get_or_init(|| {
        let exe = env::current_exe().expect("the running test names its executable");
        let name = exe
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let meta = fs::metadata(&exe).expect("the running test's executable is read");
        let stamp = format!("{} {:?}", meta.len(), meta.modified().ok());
        let inputs = Inputs::default()
            .bytes("test binary", stamp.as_bytes())
            .tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bin"));
        let entry = cached(&format!("software-plant-{name}"), &inputs, copied);
        NAMES.map(|name| entry.join(name).join(name))
    })
}

/// Builds the simulators in one run of Cargo and copies each to `<name>/<name>` in `dir`, retried
/// while another test binary's Cargo re-links their output: Cargo re-links on every build, even
/// one with nothing to do, so the file can be briefly missing.
fn copied(dir: &Path) {
    let mut last = None;
    for _ in 0..ATTEMPTS {
        let copies = build(NAMES)
            .iter()
            .zip(NAMES)
            .try_for_each(|(built, name)| {
                let own = dir.join(name);
                fs::create_dir_all(&own)?;
                fs::copy(built, own.join(name)).map(drop)
            });
        match copies {
            Ok(()) => return,
            Err(error) => last = Some(error),
        }
    }
    panic!("the simulators cannot be copied: {last:?}")
}

/// Builds the simulators `names` in one run of Cargo, and names each one's executable.
fn build<const N: usize>(names: [&str; N]) -> [PathBuf; N] {
    let mut command = Command::new(env!("CARGO"));
    command.args([
        "build",
        "--quiet",
        "--package",
        "software-plant",
        "--message-format=json",
    ]);
    for name in names {
        command.args(["--bin", name]);
    }
    let output = command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "the simulators build\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let messages: Vec<serde_json::Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    names.map(|name| {
        messages
            .iter()
            .find(|message| message["target"]["name"] == name && message["executable"].is_string())
            .and_then(|message| message["executable"].as_str().map(PathBuf::from))
            .expect("cargo names the simulator's executable")
    })
}

/// A scenario written into a directory, with the simulator first on the search path.
#[derive(Debug, Clone)]
pub struct Installed {
    pub scenario: PathBuf,
    pub search_path: PathBuf,
}

impl GitScenario {
    /// Writes the scenario into `dir` and names the directory that holds the simulator. A
    /// stopped rebase's branch is written where its git path names it, in a directory under
    /// `dir` that stands for `.git`.
    #[must_use]
    pub fn install(&self, dir: &Path) -> Installed {
        let scenario = dir.join("git-scenario.json");
        self.with_git_files(dir).write(&scenario);
        let _ = fs::remove_file(dir.join(LOCKS_FILE));
        let _ = fs::remove_file(dir.join(UNSCRIPTED_FILE));
        let search_path = git_executable()
            .parent()
            .expect("the executable lies in a directory")
            .to_path_buf();
        Installed {
            scenario,
            search_path,
        }
    }

    /// The scenario with the files of a stopped rebase written under `dir`, and its git
    /// directory set there.
    fn with_git_files(&self, dir: &Path) -> Self {
        let mut scenario = self.clone();
        let Some(repository) = scenario.repository.as_mut() else {
            return scenario;
        };
        let Some(stopped) = repository.stopped.as_ref() else {
            return scenario;
        };
        let Some(head_name) = stopped.head_name.clone() else {
            return scenario;
        };
        let git_dir = dir.join("git-dir");
        let rebase = git_dir.join("rebase-merge");
        fs::create_dir_all(&rebase).expect("the git directory is created");
        let mut files = vec![("head-name", head_name)];
        if let Some([onto, orig_head]) = stopped.sides.clone() {
            files.extend([("onto", onto), ("orig-head", orig_head)]);
        }
        for (name, held) in files {
            fs::write(rebase.join(name), format!("{held}\n"))
                .expect("a file of the rebase is written");
        }
        repository.git_dir = Some(git_dir.to_string_lossy().into_owned());
        scenario
    }
}

impl Installed {
    /// The locks the simulator recorded since the scenario was installed, in the order the calls
    /// took them.
    #[must_use]
    pub fn locks(&self) -> Vec<String> {
        fs::read_to_string(self.scenario.with_file_name(LOCKS_FILE))
            .map(|text| text.lines().map(str::to_owned).collect())
            .unwrap_or_default()
    }

    /// Gives `command` a search path whose only `git` is the simulator, and the scenario.
    pub fn apply<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env("PATH", &self.search_path)
            .env(SCENARIO_ENV, &self.scenario)
    }

    /// A `git` command that reaches the simulator alone, scripted with this scenario.
    #[must_use]
    pub fn git(&self) -> Command {
        let mut command = Command::new("git");
        self.apply(&mut command);
        command
    }
}
