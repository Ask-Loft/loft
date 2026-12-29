//! At Build with no task active, the guards hold a rebase, a merge or a pull of the base whose move
//! they cannot measure before it runs, through the Claude Yard hook, with git as the simulator
//! scripts it: a pull, which fetches first; a rebase or a merge after a fetch of the same call; one
//! that names its revision by a word the shell expands; one of a commit the local base branch holds
//! ahead of the base as git last fetched it, by any name, or of a later commit of the base; and one
//! whose move git cannot measure, or where git cannot say whether the branch holds it or what the
//! base tracks. Each is denied, saying its move cannot be measured and how to make it measurable,
//! even after the person chose a rebase, and the denial changes no file; a measured move they chose
//! goes through. At QA a move git cannot measure is denied quoting git, whatever the person chose,
//! and while a task is active any rebase or merge is, where git cannot tell what the base tracks.

use serde_json::json;
use software_plant::GitScenario;
use software_plant::git::{BaseCall, Call, YardCall};

use super::super::{PINNED, UNREADABLE, base_failing, holding};
use super::guards::denial;
use super::{
    FETCHED, MERGE_BASE, OWN, TIP, answered_with, asking, at_build, at_qa, made, moved_at_build,
    moved_base, touching_to_tip, tracking,
};
use crate::common::Scratch;
use crate::common::served::served;
use crate::common::snapshot::snapshot;
use crate::common::yard::Yard;
use crate::yard::assembly::endings::approved_to_ship;
use crate::yard::assembly::{specifying, work};

/// What the hook denies a call whose move cannot be measured with: the rule and the reason.
const UNMEASURED: [&str; 2] = ["`follow-base-unasked`", "its move cannot be measured"];

/// A pull of the base, by a merge and by a rebase.
const PULLS: [&str; 2] = [
    "git pull origin develop",
    "git pull --rebase origin develop",
];

/// A rebase and a merge of the base, each after a fetch of the same call.
const AFTER_A_FETCH: [&str; 2] = [
    "git fetch origin && git rebase origin/develop",
    "git fetch origin develop && git merge origin/develop",
];

/// A rebase and a merge of the base, each named by a word the shell expands.
const UNREAD: [&str; 2] = [
    "git rebase \"$BASE\"",
    "git merge $(git rev-parse origin/develop)",
];

/// A rebase and a merge of the base as git last fetched it, by its name.
const MEASURED: [&str; 2] = ["git rebase origin/develop", "git merge origin/develop"];

/// A rebase and a merge of the local base branch, by its name.
const LOCAL: [&str; 2] = ["git rebase develop", "git merge develop"];

/// What a denial of a move to a base commit the base as fetched does not hold says to do instead.
const ONTO: &str = "Fetch the base in a call of its own and rebase or merge onto it as fetched, \
                    `origin/develop`, in the next";

/// The reason the hook denies `command` with in `yard`, as a move it cannot measure, saying each of
/// `words`; no file of the tree, Yard Log's included, changing.
fn unmeasured(yard: &Yard, command: &str, words: &[&str]) -> String {
    let before = snapshot(&yard.scratch.0);
    let reason = denial(yard, command).unwrap_or_else(|| panic!("not denied: {command}"));
    assert!(
        snapshot(&yard.scratch.0) == before,
        "a refusal changed a file: {command}"
    );
    for words in UNMEASURED.iter().chain(words) {
        assert!(reason.contains(words), "{command}: {words}: {reason}");
    }
    reason
}

#[test]
fn at_build_with_no_task_active_a_pull_of_the_base_is_denied_saying_to_fetch_it_and_rebase_onto_it_as_fetched()
 {
    let yard = moved_at_build();
    let _served = served(&yard);
    for command in PULLS {
        let words = [
            "`git pull` would bring the base",
            "Fetch the base and rebase onto it as fetched, rather than pull",
        ];
        unmeasured(&yard, command, &words);
    }
}

#[test]
fn at_build_with_no_task_active_a_rebase_or_merge_after_a_fetch_of_the_same_call_is_denied_saying_to_fetch_in_a_call_of_its_own()
 {
    let yard = moved_at_build();
    let _served = served(&yard);
    for command in AFTER_A_FETCH {
        unmeasured(
            &yard,
            command,
            &["Fetch the base in a call of its own and rebase or merge in the next"],
        );
    }
}

#[test]
fn at_build_with_no_task_active_a_rebase_or_merge_named_by_a_word_the_guards_cannot_read_is_denied_saying_to_name_it_literally()
 {
    let yard = moved_at_build();
    let _served = served(&yard);
    for command in UNREAD {
        unmeasured(
            &yard,
            command,
            &["Name the base or the commit literally rather than as"],
        );
    }
}

