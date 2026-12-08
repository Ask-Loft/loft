//! A scratch repository in which the quality gate's binary runs, unchanged, with the git
//! simulator and the toolchain simulator as the only programs on its search path.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use loft_ports::git::Git;
use software_plant::toolchain::{InstalledToolchain, ToolReply};
use software_plant::{GitScenario, Installed, ToolchainScenario, git_executable};

/// The directory of the page's tests, whose installed packages its steps need.
pub const PAGE_TESTS: &str = "crates/loft-cli/yard-page-tests";

/// The commit at which a scripted branch left `develop`.
pub const BASE: &str = "1f2e3d4c5b6a79881f2e3d4c5b6a79881f2e3d4c";

/// The programs the gate runs and the tools it looks for on the search path.
const PROGRAMS: [&str; 5] = ["cargo", "cargo-nextest", "deslop-please", "npm", "claude"];

/// A scenario in which each program the gate runs, and each tool it looks for, is present and
/// passes.
#[must_use]
pub fn passing() -> ToolchainScenario {
    answering(PROGRAMS.into_iter())
}

/// The scenario of [`passing`] without `program`.
#[must_use]
pub fn passing_without(program: &str) -> ToolchainScenario {
    answering(PROGRAMS.into_iter().filter(|name| *name != program))
}

/// A scenario in which `scripts/deslop.sh` and each of `programs` passes.
fn answering<'a>(programs: impl Iterator<Item = &'a str>) -> ToolchainScenario {
    programs.fold(
        ToolchainScenario::default().answering("deslop.sh", &[], ToolReply::exits(0)),
        |scenario, name| scenario.answering(name, &[], ToolReply::exits(0)),
    )
}

/// What a run wrote on standard error.
pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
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
    Git::from_command(move || {
        let mut command = Command::new(git_executable());
        installed.apply(&mut command);
        command
    })
}

/// One scratch repository with its simulators.
pub struct Fixture {
    pub root: PathBuf,
    pub tools: InstalledToolchain,
    git: Installed,
    _scratch: Scratch,
}

impl Fixture {
    /// A repository named for the test `name`, with `git` and `tools` scripted, the page's tests'
    /// directory and their installed packages, and `scripts/deslop.sh` placed.
    pub fn new(name: &str, git: &GitScenario, tools: &ToolchainScenario) -> Self {
        let scratch = Scratch::new(name);
        let base = scratch.path();
        let root = base.join("repository");
        for dir in ["git", "tools"] {
            fs::create_dir_all(base.join(dir)).unwrap();
        }
        fs::create_dir_all(root.join(PAGE_TESTS).join("node_modules")).unwrap();
        let root = root.canonicalize().unwrap();
        let tools = tools.install(&base.join("tools"));
        tools.place(&root.join("scripts/deslop.sh"));
        Self {
            git: git.install(&base.join("git")),
            tools,
            root,
            _scratch: scratch,
        }
    }

    /// A repository with a crate directory for each of `crates`, in which the branch changed
    /// `paths` since it left `develop`.
    pub fn changed(name: &str, crates: &[&str], paths: &[&str]) -> Self {
        let scenario = GitScenario::clean_on("feature")
            .base("develop", BASE)
            .changed_since("develop", paths);
        Self::new(name, &scenario, &passing()).with_crates(crates)
    }

    /// The same repository with a crate directory, holding its manifest, for each of `names`,
    /// each a member of the workspace.
    pub fn with_crates(self, names: &[&str]) -> Self {
        let members: Vec<String> = names
            .iter()
            .map(|name| format!("    \"crates/{name}\",\n"))
            .collect();
        fs::write(
            self.root.join("Cargo.toml"),
            format!("[workspace]\nmembers = [\n{}]\n", members.concat()),
        )
        .unwrap();
        for name in names {
            let dir = self.root.join("crates").join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\n"),
            )
            .unwrap();
        }
        self
    }

    /// The same repository without the installed packages of the page's tests.
    pub fn without_page_packages(self) -> Self {
        fs::remove_dir_all(self.root.join(PAGE_TESTS).join("node_modules")).unwrap();
        self
    }

    /// Runs the gate with `args` from `dir`, a directory of the repository.
    pub fn run(&self, args: &[&str], dir: &Path) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_plant-quality-gate"));
        self.git.apply(&mut command);
        self.tools.apply(&mut command);
        let path =
            env::join_paths([self.tools.search_path(), self.git.search_path.clone()]).unwrap();
        fs::create_dir_all(dir).unwrap();
        command
            .env("PATH", path)
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap()
    }

    /// Runs the gate with `args` from the repository's top directory.
    pub fn run_at_top(&self, args: &[&str]) -> Output {
        self.run(args, &self.root)
    }

    /// The lines a dry run with `args` printed, after it succeeded, and what it wrote on standard
    /// error.
    pub fn dry_run(&self, args: &[&str]) -> (Vec<String>, String) {
        let output = self.run_at_top(args);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let lines = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        (lines, stderr(&output))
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
