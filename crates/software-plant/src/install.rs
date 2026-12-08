//! Putting a simulator in front of the binary under test.

use std::collections::hash_map::DefaultHasher;
use std::env;
use std::fs;
use std::hash::Hasher;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::sync::OnceLock;

use plant_fixture_cache::{Inputs, cached};

use crate::git::{GitScenario, LOCKS_FILE, SCENARIO_ENV};

/// How often a build is retried when another test process is re-linking its output.
const ATTEMPTS: usize = 5;

/// The simulator's `git` executable, built on first use by the Cargo that builds the tests and
/// copied, named by its content, to a directory of its own beside Cargo's output. Cargo re-links
/// its own output on every build, even one with nothing to do, so test processes building at
/// once would otherwise run a file that is briefly missing.
///
/// # Panics
///
/// The executable cannot be built or copied.
#[must_use]
pub fn git_executable() -> &'static Path {
    &executables()[0]
}

/// The browser simulator's executable, built and copied as [`git_executable`] is.
///
/// # Panics
///
/// The executable cannot be built or copied.
#[must_use]
pub fn browser_executable() -> &'static Path {
    &executables()[1]
}

/// The toolchain simulator's executable, built and copied as [`git_executable`] is.
///
/// # Panics
///
/// The executable cannot be built or copied.
#[must_use]
pub fn toolchain_executable() -> &'static Path {
    &executables()[2]
}

/// The simulators, by the names of their binaries.
const NAMES: [&str; 3] = ["git", "browser", "toolchain"];

/// The simulators' executables, `git`, `browser` and `toolchain`. A test process finds them in
/// the fixture cache's entry for its own test binary, which the first process of that binary
/// fills by building them in one run of Cargo: every process running Cargo would queue on its
/// build lock. The entry's inputs are what can change the executables without relinking the test
/// binary, the simulators' `src/bin` files, and the test binary itself, which relinks whenever
/// the simulators' library or anything beneath it changes.
fn executables() -> &'static [PathBuf; 3] {
    static BUILT: OnceLock<[PathBuf; 3]> = OnceLock::new();
    BUILT.get_or_init(|| {
        let exe = env::current_exe().expect("the running test names its executable");
        let name = exe
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let entry = cached(&format!("software-plant-{name}"), &inputs(&exe), |dir| {
            let named: Vec<String> = built()
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            fs::write(dir.join(LISTED), named.join("\n")).expect("the executables are listed");
        });
        listed(&entry).unwrap_or_else(built)
    })
}

/// The file of a cache entry that names the executables, one per line in the order of [`NAMES`].
const LISTED: &str = "executables";

/// What the executables are built from, beyond what the test binary `exe` links.
fn inputs(exe: &Path) -> Inputs {
    let meta = fs::metadata(exe).expect("the running test's executable is read");
    let stamp = format!("{} {:?}", meta.len(), meta.modified().ok());
    let mut inputs = Inputs::default().bytes("test binary", stamp.as_bytes());
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bin");
    let mut sources: Vec<PathBuf> = fs::read_dir(&bin)
        .expect("the simulators' sources are read")
        .map(|entry| entry.expect("the simulators' sources are read").path())
        .collect();
    sources.sort();
    for source in sources {
        inputs = inputs.file(&source);
    }
    inputs
}

/// The executables the cache entry names, where each is still there.
fn listed(entry: &Path) -> Option<[PathBuf; 3]> {
    let text = fs::read_to_string(entry.join(LISTED)).ok()?;
    let paths: Vec<PathBuf> = text.lines().map(PathBuf::from).collect();
    let paths: [PathBuf; 3] = paths.try_into().ok()?;
    paths.iter().all(|path| path.is_file()).then_some(paths)
}

/// The simulators built in one run of Cargo and copied, each named by its content, retried while
/// another process re-links Cargo's output.
fn built() -> [PathBuf; 3] {
    let mut last = None;
    for _ in 0..ATTEMPTS {
        let built = build(NAMES);
        let copies: io::Result<Vec<PathBuf>> = built
            .iter()
            .zip(NAMES)
            .map(|(path, name)| stable_copy(path, name))
            .collect();
        match copies {
            Ok(copies) => return copies.try_into().expect("one copy for each simulator"),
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

/// Copies the executable to `software-plant/<content>/<name>` beside it, unless a copy of the same
/// content is there already, and names the copy.
fn stable_copy(built: &Path, name: &str) -> io::Result<PathBuf> {
    let bytes = fs::read(built)?;
    let mut hasher = DefaultHasher::new();
    hasher.write(&bytes);
    let dir = built
        .parent()
        .expect("the executable lies in a directory")
        .join("software-plant")
        .join(format!("{:016x}", hasher.finish()));
    let path = dir.join(name);
    if !path.is_file() {
        fs::create_dir_all(&dir)?;
        let partial = dir.join(format!("{name}.{}.partial", process::id()));
        fs::copy(built, &partial)?;
        fs::rename(&partial, &path)?;
    }
    Ok(path)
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
        let Some(head_name) = repository
            .stopped
            .as_ref()
            .and_then(|s| s.head_name.clone())
        else {
            return scenario;
        };
        let git_dir = dir.join("git-dir");
        let rebase = git_dir.join("rebase-merge");
        fs::create_dir_all(&rebase).expect("the git directory is created");
        fs::write(rebase.join("head-name"), format!("{head_name}\n"))
            .expect("the rebased branch is written");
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
}
