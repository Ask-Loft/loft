//! The time that the runs of a test share: the Software Plant's side and the clock port's, each
//! held to the other. A run here is this test binary started again, which reads its clock from
//! its environment as `loft` does.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{env, thread};

use loft_ports::PortError;
use loft_ports::clock::{Clock as _, SystemClock};
use loft_ports::lock;
use software_plant::SharedTime;

use crate::common::Scratch;

const START: u64 = 1_700_000_000;
/// The environment variable that tells this test binary, run again as a run, what to do.
const RUN_ENV: &str = "LOFT_PORTS_RUN";

/// A run under way. It is killed as the test ends, however the test ends.
struct Run {
    child: Child,
    said: PathBuf,
}

impl Run {
    /// Starts a run that shares `time` and does `task` on `subject`.
    fn start(scratch: &Scratch, time: &SharedTime, task: &str, subject: &str) -> Self {
        let said = scratch.0.join(format!("said-{task}-{}", unique()));
        let mut command = Command::new(env::current_exe().unwrap());
        command
            .args([
                "shared_time::a_run",
                "--exact",
                "--include-ignored",
                "--nocapture",
            ])
            .env(RUN_ENV, format!("{task}\n{subject}\n{}", said.display()))
            .stdout(Stdio::null());
        time.clock().apply(&mut command);
        Self {
            child: command.spawn().unwrap(),
            said,
        }
    }

    fn process(&self) -> u32 {
        self.child.id()
    }

