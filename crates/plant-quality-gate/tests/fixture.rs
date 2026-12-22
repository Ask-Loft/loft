//! A scratch repository in which the quality gate's binary runs, unchanged, with the git
//! simulator and the toolchain simulator as the only programs on its search path.

use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use loft_ports::git::Git;
use plant_quality_gate::plan::plan;
use plant_quality_gate::steps::{Need, STEPS};
use software_plant::toolchain::{InstalledToolchain, ToolReply};
use software_plant::{GitScenario, Installed, ToolchainScenario};

/// The directory of the page's tests, whose installed packages its steps need.
pub const PAGE_TESTS: &str = "crates/loft-cli/yard-page-tests";

/// The commit at which a scripted branch left `develop`.
pub const BASE: &str = "1f2e3d4c5b6a79881f2e3d4c5b6a79881f2e3d4c";

/// The programs the gate's steps run, and the tools they look for on the search path.
fn programs() -> BTreeSet<&'static str> {
    STEPS
        .iter()
        .flat_map(|step| {
            let program = step
                .command
                .split(' ')
                .next()
                .filter(|word| !word.starts_with("scripts/"));
            let needed = match step.needs {
                Need::Program { name, .. } => Some(name),
                Need::Nothing | Need::Directory { .. } => None,
            };
            program.into_iter().chain(needed)
        })
        .collect()
}

/// The scripts of the repository that the gate's steps run, by file name, placed in each
/// fixture's repository.
fn scripts() -> impl Iterator<Item = &'static str> {
    STEPS
        .iter()
        .filter_map(|step| step.command.strip_prefix("scripts/"))
}

/// A scenario in which each program the gate runs, and each tool it looks for, is present and
/// passes.
#[must_use]
pub fn passing() -> ToolchainScenario {
    answering(programs().into_iter())
}

/// The scenario of [`passing`] without `program`.
#[must_use]
pub fn passing_without(program: &str) -> ToolchainScenario {
    answering(programs().into_iter().filter(|name| *name != program))
}

/// A scenario in which each of the scripts and each of `programs` passes.
fn answering(programs: impl Iterator<Item = &'static str>) -> ToolchainScenario {
    scripts()
        .chain(programs)
        .fold(ToolchainScenario::default(), |scenario, name| {
            scenario.answering(name, &[], ToolReply::exits(0))
        })
}

/// What a run wrote on standard error.
pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Whether `command` is the test step's, as a dry run prints it, or as the toolchain simulator
/// records it without its leading `cargo `: the run of the workspace's tests, and not the run of
/// the rust-analyzer contract's real half, which starts the same way.
pub fn is_test_step(command: &str) -> bool {
    let command = command.strip_prefix("cargo ").unwrap_or(command);
    command.starts_with("nextest run --workspace") && !command.contains("--run-ignored")
}

