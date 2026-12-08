//! A scratch repository in which the quality gate's binary runs, unchanged, with the git
//! simulator and the toolchain simulator as the only programs on its search path.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};

use software_plant::toolchain::{InstalledToolchain, ToolReply};
use software_plant::{GitScenario, Installed, ToolchainScenario};

/// The directory of the page's tests, whose installed packages its steps need.
pub const PAGE_TESTS: &str = "crates/loft-cli/yard-page-tests";

/// A scenario in which each program the gate runs, and each tool it looks for, is present and
/// passes.
#[must_use]
pub fn passing() -> ToolchainScenario {
    ["cargo", "deslop.sh", "deslop-please", "npm", "claude"]
        .into_iter()
        .fold(ToolchainScenario::default(), |scenario, program| {
            scenario.answering(program, &[], ToolReply::exits(0))
        })
}

/// One scratch repository with its simulators.
pub struct Fixture {
    pub root: PathBuf,
    pub tools: InstalledToolchain,
    git: Installed,
}

impl Fixture {
    /// A repository named for the test `name`, with `git` and `tools` scripted, the page's tests'
    /// directory and their installed packages, and `scripts/deslop.sh` placed.
    pub fn new(name: &str, git: &GitScenario, tools: &ToolchainScenario) -> Self {
        let base = env::temp_dir().join(format!("plant-quality-gate-{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&base);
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
        }
    }

    /// The same repository with a crate directory, holding its manifest, for each of `names`.
    pub fn with_crates(self, names: &[&str]) -> Self {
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