#[test]
fn at_build_with_no_task_active_a_rebase_or_merge_whose_move_git_cannot_measure_is_denied_saying_so()
 {
    let mut yard = moved_at_build();
    let _served = served(&yard);
    for command in MEASURED {
        assert_eq!(denial(&yard, command), None, "measured: {command}");
    }
    // git fails where the branch left its base, as `behind` asks, or the files of `spec/` at
    // either end of the move; the denial quotes what git says.
    let measurable = yard.git.clone();
    for call in [BaseCall::MergeBase, BaseCall::ListTree] {
        yard.git = base_failing(measurable.clone(), call);
        for command in MEASURED {
            unmeasured(
                &yard,
                command,
                &["since git cannot measure it: ", UNREADABLE],
            );
        }
    }
}

#[test]
fn at_build_with_no_task_active_a_rebase_or_merge_is_denied_where_git_fails_to_say_whether_the_branch_holds_it_or_what_the_base_tracks()
 {
    let mut yard = moved_at_build();
    let _served = served(&yard);
    let measurable = yard.git.clone();
    // git fails, as on a repository whose commit graph it cannot read, the call that asks whether
    // the branch holds the revision already, or one that reads what the base or the branch tracks;
    // the denial quotes what git says.
    for call in [YardCall::IsAncestor, YardCall::Upstream, YardCall::ShowRef] {
        yard.git = (measurable.clone()).failing(Call::Yard(call), 128, &format!("{UNREADABLE}\n"));
        for command in MEASURED.iter().chain(&LOCAL) {
            unmeasured(
                &yard,
                command,
                &["since git cannot measure it: ", UNREADABLE],
            );
        }
    }
}

/// The reason the hook gives each of [`MEASURED`] in `yard`, where it blames git for a move git
/// answered every call of.
fn blaming_git(yard: &Yard) -> Vec<String> {
    (MEASURED.iter())
        .filter_map(|command| denial(yard, command).map(|reason| format!("{command}: {reason}")))
        .filter(|reason| reason.contains("git cannot measure"))
        .collect()
}

#[test]
fn at_build_a_move_whose_spec_this_loft_cannot_read_at_the_merge_base_or_the_base_tip_goes_through_and_is_not_refused_as_one_git_cannot_measure()
 {
    let newer = |spec: &Scratch| spec.edit("loftspec.yaml", "loftspec/1", "loftspec/2");
    for at_tip in [true, false] {
        let mut yard = at_build();
        let (based, tip) = (Scratch::with_reading_list(), Scratch::with_reading_list());
        newer(if at_tip { &tip } else { &based });
        let moved = [made(TIP, "Lend books", &["spec/loftspec.yaml"])];
        yard.git = (moved_base(yard.git.clone(), &moved, (&based, &tip)))
            .ancestry(TIP, FETCHED, true)
            .ancestry(TIP, "HEAD", false)
            .ancestry(TIP, TIP, true);
        let _served = served(&yard);
        let blamed = blaming_git(&yard);
        assert!(blamed.is_empty(), "at the tip: {at_tip}: {blamed:?}");
        // Nothing of it can be compared, so it goes through as a move that changes nothing agreed.
        for command in MEASURED {
            assert_eq!(
                denial(&yard, command),
                None,
                "at the tip: {at_tip}: {command}"
            );
        }
    }
}

/// [`tracking`] `git`, in which `origin/develop` holds since the merge base [`TIP`], which adds
/// `spec/` as the Reading List where `added` says, else removes it: only the base's tip, or only
/// the merge base, holds `spec/`.
fn spec_at_one_end(git: GitScenario, added: bool) -> GitScenario {
    let held = Scratch::with_reading_list();
    let moved = [made(TIP, "Specify", &["spec/loftspec.yaml"])];
    let git = (tracking(git).made(made(MERGE_BASE, "left", &[])))
        .made(made(PINNED, "Specify", &["spec/loftspec.yaml"]))
        .made(made(OWN, "Shelve books", &["src/shelf.rs"]))
        .logging(&format!("{MERGE_BASE}..{FETCHED}"), &moved)
        .base("merged-base", MERGE_BASE)
        .base("tip", TIP);
    let (end, first) = if added {
        ("tip", 0x4000)
    } else {
        ("merged-base", 0x3000)
    };
    holding(git, (end, &held), first)
        .ancestry(TIP, FETCHED, true)
        .ancestry(TIP, "HEAD", false)
        .ancestry(TIP, TIP, true)
}