/// A fresh directory for one test, resolved on disk and removed when it is dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    /// A directory named for the test `name`, unique within the run.
    pub fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = env::temp_dir().join(format!(
            "plant-quality-gate-{name}-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The git simulator scripted with `scenario`, its files kept in `dir`.
pub fn simulated(scenario: &GitScenario, dir: &Path) -> Git {
    let installed = scenario.install(dir);
    Git::from_command(move || installed.git())
}

/// Writes at `root` a workspace manifest whose members are `names`, and a crate directory with
/// its manifest for each.
fn write_crates(root: &Path, names: &[&str]) {
    let members: Vec<String> = names
        .iter()
        .map(|name| format!("    \"crates/{name}\",\n"))
        .collect();
    fs::write(
        root.join("Cargo.toml"),
        format!("[workspace]\nmembers = [\n{}]\n", members.concat()),
    )
    .unwrap();
    for name in names {
        let dir = root.join("crates").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\n"),
        )
        .unwrap();
    }
}

/// A workspace of crate manifests alone, whose plans a test reads in-process.
pub struct Workspace(Scratch);

impl Workspace {
    /// A workspace named for the test `name`, holding `crates`.
    pub fn new(name: &str, crates: &[&str]) -> Self {
        let scratch = Scratch::new(name);
        write_crates(scratch.path(), crates);
        Self(scratch)
    }

    pub fn root(&self) -> &Path {
        self.0.path()
    }

    /// The commands of a focused run after `paths` changed, and its notes, one per line.
    pub fn focused(&self, paths: &[&str]) -> (Vec<String>, String) {
        let changed: BTreeSet<String> = paths.iter().map(|path| (*path).to_owned()).collect();
        let plan = plan(self.root(), Some(&changed), None);
        (plan.commands(), plan.notes().join("\n"))
    }
}

/// One scratch repository with its simulators.
pub struct Fixture {
    pub root: PathBuf,
    pub tools: InstalledToolchain,
    /// The temporary directory the gate runs with, where it keeps the lock of the test step.
    pub tmp: PathBuf,
    git: Installed,
    _scratch: Scratch,
}

impl Fixture {
    /// A repository named for the test `name`, with `git` and `tools` scripted, the page's tests'
    /// directory and their installed packages, and each script the gate runs placed.
    pub fn new(name: &str, git: &GitScenario, tools: &ToolchainScenario) -> Self {
        let scratch = Scratch::new(name);
        let base = scratch.path();
        let root = base.join("repository");
        for dir in ["git", "tools", "tmp"] {
            fs::create_dir_all(base.join(dir)).unwrap();
        }
        fs::create_dir_all(root.join(PAGE_TESTS).join("node_modules")).unwrap();
        let root = root.canonicalize().unwrap();
        let tools = tools.install(&base.join("tools"));
        for script in scripts() {
            tools.place(&root.join("scripts").join(script));
        }
        Self {
            git: git.install(&base.join("git")),
            tools,
            root,
            tmp: base.join("tmp"),
            _scratch: scratch,
        }
    }

    /// The same repository with a crate directory, holding its manifest, for each of `names`,
    /// each a member of the workspace.
    pub fn with_crates(self, names: &[&str]) -> Self {
        write_crates(&self.root, names);
        self
    }

    /// The same repository without the installed packages of the page's tests.
    pub fn without_page_packages(self) -> Self {
        fs::remove_dir_all(self.root.join(PAGE_TESTS).join("node_modules")).unwrap();
        self
    }

    /// The gate with `args`, to run from `dir`, a directory of the repository, with the
    /// simulators first on its search path and a temporary directory of its own: `TMPDIR` names
    /// it on Unix, and `TMP` and `TEMP` on Windows.
    pub fn command(&self, args: &[&str], dir: &Path) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_plant-quality-gate"));
        self.git.apply(&mut command);
        self.tools.apply(&mut command);
        fs::create_dir_all(dir).unwrap();
        command.env("PATH", self.search_path(&[]));
        for variable in ["TMPDIR", "TMP", "TEMP"] {
            command.env(variable, &self.tmp);
        }
        command.args(args).current_dir(dir);
        command
    }

    /// The search path the gate runs with: `first`, then the simulators.
    pub fn search_path(&self, first: &[PathBuf]) -> OsString {
        let simulators = [self.tools.search_path(), self.git.search_path.clone()];
        env::join_paths(first.iter().cloned().chain(simulators)).unwrap()
    }

    /// Runs the gate with `args` from `dir`, a directory of the repository.
    pub fn run(&self, args: &[&str], dir: &Path) -> Output {
        self.command(args, dir).output().unwrap()
    }

    /// Runs the gate with `args` from the repository's top directory.
    pub fn run_at_top(&self, args: &[&str]) -> Output {
        self.run(args, &self.root)
    }

    /// Each call of `program`, as the words of its arguments joined by spaces, in order.
    pub fn calls_of(&self, program: &str) -> Vec<String> {
        self.tools
            .calls()
            .into_iter()
            .filter(|call| call.program == program)
            .map(|call| call.args.join(" "))
            .collect()
    }
}
