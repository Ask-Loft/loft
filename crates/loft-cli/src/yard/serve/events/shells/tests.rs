use super::*;
use std::sync::mpsc;

fn tool(session: &str, second: u32, work: Option<&str>) -> Event {
    let kind = if work.is_some() {
        "tool.start"
    } else {
        "tool.end"
    };
    Event::read(
        &json!({"kind":kind,"call":"same","session":session,"dir":std::env::temp_dir(),
            "at":format!("2026-01-01T10:00:{second:02}Z"), "shellWork":work}),
    )
    .unwrap()
}

fn ended(tree: &mut Tree, work: &str) {
    tree.hear(&tool("one", 2, Some(work)), "main", true);
    tree.hear(&tool("one", 4, None), "main", true);
}

#[test]
fn only_a_write_in_the_calls_inclusive_seconds_counts_when_git_answers() {
    let mut tree = Tree::default();
    ended(&mut tree, "write");
    let call = &tree.queued[0];
    let first = call.start.unix_seconds();
    assert!(call.edited(Some(&[first])));
    assert!(call.edited(Some(&[first + 2])));
    assert!(!call.edited(Some(&[first - 1, first + 3])));
    assert!(!call.edited(Some(&[])));
    assert!(call.edited(None));
    let mut script = Tree::default();
    ended(&mut script, "compare");
    assert!(!script.queued[0].edited(None));
}

#[test]
fn overlapping_agents_leave_only_their_explicit_writes() {
    let mut tree = Tree::default();
    tree.hear(&tool("one", 1, Some("compare")), "main", true);
    tree.hear(&tool("two", 2, Some("write")), "main", true);
    tree.hear(&tool("one", 3, None), "main", true);
    tree.hear(&tool("two", 4, None), "main", true);
    let edits = tree.poll(Path::new("unused"), Duration::ZERO);
    assert!(tree.running.is_none());
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].agent.session, "two");
    let mut git = Tree::default();
    ended(&mut git, "explicit");
    assert_eq!(git.poll(Path::new("unused"), Duration::ZERO).len(), 1);
    assert!(git.running.is_none());
}

#[test]
fn comparison_needs_both_ends_of_a_call_in_a_task() {
    let mut tree = Tree::default();
    tree.hear(&tool("one", 1, Some("write")), "main", false);
    tree.hear(&tool("one", 2, None), "main", false);
    tree.hear(&tool("one", 3, Some("write")), "main", true);
    tree.hear(&tool("two", 4, None), "main", true);
    assert!(tree.queued.is_empty());
}

#[test]
fn a_running_status_holds_the_next_comparison_for_the_same_tree() {
    let mut tree = Tree::default();
    let (send, recv) = mpsc::channel();
    tree.running = Some(Run {
        calls: Vec::new(),
        worker: thread::spawn(move || recv.recv().unwrap()),
    });
    ended(&mut tree, "compare");
    assert!(tree.poll(Path::new("unused"), Duration::ZERO).is_empty());
    assert_eq!(tree.queued.len(), 1);
    send.send(Ok(vec![])).unwrap();
    tree.running.take().unwrap().worker.join().unwrap().unwrap();
}

#[test]
fn only_two_consecutive_timeouts_suspend_comparisons_for_ten_minutes() {
    let mut tree = Tree::default();
    let now = Duration::from_secs(30);
    let timeout = || Err(io::ErrorKind::TimedOut.into());
    for result in [timeout(), Ok(Vec::new()), timeout()] {
        tree.answered(now, &result);
        assert_eq!(tree.resume, Duration::ZERO);
    }
    tree.answered(now, &timeout());
    assert_eq!(tree.resume, Duration::from_secs(630));
    ended(&mut tree, "write");
    assert_eq!(
        tree.poll(Path::new("unused"), Duration::from_secs(629))
            .len(),
        1
    );
    assert!(tree.running.is_none());
}

#[test]
fn an_abandoned_call_does_not_block_another_session_after_an_hour() {
    let mut tree = Tree::default();
    let mut orphan = tool("lost", 1, Some("compare"));
    orphan.at = "2026-01-01T09:00:02Z".parse().unwrap();
    tree.hear(&orphan, "main", true);
    tree.hear(&tool("another", 1, Some("busy")), "main", true);
    assert_eq!(tree.open.len(), 2);
    tree.hear(&tool("another", 1, None), "main", true);
    ended(&mut tree, "compare");
    assert_eq!(tree.queued.len(), 1);
    assert!(tree.queued[0].comparable(&tree));
    assert!(tree.open.is_empty());
}

#[test]
fn separate_intervals_stay_separate_when_the_later_batch_arrives_first() {
    let mut tree = Tree::default();
    tree.hear(&tool("two", 20, Some("compare")), "main", true);
    tree.hear(&tool("two", 21, None), "main", true);
    ended(&mut tree, "compare");
    assert_eq!(
        tree.queued
            .iter()
            .filter(|call| call.comparable(&tree))
            .count(),
        2
    );
}