#[test]
fn at_build_a_move_whose_merge_base_or_base_tip_holds_no_spec_is_measured_against_an_empty_specification_there()
 {
    for added in [true, false] {
        let mut yard = at_build();
        yard.git = spec_at_one_end(yard.git.clone(), added);
        let _served = served(&yard);
        let blamed = blaming_git(&yard);
        assert!(blamed.is_empty(), "added: {added}: {blamed:?}");
        // Against an empty specification at one end, the move adds or removes every node agreed.
        for command in MEASURED {
            let reason = (denial(&yard, command))
                .unwrap_or_else(|| panic!("added: {added}: not denied: {command}"));
            let changes = "its move changes what the intent or the approved spec diff agreed";
            assert!(
                reason.contains(changes),
                "added: {added}: {command}: {reason}"
            );
        }
    }
}

/// `git`, in which the local `develop`, the branch `origin/develop` stands for, holds a commit the
/// base as last fetched does not hold, made there or fetched into it by address, where `ahead`
/// says; the branch holds no commit of it.
fn local_base(git: GitScenario, ahead: bool) -> GitScenario {
    (git.ancestry("develop", "HEAD", false)).ancestry("develop", FETCHED, !ahead)
}

#[test]
fn at_build_with_no_task_active_a_rebase_or_merge_of_a_local_base_ahead_of_the_base_as_fetched_is_denied_saying_to_rebase_onto_it_as_fetched()
 {
    let mut yard = moved_at_build();
    let measurable = yard.git.clone();
    yard.git = local_base(measurable.clone(), true);
    let _served = served(&yard);
    let words = [
        "since the base as git last fetched it, `origin/develop`, does not hold all that it brings",
        ONTO,
        "A commit only a local branch holds reaches it once pushed there.",
    ];
    for command in LOCAL {
        unmeasured(&yard, command, &words);
    }
    // A local base that the base as fetched holds brings nothing it lacks, and is measured.
    yard.git = local_base(measurable, false);
    for command in LOCAL {
        assert_eq!(denial(&yard, command), None, "measured: {command}");
    }
}