    /// What the run said, line by line, once it ended.
    fn said(mut self) -> Vec<String> {
        assert!(self.child.wait().unwrap().success(), "the run failed");
        let said = fs::read_to_string(&self.said).unwrap();
        said.lines().map(str::to_owned).collect()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn unique() -> usize {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// What this test binary does as a run. Started any other way, it does nothing.
#[test]
#[ignore = "started by the tests that need a run of their own"]
fn a_run() {
    let Ok(task) = env::var(RUN_ENV) else {
        return;
    };
    let lines: Vec<&str> = task.lines().collect();
    let [task, subject, said] = lines[..] else {
        panic!("an unknown task {lines:?}");
    };
    let clock = SystemClock::from_env();
    let read = || format!("{} {}", clock.now().unwrap(), clock.elapsed().as_nanos());
    let before = read();
    match task {
        "wait" => clock.wait(Duration::from_secs(subject.parse().unwrap())),
        "lock" => drop(lock::lock(Path::new(subject)).unwrap()),
        "try" => {
            while lock::try_lock(Path::new(subject)).unwrap().is_none() {
                clock.wait_for_lock(Path::new(subject), Duration::from_millis(50));
            }
        }
        other => panic!("an unknown task {other}"),
    }
    if task != "wait" {
        clock.wait(Duration::from_secs(1));
    }
    fs::write(said, format!("{before}\n{}", read())).unwrap();
}

fn started() -> (Scratch, SharedTime) {
    let scratch = Scratch::new();
    let time = SharedTime::starting(&scratch.0.join("clock"), START);
    (scratch, time)
}

fn until_waits(time: &SharedTime, run: &Run) {
    time.until("the run waits", |waiting| {
        waiting
            .iter()
            .any(|wait| wait.process == run.process())
            .then_some(())
    });
}

#[test]
fn two_runs_under_way_at_once_read_the_one_time_which_stands_still_until_the_test_moves_it() {
    let (scratch, time) = started();
    let runs = [(); 2].map(|()| Run::start(&scratch, &time, "wait", "10"));
    for run in &runs {
        until_waits(&time, run);
    }
    time.advance(Duration::from_secs(25));
    for run in runs {
        // The nanoseconds since the run began show a time that moved on by itself.
        assert_eq!(
            run.said(),
            ["1700000000 0", "1700000025 25000000000"].map(str::to_owned)
        );
    }
}

#[test]
fn a_wait_goes_on_while_the_time_is_short_of_its_end_and_ends_once_the_time_reaches_it() {
    let (scratch, time) = started();
    let long = Run::start(&scratch, &time, "wait", "10");
    until_waits(&time, &long);
    for _ in 0..9 {
        time.advance(Duration::from_secs(1));
        // A run that comes, waits and ends meanwhile gives the long one time to end too early.
        let short = Run::start(&scratch, &time, "wait", "0");
        drop(short.said());
        until_waits(&time, &long);
    }
    time.advance(Duration::from_secs(1));
    assert_eq!(long.said()[1], "1700000010 10000000000");
}

#[test]
fn the_test_moves_the_time_to_the_end_of_the_wait_that_ends_first() {
    let (scratch, time) = started();
    let long = Run::start(&scratch, &time, "wait", "20");
    let short = Run::start(&scratch, &time, "wait", "7");
    until_waits(&time, &long);
    until_waits(&time, &short);
    for (run, end) in [(short, 7), (long, 20)] {
        let ended = time.advance_to_next_end().unwrap();
        assert_eq!(ended.process, run.process());
        assert_eq!(time.now(), Duration::from_secs(START + end));
        assert!(run.said()[1].starts_with(&format!("{} ", START + end)));
    }
    assert_eq!(time.advance_to_next_end(), None);
}

#[test]
fn the_test_learns_which_lock_a_run_waits_for_and_no_longer_once_the_run_has_it() {
    for (task, timed) in [("lock", false), ("try", true)] {
        let (scratch, time) = started();
        let path = scratch.0.join("its.lock");
        let held = lock::lock(&path).unwrap();
        let run = Run::start(&scratch, &time, task, path.to_str().unwrap());
        let wait = time.until_waits_for(run.process(), &path);
        assert_eq!(wait.until.is_some(), timed, "{task}: {wait:?}");
        assert!(!wait.is_for(&scratch.0.join("another.lock")));
        drop(held);
        if timed {
            time.advance_to_next_end();
        }
        // The run goes on to another wait, which is then the one wait it is told to make.
        let next = time.until("the run has the lock and waits again", |waiting| {
            let mut again = waiting.iter().filter(|again| !again.is_for(&path));
            again.next().map(|_| waiting.to_vec())
        });
        assert_eq!(next.len(), 1, "{task}: {next:?}");
        time.advance_to_next_end();
        run.said();
    }
}

#[test]
fn a_run_that_was_killed_as_it_waited_is_no_longer_told_of() {
    let (scratch, time) = started();
    let mut run = Run::start(&scratch, &time, "wait", "10");
    until_waits(&time, &run);
    let wait = time.waiting().remove(0);
    run.child.kill().unwrap();
    run.child.wait().unwrap();
    assert_eq!(time.waiting(), []);
    let left = time.dir().join(format!("waits/{}.json", wait.id));
    assert!(
        left.is_file(),
        "the run took its file away as it was killed"
    );
}

#[test]
fn a_directory_that_holds_no_time_is_refused_by_the_name_of_loft_clock() {
    let scratch = Scratch::new();
    for held in [None, Some(""), Some("soon")] {
        if let Some(held) = held {
            scratch.put("time", held);
        }
        let error = SystemClock::shared_in(&scratch.0).now().unwrap_err();
        assert!(matches!(error, PortError::SharedTime(_)), "{error}");
        assert!(error.to_string().contains("LOFT_CLOCK"), "{error}");
    }
}

#[test]
fn a_run_whose_time_goes_goes_on_by_the_system_clock() {
    let (_scratch, time) = started();
    let clock = SystemClock::shared_in(time.dir());
    let (ended, ends) = mpsc::channel();
    thread::spawn({
        let clock = clock.clone();
        move || {
            clock.wait(Duration::from_millis(300));
            ended.send(()).unwrap();
        }
    });
    time.until("the wait begins", |waiting| waiting.first().map(|_| ()));
    drop(time);
    // The limit only fails: a wait that knew no time of its own would never end.
    ends.recv_timeout(Duration::from_secs(60))
        .expect("the wait under way ends by the system clock");
    let later = Instant::now();
    clock.wait(Duration::from_millis(300));
    assert!(later.elapsed() >= Duration::from_millis(300));
    assert!(clock.now().unwrap() >= START);
}