#[test]
fn an_edit_is_retried_after_a_transient_log_failure_without_repeating_git() {
    let root = std::env::temp_dir().join(format!("loft-edit-{}", uuid::Uuid::new_v4()));
    let home = Home::at(&root);
    let sessions = Sessions::default();
    let mut tree = Tree::default();
    ended(&mut tree, "explicit");
    sessions.shells().insert(root.clone(), tree);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("events"), "busy").unwrap();
    assert_eq!(
        sessions.shell_edits(&home, Duration::ZERO),
        Vec::<LogAt>::new()
    );
    std::fs::remove_file(root.join("events")).unwrap();
    let areas = sessions.shell_edits(&home, Duration::from_secs(1));
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(areas.len(), 1);
}

fn other_tree(direct: bool) -> (Sessions, PathBuf) {
    use yardlog::session::placed::Placed;
    use yardlog_store::{Place, YardStore};
    let tree = std::env::temp_dir().join("other");
    let store = YardStore::new(Place {
        tree: tree.clone(),
        branch: Some("main".into()),
        checked_out: Some("main".into()),
        common_dir: tree.join(".git"),
        git_yard: tree.join(".git/yard"),
    })
    .unwrap();
    let arrival = Arrival {
        store,
        direct,
        stage: None,
        open: vec![],
        placed: Placed::read(&json!({"cycle":"c","task":"t"})),
    };
    let sessions = Sessions::default();
    let events = [tool("one", 1, Some("compare")), tool("one", 2, None)];
    let destinations = [Some(arrival), None];
    let at = locations(&events, &destinations);
    let arrival = destinations[0].as_ref().unwrap();
    for event in &events {
        sessions.observe(event, arrival, false, &at);
    }
    (sessions, tree)
}

#[test]
fn a_fallback_log_never_supplies_a_different_worktree_for_comparison() {
    let (sessions, stage) = other_tree(false);
    assert_eq!(sessions.shells()[&stage].recent.len(), 1);
    assert!(
        sessions
            .shells()
            .values()
            .all(|tree| tree.queued.is_empty())
    );
}

#[test]
fn a_direct_stage_can_credit_only_its_tree_but_both_trees_see_the_writer() {
    let (sessions, tree) = other_tree(true);
    let all = sessions.shells();
    let stage = all.get(&tree).expect("working stage");
    assert_eq!(stage.queued.len(), 1);
    let own = all.iter().find(|(root, _)| **root != tree).unwrap().1;
    assert!(own.queued.is_empty());
    assert_eq!(own.recent.len(), 1);
}

#[test]
fn a_missing_end_still_blocks_overlapping_writers_when_the_turn_ends() {
    let mut tree = Tree::default();
    tree.hear(&tool("one", 1, Some("compare")), "main", true);
    tree.hear(&tool("two", 2, Some("write")), "main", true);
    tree.hear(&tool("one", 3, None), "main", true);
    let mut end = tool("two", 4, None);
    end.kind = "turn.end".into();
    tree.hear(&end, "main", true);
    assert!(
        tree.queued
            .iter()
            .all(|call| !call.comparable(&tree) && !call.explicit)
    );
    assert!(tree.open.is_empty());
}

#[test]
fn an_interval_older_than_retained_evidence_cannot_be_credited() {
    let mut tree = Tree::default();
    ended(&mut tree, "busy");
    for _ in 0..64 {
        tree.hear(&tool("two", 20, Some("busy")), "main", true);
        tree.hear(&tool("two", 21, None), "main", true);
    }
    ended(&mut tree, "compare");
    assert!(tree.queued.iter().all(|call| !call.comparable(&tree)));
}

#[test]
fn changing_worktree_does_not_leave_the_old_call_open() {
    let sessions = Sessions::default();
    let other = std::env::temp_dir().join("elsewhere");
    let store = yardlog_store::YardStore::new(yardlog_store::Place {
        tree: other.clone(),
        branch: Some("other".into()),
        checked_out: Some("other".into()),
        common_dir: other.join(".git"),
        git_yard: other.join(".git/yard"),
    })
    .unwrap();
    let arrival = Arrival {
        store,
        direct: true,
        stage: None,
        open: vec![],
        placed: None,
    };
    let start = tool("one", 1, Some("compare"));
    let mut end = tool("one", 2, None);
    end.dir = other.display().to_string();
    let events = [start, end];
    let destinations = [Some(arrival), None];
    let at = locations(&events, &destinations);
    let arrival = destinations[0].as_ref().unwrap();
    sessions.observe(&events[0], arrival, false, &at);
    assert!(sessions.shells().values().any(|tree| tree.open.len() == 1));
    sessions.observe(&events[1], arrival, false, &at);
    assert!(sessions.shells().values().all(|tree| tree.open.is_empty()));
}

