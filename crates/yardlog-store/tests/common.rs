//! What the store tests share: scratch directories, a worktree that the git simulator scripts,
//! Yard Log written through batches of JSON, the repositories and the roots of the git contracts,
//! and a helper process that holds a lock.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use serde_json::Value;
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git, setup_git};
use yardlog::YardLog;
use yardlog::actor::act::{Agent, Time};
use yardlog::input::read_batch;
use yardlog::record::keys::{Key, YardLogKey};
use yardlog::write::{Context, Refusal, Reports, Written};
use yardlog_store::ancestry::Arrival;
use yardlog_store::git::{RootFile, YardGit};
use yardlog_store::{Place, Updated, YardStore, YardStoreError};

/// A directory removed when the test ends, named as the file system resolves it.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("yardlog-store-{}-{number}", process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self(root.canonicalize().unwrap())
    }

    pub fn put(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn snapshot(&self) -> BTreeMap<String, Vec<u8>> {
        snapshot(&self.0)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every file under `root` by its path from `root`, and every directory as an entry ending in
/// `/` with no bytes.
pub fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut entries = BTreeMap::new();
    if !root.exists() {
        return entries;
    }
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if path.is_dir() {
                entries.insert(format!("{relative}/"), Vec::new());
                pending.push(path);
            } else {
                entries.insert(relative, fs::read(&path).unwrap());
            }
        }
    }
    entries
}

/// Git as the simulator answers it from `scenario`, installed in `plant`.
pub fn simulated(scenario: &GitScenario, plant: &Path) -> YardGit {
    let installed = scenario.install(plant);
    YardGit::from_command(move || installed.git())
}

/// The key of the Yard Log the git contracts ask for.
pub const OURS: &str = "019a0000-0000-7000-8000-000000000001";
/// The key of another Yard Log, opened earlier.
pub const OTHER: &str = "019a0000-0000-7000-8000-000000000002";

/// Full commit ids, in either case, that name no commit the git contracts' repositories hold, as
/// the head a cycle recorded in a clone that never fetched it; and a shorter one, which git reads
/// as a name.
pub const ABSENT: [&str; 3] = [
    "0123456789abcdef0123456789abcdef01234567",
    "0123456789ABCDEF0123456789ABCDEF01234567",
    "0123456",
];

/// The text of a root whose key is `key`, as far as git is asked about it.
pub fn root_text(key: &str) -> String {
    format!("format: yardlog/5\nkey: {key}\nbranch: feat/x\n")
}

/// The root at `path` of the Yard Log whose key is `key`, as the store asks git for it.
pub fn root_file(path: &str, key: &str) -> RootFile {
    RootFile {
        path: path.to_owned(),
        key: YardLogKey::new(Key::parse(key).unwrap()),
    }
}

/// What one call of git printed and how it exited; the error message only where git exits 128.
fn reply(output: &Output) -> (Option<i32>, Vec<u8>, String) {
    let code = output.status.code();
    let stderr = if code == Some(128) {
        String::from_utf8_lossy(&output.stderr).into_owned()
    } else {
        String::new()
    };
    (code, output.stdout.clone(), stderr)
}

/// Asserts that real git in `dir` and the simulator, as `scenario` scripts it, answer each of
/// `calls` alike, byte for byte; a failure names `case`.
pub fn answer_alike<S: AsRef<OsStr> + Debug>(
    case: &str,
    dir: &Path,
    scenario: &GitScenario,
    calls: &[Vec<S>],
) {
    let plant = Scratch::new();
    let simulator = scenario.install(&plant.0);
    for call in calls {
        let asked = |git: &mut Command| git.arg("-C").arg(dir).args(call).output().unwrap();
        let simulated = asked(simulator.apply(&mut Command::new("git")));
        let real = asked(&mut real_git());
        assert_eq!(reply(&simulated), reply(&real), "{case}: git {call:?}");
    }
}

