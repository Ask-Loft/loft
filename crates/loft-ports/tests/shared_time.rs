//! The time that the runs of a test share: the Software Plant's side and the clock port's, each
//! held to the other. A run here is this test binary started again, which reads its clock from
//! its environment as `loft` does.

use std::cell::RefCell;
use std::fs;
use std::path::Path;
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
    said: Scratch,
}

impl Run {
    /// Starts a run that shares `time` and does `task` on `subject`.
    fn start(time: &SharedTime, task: &str, subject: &str) -> Self {
        let said = Scratch::new();
        let mut command = Command::new(env::current_exe().unwrap());
        command
            .args([
                "shared_time::a_run",
                "--exact",
                "--include-ignored",
                "--nocapture",
            ])
            .env(
                RUN_ENV,
                format!("{task}\n{subject}\n{}", said.0.join("said").display()),
            )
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
    fn said(mut self, time: &SharedTime) -> Vec<String> {
        let child = RefCell::new(&mut self.child);
        let ended = time.until("the run ends", |_| child.borrow_mut().try_wait().unwrap());
        assert!(ended.success(), "the run failed");
        let said = fs::read_to_string(self.said.0.join("said")).unwrap();
        said.lines().map(str::to_owned).collect()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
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

#[test]
fn two_runs_under_way_at_once_read_the_one_time_which_stands_still_until_the_test_moves_it() {
    let (_scratch, time) = started();
    let runs = [(); 2].map(|()| Run::start(&time, "wait", "10"));
    for run in &runs {
        time.until_waits(run.process());
    }
    time.advance(Duration::from_secs(25));
    for run in runs {
        // The nanoseconds since the run began show a time that moved on by itself.
        assert_eq!(
            run.said(&time),
            ["1700000000 0", "1700000025 25000000000"].map(str::to_owned)
        );
    }
}

#[test]
fn a_wait_goes_on_while_the_time_is_short_of_its_end_and_ends_once_the_time_reaches_it() {
    let (_scratch, time) = started();
    let long = Run::start(&time, "wait", "10");
    time.until_waits(long.process());
    for _ in 0..9 {
        time.advance(Duration::from_secs(1));
        // A run that comes, waits and ends meanwhile gives the long one time to end too early.
        let short = Run::start(&time, "wait", "0");
        drop(short.said(&time));
        time.until_waits(long.process());
    }
    time.advance(Duration::from_secs(1));
    assert_eq!(long.said(&time)[1], "1700000010 10000000000");
}

#[test]
fn the_test_moves_the_time_to_the_end_of_the_wait_that_ends_first() {
    let (_scratch, time) = started();
    let long = Run::start(&time, "wait", "20");
    let short = Run::start(&time, "wait", "7");
    time.until_waits(long.process());
    time.until_waits(short.process());
    for (run, end) in [(short, 7), (long, 20)] {
        let ended = time.advance_to_next_end().unwrap();
        assert_eq!(ended.process, run.process());
        assert_eq!(time.now(), Duration::from_secs(START + end));
        assert!(run.said(&time)[1].starts_with(&format!("{} ", START + end)));
    }
    assert_eq!(time.advance_to_next_end(), None);
}

#[test]
fn the_test_learns_which_lock_a_run_waits_for_and_no_longer_once_the_run_has_it() {
    for (task, timed) in [("lock", false), ("try", true)] {
        let (scratch, time) = started();
        let path = scratch.0.join("its.lock");
        let held = lock::lock(&path).unwrap();
        let run = Run::start(&time, task, path.to_str().unwrap());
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
        run.said(&time);
    }
}

#[test]
fn a_run_that_was_killed_as_it_waited_is_no_longer_told_of() {
    let (_scratch, time) = started();
    let mut run = Run::start(&time, "wait", "10");
    let wait = time.until_waits(run.process());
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
fn a_run_whose_time_goes_waits_out_what_is_left_by_the_system_clock() {
    let (_scratch, time) = started();
    let clock = SystemClock::shared_in(time.dir());
    let hour = Duration::from_secs(3600);
    let left = Duration::from_millis(300);
    let (ended, ends) = mpsc::channel();
    thread::spawn({
        let clock = clock.clone();
        move || {
            clock.wait(hour);
            ended.send(()).unwrap();
        }
    });
    time.until_waits(std::process::id());
    time.advance(hour.saturating_sub(left));
    // The run has read the time so moved before it goes.
    assert_eq!(clock.elapsed(), hour.saturating_sub(left));
    let gone = Instant::now();
    drop(time);
    // The limit only fails: a wait that knew no time of its own would never end, and one that
    // began again as the time went would last the hour.
    ends.recv_timeout(Duration::from_secs(60))
        .expect("the wait under way ends by the system clock");
    assert!(gone.elapsed() >= left, "it ended before its end");
    let later = Instant::now();
    clock.wait(left);
    assert!(later.elapsed() >= left);
    assert!(clock.now().unwrap() >= START + 3600);
}

#[test]
fn a_time_that_does_not_parse_leaves_a_run_at_the_time_it_last_read() {
    let (_scratch, time) = started();
    let clock = SystemClock::shared_in(time.dir());
    fs::write(time.dir().join("time"), "1700000009000000000\n").unwrap();
    for _ in 0..3 {
        assert_eq!(clock.elapsed(), Duration::ZERO);
        thread::sleep(Duration::from_millis(1));
    }
    time.advance(Duration::from_secs(2));
    assert_eq!(clock.elapsed(), Duration::from_secs(2));
}

#[cfg(unix)]
#[test]
fn a_run_that_prints_more_than_a_pipe_holds_is_read_as_it_runs() {
    let (_scratch, time) = started();
    let run = Command::new("sh")
        .args(["-c", "head -c 300000 /dev/zero"])
        .stdout(Stdio::piped())
        .spawn();
    assert_eq!(time.output_of(run.unwrap()).stdout.len(), 300_000);
}