#[test]
fn a_denial_disappears_but_a_write_before_a_failure_counts() {
    for denied in [true, false] {
        let mut tree = Tree::default();
        tree.hear(&tool("one", 1, Some("explicit")), "main", true);
        let mut end = tool("one", 3, None);
        end.posted["failed"] = json!(true);
        if denied {
            end.posted["denied"] = json!(true);
        }
        tree.hear(&end, "main", true);
        assert_eq!(tree.recent.is_empty(), denied);
        assert_eq!(
            tree.poll(Path::new("unused"), Duration::ZERO).is_empty(),
            denied
        );
    }
}

#[test]
fn a_denial_cannot_block_a_queued_or_running_comparison() {
    let mut tree = Tree::default();
    ended(&mut tree, "compare");
    let (send, recv) = mpsc::channel();
    let at = tree.queued[0].start.unix_seconds();
    tree.running = Some(Run {
        calls: std::mem::take(&mut tree.queued),
        worker: thread::spawn(move || recv.recv().unwrap()),
    });
    tree.hear(&tool("two", 3, Some("write")), "main", true);
    tree.hear(&tool("three", 6, Some("compare")), "main", true);
    tree.hear(&tool("three", 7, None), "main", true);
    assert!(tree.poll(Path::new("unused"), Duration::ZERO).is_empty());
    let mut boundary = tool("two", 8, None);
    boundary.kind = "turn.end".into();
    tree.hear(&boundary, "main", true);
    let mut end = tool("two", 8, None);
    end.posted["denied"] = json!(true);
    tree.hear(&end, "main", true);
    send.send(Ok(vec![at])).unwrap();
    let run = tree.running.take().unwrap();
    let times = run.worker.join().unwrap().unwrap();
    assert!(
        run.calls
            .into_iter()
            .next()
            .unwrap()
            .decide(&tree, Some(&times))
            .is_some()
    );
    assert!(tree.queued[0].comparable(&tree));
}

#[test]
fn two_stalled_status_queries_suspend_the_worktree_and_leave_direct_writes() {
    let root = std::env::temp_dir().join(format!("loft-stall-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let plant = software_plant::GitScenario::clean_on("main")
        .stalling_status()
        .install(&root);
    let mut tree = Tree::default();
    let git = YardGit::from_command(move || plant.git());
    for second in [10, 20] {
        let result = git.modified(&root, "main");
        tree.answered(Duration::from_secs(second), &result);
    }
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(tree.resume, Duration::from_secs(620));
    ended(&mut tree, "write");
    assert_eq!(tree.poll(&root, Duration::from_secs(619)).len(), 1);
    assert!(tree.running.is_none());
}

#[test]
fn only_a_later_turn_of_the_same_agent_bounds_an_abandoned_call() {
    let mut tree = Tree::default();
    let mut call = tool("one", 3, Some("compare"));
    call.posted["turn"] = json!("current");
    tree.hear(&call, "main", true);
    for (who, second, turn) in [
        ("one", 2, "older"),
        ("one", 3, "unclear"),
        ("two", 4, "another"),
        ("one", 5, "current"),
        ("one", 6, "later"),
    ] {
        let mut start = tool(who, second, None);
        start.kind = "turn.start".into();
        start.posted["turn"] = json!(turn);
        tree.hear(&start, "main", true);
        assert_eq!(tree.open.is_empty(), turn == "later");
    }
    assert!(tree.queued.is_empty());
    assert_eq!(
        tree.recent[0].end.unix_seconds(),
        call.at.unix_seconds() + 3
    );
}

#[test]
fn an_end_without_an_open_log_closes_the_call_without_credit() {
    for kind in ["tool.end", "turn.end", "subagent.end", "turn.start"] {
        let sessions = Sessions::default();
        let mut tree = Tree::default();
        tree.hear(&tool("one", 2, Some("explicit")), "main", true);
        let mut end = tool("one", 3, None);
        end.kind = kind.into();
        let root = std::env::temp_dir();
        sessions.shells().insert(root.clone(), tree);
        sessions.unkept(&end, true);
        let all = sessions.shells();
        let tree = &all[&root];
        assert!(tree.open.is_empty() && tree.queued.is_empty(), "{kind}");
        assert_eq!(tree.recent.len(), 1);
    }
}

#[test]
fn closing_the_oldest_call_keeps_the_rest_in_arrival_order_for_eviction() {
    let mut tree = Tree::default();
    for n in 0..64 {
        tree.hear(
            &tool(&format!("agent-{n}"), 1, Some("compare")),
            "main",
            true,
        );
    }
    tree.hear(&tool("agent-0", 2, None), "main", true);
    for n in 64..66 {
        tree.hear(
            &tool(&format!("agent-{n}"), 3, Some("compare")),
            "main",
            true,
        );
    }
    assert_eq!(tree.open.len(), 64);
    assert!(!tree.open.iter().any(|call| call.agent.session == "agent-1"));
    assert!(
        tree.open
            .iter()
            .any(|call| call.agent.session == "agent-63")
    );
}
