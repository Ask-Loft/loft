//! The quality gate's steps: the commands that CI's jobs `rust`, `architecture`, `page` and
//! `plugin` run for a pull request, apart from those that install a tool.
//! A guard holds this table equal to the workflow, so a check is added here and in CI together.

/// What a step needs before it can run, and the instruction that provides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Nothing beyond the toolchain that runs the gate.
    Nothing,
    /// A program on the search path.
    Program {
        name: &'static str,
        instruction: &'static str,
    },
    /// A directory beside the step's own, from the repository's top directory.
    Directory {
        path: &'static str,
        instruction: &'static str,
    },
}

/// One step of the quality gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// The step's name, as the report names it.
    pub name: &'static str,
    /// The CI job that runs the same command.
    pub job: &'static str,
    /// The command, words separated by single spaces, as CI writes it.
    pub command: &'static str,
    /// The directory the command runs in, from the repository's top directory; empty for the top.
    pub dir: &'static str,
    /// What the step needs before it runs.
    pub needs: Need,
    /// The paths whose change the step checks, as prefixes from the top directory; empty for a
    /// step that checks the whole repository.
    pub triggers: &'static [&'static str],
    /// Whether the step runs with a fresh, empty home directory, as CI runs it.
    pub fresh_home: bool,
    /// The variables the step runs with, as its CI job sets them.
    pub env: &'static [(&'static str, &'static str)],
    /// Whether the step runs the workspace's tests, and so takes the run's selection of them.
    pub tests: bool,
    /// Whether the step checks the branch against its base, and so takes a focused run's base as
    /// `--base`.
    pub base: bool,
}

/// The directory of the Yard page's tests.
const PAGE_TESTS: &str = "crates/loft-cli/yard-page-tests";
/// What the page's steps check.
const PAGE: &[&str] = &[
    "crates/loft-cli/yard-page/",
    "crates/loft-cli/yard-page-tests/",
];
/// What the Rust code is: the crates, the workspace's manifest and lock, and the toolchain.
const RUST: &[&str] = &["crates/", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml"];
/// What the real half of the rust-analyzer simulator's contract holds to rust-analyzer: the check,
/// the simulator, the dependencies and toolchain they are built with, and the nextest profile
/// that selects the contract's tests.
const UNUSED_EXPORTS_CONTRACT: &[&str] = &[
    "crates/plant-unused-exports/",
    "crates/software-plant/",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    ".config/nextest.toml",
];
/// What the plugin's steps check.
const PLUGIN: &[&str] = &["plugins/claude/"];
/// What the agent review's runner and its tests are.
const AGENT_REVIEW: &[&str] = &["scripts/agent-review/"];
/// The installed packages the page's steps need.
const PAGE_PACKAGES: Need = Need::Directory {
    path: "crates/loft-cli/yard-page-tests/node_modules",
    instruction: "run `npm ci` in crates/loft-cli/yard-page-tests",
};
/// The variables the plugin's job sets for its steps.
const PLUGIN_ENV: &[(&str, &str)] = &[("CI", "true")];
/// The program the unused-exports check and the real half of its simulator's contract need.
const RUST_ANALYZER: Need = Need::Program {
    name: "rust-analyzer",
    instruction: "run `rustup component add rust-analyzer`",
};
/// The program the plugin's steps need.
const CLAUDE: Need = Need::Program {
    name: "claude",
    instruction: "install Claude Code, which provides the `claude` program",
};

/// A step of the whole repository that needs nothing but the toolchain.
const fn plain(name: &'static str, job: &'static str, command: &'static str) -> Step {
    Step {
        name,
        job,
        command,
        dir: "",
        needs: Need::Nothing,
        triggers: &[],
        fresh_home: false,
        env: &[],
        tests: false,
        base: false,
    }
}

/// The steps, in the order they run: each job's steps in that job's order.
pub const STEPS: &[Step] = &[
    plain("fmt", "rust", "cargo fmt --all -- --check"),
    Step {
        base: true,
        ..plain("branch-rules", "rust", "cargo run -q -p plant-branch-rules")
    },
    plain(
        "clippy",
        "rust",
        "cargo clippy --workspace --all-targets -- -D warnings",
    ),
    Step {
        needs: RUST_ANALYZER,
        triggers: RUST,
        ..plain(
            "unused-exports",
            "rust",
            "cargo run -q -p plant-unused-exports",
        )
    },
    Step {
        needs: Need::Program {
            name: "deslop-please",
            instruction: "run `scripts/deslop.sh install`",
        },
        ..plain("architecture", "architecture", "scripts/deslop.sh")
    },
    Step {
        needs: Need::Program {
            name: "cargo-shear",
            instruction: "run `scripts/shear.sh install`",
        },
        ..plain("dependencies", "architecture", "scripts/shear.sh")
    },
    Step {
        needs: Need::Program {
            name: "cargo-nextest",
            instruction: "run `cargo install cargo-nextest --locked`",
        },
        tests: true,
        ..plain("tests", "rust", "cargo nextest run --workspace")
    },
    Step {
        needs: RUST_ANALYZER,
        triggers: UNUSED_EXPORTS_CONTRACT,
        ..plain(
            "unused-exports-contract",
            "rust",
            "cargo nextest run --workspace --profile unused-exports-contract --run-ignored only",
        )
    },
    Step {
        triggers: RUST,
        ..plain(
            "docs",
            "rust",
            "cargo doc --workspace --no-deps --document-private-items",
        )
    },
    Step {
        needs: Need::Program {
            name: "python3",
            instruction: "install Python 3, which provides the `python3` program",
        },
        triggers: AGENT_REVIEW,
        ..plain(
            "agent-review",
            "rust",
            "python3 -m unittest discover -s scripts/agent-review",
        )
    },
    plain(
        "loft-fmt",
        "rust",
        "cargo run -q -p loft-cli -- fmt --check",
    ),
    plain(
        "loft-check",
        "rust",
        "cargo run -q -p loft-cli -- check --fail-on warning",
    ),
    plain(
        "loft-reconcile",
        "rust",
        "cargo run -q -p loft-cli -- reconcile --fail-on warning",
    ),
    Step {
        dir: PAGE_TESTS,
        needs: PAGE_PACKAGES,
        triggers: PAGE,
        ..plain("page-tests", "page", "npm test")
    },
    Step {
        dir: PAGE_TESTS,
        needs: PAGE_PACKAGES,
        triggers: PAGE,
        ..plain("page-types", "page", "npm run types")
    },
    Step {
        needs: CLAUDE,
        triggers: PLUGIN,
        fresh_home: true,
        env: PLUGIN_ENV,
        ..plain(
            "plugin-validate",
            "plugin",
            "claude plugin validate plugins/claude/loft",
        )
    },
    Step {
        needs: CLAUDE,
        triggers: PLUGIN,
        fresh_home: true,
        env: PLUGIN_ENV,
        ..plain(
            "plugin-test",
            "plugin",
            "claude plugin test plugins/claude/loft",
        )
    },
];

/// The jobs whose commands the steps hold.
pub const JOBS: &[&str] = &["rust", "architecture", "page", "plugin"];