/// The Assemblies of the stations that hold a move to a commit the base as last fetched lacks:
/// Build with no task active, Specify, QA and Ship, each in a repository whose local `develop`
/// tracks `origin/develop`.
fn stations() -> [(&'static str, Yard); 4] {
    [
        ("build", at_build()),
        ("specify", tracked(specifying(Yard::with_spec()))),
        ("qa", tracked(at_qa())),
        ("ship", tracked(approved_to_ship())),
    ]
}

/// Asserts that the hook denies `command` in `yard`, at `station`, as a move to a commit the base as
/// last fetched lacks: saying to fetch the base and rebase onto it as fetched, and, where the person
/// must choose the move, only then to ask them.
fn denied_as_unfetched(station: &str, yard: &Yard, command: &str) {
    let reason =
        denial(yard, command).unwrap_or_else(|| panic!("{station}: not denied: {command}"));
    let (onto, ask) = (reason.find(ONTO), reason.find("Ask the person"));
    assert!(
        reason.contains("`follow-base-unasked`") && onto.is_some(),
        "{station}: {command}: {reason}"
    );
    assert_eq!(
        ask.is_some(),
        station != "build",
        "{station}: {command}: {reason}"
    );
    assert!(
        ask.is_none_or(|ask| onto < Some(ask)),
        "{station}: {command}: {reason}"
    );
}

/// A merge and a rebase of the branch checked out before, `-` and `@{-1}`.
const PREVIOUS: [&str; 2] = ["git merge -", "git rebase @{-1}"];

/// [`local_base`] `git` ahead of the base as last fetched, in which `@{-1}` names a commit neither
/// that base nor the branch holds, and which the local `develop` holds where `local` says, as
/// after a checkout of `develop` and back in an earlier call.
fn previous_local(git: GitScenario, local: bool) -> GitScenario {
    (local_base(git, true).ancestry("@{-1}", "HEAD", false))
        .ancestry("@{-1}", FETCHED, false)
        .ancestry("@{-1}", "refs/heads/develop", local)
}

#[test]
fn a_rebase_or_merge_of_a_commit_only_the_local_base_holds_is_denied_at_build_specify_qa_and_ship_by_any_name_it_is_given()
 {
    for (station, mut yard) in stations() {
        let level = yard.git.clone();
        yard.git = previous_local(level.clone(), true);
        let _served = served(&yard);
        for command in PREVIOUS {
            denied_as_unfetched(station, &yard, command);
        }
        // A commit the local base does not hold either is no move of the base.
        yard.git = previous_local(level, false);
        for command in PREVIOUS {
            assert_eq!(denial(&yard, command), None, "{station}: {command}");
        }
    }
}

/// `git`, in which `FETCH_HEAD` names [`TIP`], which `git fetch <address> develop` fetched by
/// address, updating no remote-tracking branch, and which neither the base as last fetched nor the
/// branch holds; [`TIP`] holds that base, a later commit of the base, where `later` says.
fn fetched_by_address(git: GitScenario, later: bool) -> GitScenario {
    let mut git = git.naming("FETCH_HEAD", TIP);
    for named in ["FETCH_HEAD", TIP] {
        git = (git
            .ancestry(named, FETCHED, false)
            .ancestry(named, "HEAD", false))
        .ancestry(FETCHED, named, later);
    }
    git
}

/// `yard`, its local `develop` tracking `origin/develop`.
fn tracked(mut yard: Yard) -> Yard {
    yard.git = tracking(yard.git.clone());
    yard
}

/// A merge of `FETCH_HEAD`, and a rebase onto [`TIP`] by its id.
fn by_commit() -> [String; 2] {
    [
        "git merge FETCH_HEAD".to_owned(),
        format!("git rebase {TIP}"),
    ]
}

#[test]
fn a_rebase_or_merge_of_a_later_base_commit_than_the_base_as_fetched_is_denied_at_build_specify_qa_and_ship_saying_to_rebase_onto_it_as_fetched()
 {
    for (station, mut yard) in stations() {
        let level = yard.git.clone();
        yard.git = fetched_by_address(level.clone(), true);
        let _served = served(&yard);
        for command in by_commit() {
            denied_as_unfetched(station, &yard, &command);
        }
        // A commit fetched by address that does not hold the base as fetched is not the base's.
        yard.git = fetched_by_address(level, false);
        for command in by_commit() {
            assert_eq!(denial(&yard, &command), None, "{station}: {command}");
        }
    }
}

#[test]
fn at_build_a_move_that_cannot_be_measured_is_denied_even_after_a_rebase_is_chosen_while_a_measured_one_goes_through()
 {
    let mut yard = at_build();
    yard.git = touching_to_tip(yard.git.clone());
    let _served = served(&yard);
    for command in MEASURED {
        assert!(
            denial(&yard, command).is_some(),
            "not yet chosen: {command}"
        );
    }
    let sent = yard.write("s1", &asking("move", "build", TIP).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    answered_with(&yard, "move", "Rebase");
    for command in MEASURED {
        assert_eq!(
            denial(&yard, command),
            None,
            "chosen and measured: {command}"
        );
    }
    for command in PULLS.iter().chain(&AFTER_A_FETCH).chain(&UNREAD) {
        unmeasured(&yard, command, &[]);
    }
    yard.git = base_failing(yard.git.clone(), BaseCall::MergeBase);
    for command in MEASURED {
        unmeasured(&yard, command, &["git cannot measure"]);
    }
}

#[test]
fn at_qa_a_move_git_cannot_measure_is_denied_quoting_git_even_after_the_person_chose_a_rebase() {
    let mut yard = at_qa();
    yard.git = touching_to_tip(yard.git.clone());
    let _served = served(&yard);
    let sent = yard.write("s1", &asking("move", "qa", TIP).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    answered_with(&yard, "move", "Rebase");
    for command in MEASURED {
        assert_eq!(denial(&yard, command), None, "chosen: {command}");
    }
    // git fails the call that asks whether the branch holds the revision: no answer can be seen to
    // choose a move it cannot measure, so the denial says why rather than to ask the person.
    let failing = (yard.git.clone()).failing(
        Call::Yard(YardCall::IsAncestor),
        128,
        &format!("{UNREADABLE}\n"),
    );
    yard.git = failing;
    let words = [
        "at `qa`",
        "since git cannot measure it: ",
        UNREADABLE,
        "Find why git cannot measure the move, as its reason says",
    ];
    for command in MEASURED {
        let reason = unmeasured(&yard, command, &words);
        assert!(
            !reason.contains("base-move question"),
            "{command}: {reason}"
        );
    }
}

#[test]
fn while_a_task_is_active_any_rebase_or_merge_is_denied_quoting_git_where_git_cannot_tell_what_the_base_tracks()
 {
    let mut yard = at_build();
    let _served = served(&yard);
    let started = yard.write("s1", &json!([work("active")]).to_string(), &[]);
    assert_eq!(started["outcome"], "written", "{started}");
    let readable = yard.git.clone();
    let words = [
        "`follow-base-mid-task`",
        "may bring the base `develop` into the branch, since git cannot tell what it brings",
        UNREADABLE,
        "the task `work` (\"Build it\") is active",
        "Next: 1. Find why git cannot measure the move, as its reason says",
        "2. Finish the task `work`",
    ];
    for call in [YardCall::Upstream, YardCall::ShowRef] {
        yard.git = (readable.clone()).failing(Call::Yard(call), 128, &format!("{UNREADABLE}\n"));
        // Whatever it names, the guard cannot tell it from the base.
        for command in ["git rebase -i HEAD~2", "git merge feature/lend"] {
            let reason = denial(&yard, command).unwrap_or_else(|| panic!("not denied: {command}"));
            for words in words {
                assert!(
                    reason.contains(words),
                    "{call:?}: {command}: {words}: {reason}"
                );
            }
        }
    }
}