/// What real git prints in `repo` as it answers `args`.
pub fn printed(repo: &Path, args: &[&str]) -> String {
    String::from_utf8(git_output(repo, args).stdout).unwrap()
}

/// The repository `name` of `dir`, on `main` with no commit yet, beside whatever files it holds.
pub fn initialized(dir: &Scratch, name: &str) -> PathBuf {
    let repo = dir.0.join(name);
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    repo
}

/// A repository on `main` with no commit yet and no file.
pub fn unborn(dir: &Scratch) -> PathBuf {
    initialized(dir, "unborn")
}

/// Runs git in `repo`, as `Plant`, with every date at `at` seconds.
pub fn dated(repo: &Path, at: u64, args: &[&str]) {
    let date = format!("@{at} +0000");
    let output = setup_git()
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

/// Each commit of `repo` that a branch reaches, as git tells it: its id, when it was committed and
/// its parents.
pub fn commits(repo: &Path) -> Vec<Arrival> {
    let format = "--format=%H%x09%ct%x09%P";
    let printed = printed(repo, &["log", "--all", "--no-show-signature", format]);
    let commit = |line: &str| {
        let fields: Vec<&str> = line.split('\t').collect();
        Arrival {
            commit: fields[0].to_owned(),
            at: Time::from_unix_seconds(fields[1].parse().unwrap()).unwrap(),
            parents: fields[2].split_whitespace().map(str::to_owned).collect(),
        }
    };
    printed.lines().map(commit).collect()
}

/// `scenario`, given each commit of `repo` on its parents: the first commit, which has none, only as
/// the parent of others.
pub fn descending(scenario: GitScenario, repo: &Path) -> GitScenario {
    let commits = commits(repo);
    let on_others = commits.iter().filter(|commit| !commit.parents.is_empty());
    on_others.fold(scenario, |scenario, commit| {
        let parents: Vec<&str> = commit.parents.iter().map(String::as_str).collect();
        scenario.descending(&commit.commit, &parents)
    })
}

/// Signs the tip of `main` in `repo`, and sets git to check signatures in its log with a checker
/// that prints among the log's lines: git itself, which prints its usage when it is run as one.
/// Gives the tip's id.
pub fn sign_tip(dir: &Scratch, repo: &Path) -> String {
    let tip = printed(repo, &["cat-file", "commit", "HEAD"]);
    let (headers, message) = tip.split_once("\n\n").unwrap();
    let signature = "-----BEGIN PGP SIGNATURE-----\n \n c2ln\n -----END PGP SIGNATURE-----";
    let signed = format!("{headers}\ngpgsig {signature}\n\n{message}");
    dir.put("signed", &signed);
    let object = dir.0.join("signed").display().to_string();
    let written = printed(repo, &["hash-object", "-t", "commit", "-w", &object]);
    let written = written.trim().to_owned();
    git(repo, &["update-ref", "refs/heads/main", &written]);
    git(repo, &["config", "log.showSignature", "true"]);
    git(repo, &["config", "gpg.program", "git"]);
    written
}

/// A worktree whose top is `tree/`, with its git directory at `tree/.git`, scripted by the
/// simulator.
pub struct Tree {
    pub scratch: Scratch,
    pub plant: Scratch,
}

impl Tree {
    pub fn new() -> Self {
        let scratch = Scratch::new();
        fs::create_dir_all(scratch.0.join("tree/.git")).unwrap();
        Self {
            scratch,
            plant: Scratch::new(),
        }
    }

    pub fn top(&self) -> PathBuf {
        self.scratch.0.join("tree")
    }

    pub fn git_dir(&self) -> PathBuf {
        self.top().join(".git")
    }

    /// The scenario of this worktree on `branch`, with its git directory where it lies.
    pub fn on(&self, branch: &str) -> GitScenario {
        let mut scenario = GitScenario::clean_on(branch);
        scenario.repository.as_mut().unwrap().git_dir =
            Some(self.git_dir().to_string_lossy().into_owned());
        scenario
    }

    pub fn place(&self, scenario: &GitScenario, dir: &Path) -> Result<Place, YardStoreError> {
        Place::locate(&simulated(scenario, &self.plant.0), dir)
    }

    /// Where a call from the top of the worktree, on `branch`, reaches Yard Log.
    pub fn located(&self, branch: &str) -> Place {
        self.place(&self.on(branch), &self.top()).unwrap()
    }

    /// The store of `branch`'s Yard Log, called from the top of the worktree.
    pub fn store(&self, branch: &str) -> YardStore {
        YardStore::new(self.located(branch)).unwrap()
    }
}

/// 2026-10-22T12:00:00Z plus `seconds`.
pub fn at(seconds: u64) -> Time {
    Time::from_unix_seconds(1_792_670_400 + seconds).unwrap()
}

pub fn agent() -> Agent {
    Agent::main("session-a")
}

/// Why a test's write failed.
#[derive(Debug)]
pub enum Failed {
    Store(YardStoreError),
    Refused(Refusal),
}

impl From<YardStoreError> for Failed {
    fn from(error: YardStoreError) -> Self {
        Self::Store(error)
    }
}

/// Writes a batch to the store's Yard Log, opening it where the branch has none.
pub fn try_write(store: &YardStore, batch: &Value) -> Result<Updated<Written>, Failed> {
    try_write_with(store, None, batch)
}

/// [`write`], saving where the branch stands in git as `git` answers.
pub fn write_with_git(store: &YardStore, git: &YardGit, batch: &Value) -> Updated<Written> {
    try_write_with(store, Some(git), batch).unwrap_or_else(|failed| panic!("{failed:?}"))
}

fn try_write_with(
    store: &YardStore,
    git: Option<&YardGit>,
    batch: &Value,
) -> Result<Updated<Written>, Failed> {
    let inputs = read_batch(batch).unwrap_or_else(|faults| panic!("{faults:?}"));
    let branch = store.branch().to_owned();
    let change = |current: Option<YardLog>| {
        let mut log = current.unwrap_or_else(|| YardLog::open(&branch, "develop", at(0), agent()));
        let context = Context {
            at: at(log.root.revision + 1),
            agent: agent(),
            base: None,
            send: false,
        };
        let written = yardlog::write::write(&mut log, &inputs, &context, &Reports::new())
            .map_err(Failed::Refused)?;
        Ok((log, written))
    };
    store.update_with_git(git, change)
}

pub fn write(store: &YardStore, batch: &Value) -> Updated<Written> {
    try_write(store, batch).unwrap_or_else(|failed| panic!("{failed:?}"))
}

/// Yard Log as the store reads it.
pub fn read(store: &YardStore) -> YardLog {
    match store.read().unwrap() {
        yardlog_store::Held::Log(log) => *log,
        other => panic!("{other:?}"),
    }
}

/// The environment variable that tells this test binary, run again as a helper, what to do.
pub const HELPER_ENV: &str = "YARDLOG_STORE_HELPER";
/// The name of the test that does a helper's work.
pub const HELPER_TEST: &str = "concurrent_writes::helper";

/// This test binary, run again to take the lock of `path` and hold it until it is killed,
/// having written `ready` once it holds it.
pub fn holding(lock: &Path, ready: &Path) -> Child {
    let child = Command::new(env::current_exe().unwrap())
        .args([HELPER_TEST, "--exact", "--include-ignored", "--nocapture"])
        .env(
            HELPER_ENV,
            format!("hold\n{}\n{}", lock.display(), ready.display()),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for(ready);
    child
}

/// Waits, a few seconds at most, for `path` to be there.
pub fn wait_for(path: &Path) {
    let start = Instant::now();
    while !path.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{} never came",
            path.display()
        );
        thread::sleep(Duration::from_millis(10));
    }
}
