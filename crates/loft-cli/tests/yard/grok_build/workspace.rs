//! Where a session start happens: the one directory each client names, checked before anything of
//! Yard is read, and nothing at all where its tree does not use Loft.

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::native::{Client, Tool, merged};
use super::{
    context, kept, open, queued, refused, reply, root, stopped, terminal, told, untouched, window,
    with,
};
use crate::common::Scratch;
use crate::common::served::Served;
use crate::common::yard::events::log;
use crate::common::yard::{ASK, Yard};

pub(super) fn rooted(yard: &Yard, roots: Value) -> Value {
    with(window(yard, "s2"), &[("workspace_roots", Some(roots))])
}

fn placed(yard: &Yard, cwd: Value, root: Value) -> Value {
    let fields = [("cwd", Some(cwd)), ("workspaceRoot", Some(root))];
    with(terminal(yard, "s2"), &fields)
}

/// Makes the directory `path` of the scratch tree, and gives it by its real path.
pub(super) fn directory(yard: &Yard, path: &str) -> String {
    let dir = yard.scratch.0.join(path);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap().display().to_string()
}

#[test]
fn a_relative_directory_or_none_is_refused_before_anything_changes() {
    untouched(|yard| {
        let root = root(yard);
        for path in ["", ".", "src", "./src", "~/src", "SECRET"] {
            refused(yard, &rooted(yard, json!([path])));
            refused(yard, &rooted(yard, json!([root, path])));
            refused(yard, &placed(yard, json!(path), json!(root)));
            refused(yard, &placed(yard, json!(root), json!(path)));
        }
        for value in [json!(null), json!(3), json!({"path": root})] {
            refused(yard, &rooted(yard, value.clone()));
            refused(yard, &rooted(yard, json!([value])));
            refused(yard, &placed(yard, value.clone(), json!(root)));
            refused(yard, &placed(yard, json!(root), value));
        }
        for field in ["cwd", "workspaceRoot"] {
            refused(yard, &with(terminal(yard, "s2"), &[(field, None)]));
        }
        let absent = format!("{root}/no-such-directory");
        refused(yard, &rooted(yard, json!([absent])));
        refused(yard, &placed(yard, json!(absent), json!(root)));
        refused(yard, &placed(yard, json!(root), json!(absent)));
    });
}

#[test]
fn the_agents_window_works_in_its_only_workspace_root() {
    let mut yard = open();
    let below = directory(&yard, "src/deep");
    yard.git = yard.git.clone().below("src/deep/");
    let other = Scratch::empty();
    let other = other.0.canonicalize().unwrap();
    // A directory the client gives beside its roots is not where the conversation works.
    for cwd in [None, Some(json!(other))] {
        let hook = with(rooted(&yard, json!([below])), &[("cwd", cwd)]);
        let text = context(&yard, &hook);
        assert!(text.contains(&root(&yard)), "{text}");
        assert!(text.contains("Yard Log is open, at revision 1"), "{text}");
    }
}

#[test]
fn with_no_workspace_root_or_several_the_agents_window_gets_an_empty_reply_and_no_read() {
    untouched(|yard| {
        let below = directory(yard, "src");
        for roots in [
            json!([]),
            json!([root(yard), below]),
            json!([root(yard), root(yard)]),
        ] {
            assert_eq!(
                reply(yard, &rooted(yard, roots.clone())),
                json!({}),
                "{roots}"
            );
        }
        let none = with(window(yard, "s2"), &[("workspace_roots", None)]);
        assert_eq!(reply(yard, &none), json!({}));
    });
}

#[test]
fn the_terminal_ui_works_in_its_directory_at_or_below_its_workspace_root() {
    let yard = open();
    let below = directory(&yard, "src/deep");
    let top = root(&yard);
    for cwd in [top.clone(), below.clone(), format!("{below}/../../src")] {
        let hook = placed(&yard, json!(cwd), json!(top));
        assert_eq!(reply(&yard, &hook), json!({}));
    }
    untouched(|yard| {
        let below = directory(yard, "src/deep");
        let root = root(yard);
        for outside in [
            root.clone(),
            format!("{below}/.."),
            format!("{below}/../.."),
        ] {
            refused(yard, &placed(yard, json!(outside), json!(below)));
        }
        // A sibling whose name only starts like the root's lies outside it.
        let sibling = directory(yard, "src-other");
        let src = directory(yard, "src");
        refused(yard, &placed(yard, json!(sibling), json!(src)));
        // A file is no directory to work in.
        let file = yard.scratch.0.join("src/file");
        fs::write(&file, "").unwrap();
        let file = file.canonicalize().unwrap();
        refused(yard, &placed(yard, json!(file), json!(src)));
        fs::remove_file(file).unwrap();
    });
}

#[cfg(unix)]
#[test]
fn a_directory_that_a_link_takes_out_of_the_workspace_root_is_refused() {
    use std::os::unix::fs::symlink;
    let outside = Scratch::empty();
    fs::create_dir_all(outside.0.join("deep")).unwrap();
    let outside = outside.0.canonicalize().unwrap();
    let yard = open();
    let inside = directory(&yard, "src");
    let links = yard.scratch.0.canonicalize().unwrap();
    symlink(&outside, links.join("out")).unwrap();
    symlink(&inside, links.join("within")).unwrap();
    symlink(&links, outside.join("in")).unwrap();
    let kept_reads = yard.scratch.home().join(".yard/last-read.json");
    for escaping in ["out", "out/deep", "src/../out"] {
        refused(
            &yard,
            &placed(&yard, json!(links.join(escaping)), json!(links)),
        );
    }
    // A link that stays within the root is within it, and so is a root reached through one.
    let within = placed(&yard, json!(links.join("within")), json!(links));
    assert_eq!(reply(&yard, &within), json!({}));
    let linked = placed(&yard, json!(inside), json!(outside.join("in")));
    assert_eq!(reply(&yard, &linked), json!({}));
    assert!(!kept_reads.exists());
}

#[test]
fn a_session_in_a_tree_that_does_not_use_loft_leaves_no_file_no_server_and_no_activity() {
    let mut yard = Yard::new();
    let nothing = [
        std::collections::BTreeMap::new(),
        std::collections::BTreeMap::new(),
    ];
    for git in [yard.git.clone(), GitScenario::outside_repository()] {
        yard.git = git;
        assert_eq!(reply(&yard, &window(&yard, "s2")), json!({}));
        assert_eq!(reply(&yard, &terminal(&yard, "s2")), json!({}));
        assert_eq!(kept(&yard), nothing, "a file was written");
        assert!(!yard.scratch.home().join(".yard").exists(), "~/.yard/");
        assert!(!yard.scratch.0.join(".git").exists(), "git's directory");
    }
    // Turned on there, the same start is served.
    let yard = Yard::opted_in();
    stopped(&yard);
    assert!(context(&yard, &window(&yard, "s2")).contains("no Yard Log yet"));
}

#[test]
fn a_running_page_server_hears_nothing_of_a_session_in_a_tree_that_does_not_use_loft() {
    let served_tree = Yard::new();
    served_tree.write("s1", ASK, &[]);
    let top = served_tree.scratch.0.display().to_string();
    let _served = Served::start(&served_tree, &["--tree", &top]);
    let elsewhere = Scratch::empty();
    let elsewhere = elsewhere.0.canonicalize().unwrap();
    let trees = served_tree.home_file("trees.json");
    let hooks = [
        rooted(&served_tree, json!([elsewhere])),
        placed(&served_tree, json!(elsewhere), json!(elsewhere)),
    ];
    for hook in hooks {
        assert_eq!(reply(&served_tree, &hook), json!({}), "{hook}");
    }
    assert_eq!(served_tree.home_file("trees.json"), trees);
    for host in [super::WINDOW, super::TERMINAL] {
        assert_eq!(
            log(&served_tree, &format!("{host}~s2")),
            Vec::<Value>::new()
        );
    }
    let heard = served_tree.scratch.home().join(".yard/sessions.json");
    let heard = fs::read_to_string(heard).unwrap_or_default();
    assert!(!heard.contains("s2"), "{heard}");
}

#[test]
fn a_tool_in_a_nested_tree_that_uses_loft_enrolls_no_session_of_a_plain_parent() {
    let client = Client::Terminal;
    let mut yard = Yard::new();
    yard.git = yard.git.with("M ", "spec/a.yaml").with("M ", "src/a.rs");
    let nested = directory(&yard, "nested");
    fs::create_dir(yard.scratch.0.join("nested/.git")).unwrap();
    fs::write(yard.scratch.0.join("nested/loft.lock.json"), "{}").unwrap();
    let there = json!({ "cwd": nested });
    let commit = Tool::Runs("git commit -m both");
    let calls = [
        merged(client.begins(&yard, "s2", "one", commit), &there),
        merged(client.ends(&yard, "s2", "one", commit, false), &there),
        merged(
            client.begins(&yard, "s2", "two", Tool::Writes("a.rs")),
            &there,
        ),
    ];
    let whole = [
        vec![
            client.start(&yard, "s2"),
            client.prompt(&yard, "s2", "turn-one"),
        ],
        calls.to_vec(),
        vec![
            client.stop(&yard, "s2", "turn-one"),
            client.session_end(&yard, "s2"),
        ],
    ];
    let before = kept(&yard);
    // The whole session, then its tools with nothing heard before them.
    for hook in whole.concat().iter().chain(&calls) {
        assert_eq!(reply(&yard, hook), json!({}), "{hook}");
        assert_eq!(kept(&yard), before, "{hook}");
    }
    assert!(!yard.scratch.home().join(".yard").exists());
    // A session that itself works in the nested tree is guarded there, and what it runs in the
    // plain tree above is its activity all the same.
    yard.write("s1", ASK, &["--tree", &nested]);
    stopped(&yard);
    reply(&yard, &merged(client.start(&yard, "s3"), &there));
    let nested_commit = client.begins(&yard, "s3", "one", commit);
    client.refusal(&reply(&yard, &merged(nested_commit, &there)));
    let above = client.begins(&yard, "s3", "two", Tool::Runs("ls"));
    assert_eq!(reply(&yard, &above), json!({}));
    let events = queued(&yard, client.host(), "s3");
    assert!(events.iter().all(|event| event["dir"] == json!(nested)));
    assert_eq!(told(&events).last().unwrap(), "tool.start two");
}

/// The branch's Yard Log, open, with a next commit a guard refuses, around a repository of its own
/// that does not use Loft, given by its real path.
fn around_a_plain_repository() -> (Yard, String) {
    let mut yard = open();
    yard.git = yard.git.with("M ", "spec/a.yaml").with("M ", "src/a.rs");
    let nested = directory(&yard, "nested");
    fs::create_dir(yard.scratch.0.join("nested/.git")).unwrap();
    (yard, nested)
}

/// Calls of the Terminal UI's session `s2`, one of them refused where the tree above is the
/// session's, each run in `dir`.
fn calls_in(yard: &Yard, dir: &str) -> Vec<Value> {
    let client = Client::Terminal;
    let commit = Tool::Runs("git commit -m both");
    let calls = [
        client.begins(yard, "s2", "one", commit),
        client.ends(yard, "s2", "one", commit, false),
        client.begins(yard, "s2", "two", Tool::Writes("spec/a.yaml")),
        client.begins(yard, "s2", "three", Tool::Writes("src/a.rs")),
        client.ends(yard, "s2", "three", Tool::Writes("src/a.rs"), true),
    ];
    let there = json!({ "cwd": dir });
    calls.map(|call| merged(call, &there)).to_vec()
}

#[test]
fn a_session_in_a_plain_repository_nested_in_a_tree_that_uses_loft_is_not_judged_or_recorded_there()
{
    let client = Client::Terminal;
    let (yard, nested) = around_a_plain_repository();
    let there = json!({ "cwd": nested });
    let calls = [calls_in(&yard, &root(&yard)), calls_in(&yard, &nested)].concat();
    let whole = [
        vec![
            merged(client.start(&yard, "s2"), &there),
            merged(client.prompt(&yard, "s2", "turn-one"), &there),
        ],
        calls.clone(),
        vec![
            merged(client.stop(&yard, "s2", "turn-one"), &there),
            merged(client.session_end(&yard, "s2"), &there),
        ],
    ];
    let before = kept(&yard);
    // Its tools with nothing heard before them, then the whole session.
    for hook in calls.iter().chain(&whole.concat()) {
        assert_eq!(reply(&yard, hook), json!({}), "{hook}");
        assert_eq!(kept(&yard), before, "{hook}");
    }
    // Nor is it where nothing can be kept or read of any session.
    let sessions = yard.scratch.home().join(".yard").join(client.host());
    fs::write(&sessions, "no directory").unwrap();
    let above = Tool::Runs("cd .. && git commit -m both");
    let above = merged(client.begins(&yard, "s2", "above", above), &there);
    for call in calls.iter().chain([&above]) {
        assert_eq!(reply(&yard, call), json!({}), "{call}");
    }
    fs::remove_file(sessions).unwrap();
    // A session of the tree above is judged there.
    reply(&yard, &client.start(&yard, "s2"));
    client.refusal(&reply(&yard, &calls[0]));
}

#[test]
fn a_session_that_moves_to_a_nested_plain_repository_leaves_the_tree_around_it_until_it_returns() {
    let client = Client::Terminal;
    for broken in [false, true] {
        for leaves in ["start", "prompt"] {
            let (yard, nested) = around_a_plain_repository();
            let hook = |event, turn| match event {
                "start" => client.start(&yard, "s2"),
                _ => client.prompt(&yard, "s2", turn),
            };
            let calls = [calls_in(&yard, &root(&yard)), calls_in(&yard, &nested)].concat();
            reply(&yard, &client.start(&yard, "s2"));
            client.refusal(&reply(&yard, &calls[0]));
            if broken {
                let state = super::state_path(&yard, client.host(), "s2");
                fs::write(state, "{broken").unwrap();
            }
            let there = json!({ "cwd": nested });
            reply(&yard, &merged(hook(leaves, "turn-two"), &there));
            let state = || fs::read(super::state_path(&yard, client.host(), "s2")).unwrap();
            let left = state();
            for call in &calls {
                assert_eq!(reply(&yard, call), json!({}), "{leaves} {broken}: {call}");
            }
            assert_eq!(state(), left, "{leaves} {broken}");
            // Back in the tree above, it is that tree's again.
            for returns in ["start", "prompt"] {
                reply(&yard, &merged(hook(leaves, "turn-three"), &there));
                assert_eq!(reply(&yard, &calls[0]), json!({}), "{leaves} {returns}");
                reply(&yard, &hook(returns, "turn-four"));
                client.refusal(&reply(&yard, &calls[0]));
            }
        }
    }
}

#[test]
fn a_session_whose_state_cannot_be_read_is_judged_where_it_alone_wrote_yard_log() {
    let client = Client::Terminal;
    let (yard, nested) = around_a_plain_repository();
    let sessions = yard.scratch.home().join(".yard").join(client.host());
    fs::write(&sessions, "no directory").unwrap();
    let commit = &calls_in(&yard, &root(&yard))[0];
    reply(&yard, &Client::Window.start(&yard, "s2"));
    // The same id in the other client, another session of this one, and this one elsewhere.
    let stage = r#"[{"id": "own", "kind": "stage", "title": "Own", "status": "active"}]"#;
    let other = crate::common::Scratch::with_reading_list();
    let other = other.0.canonicalize().unwrap().display().to_string();
    for [session, host, tree] in [
        ["s2", super::WINDOW, "."],
        ["s3", super::TERMINAL, "."],
        ["s2", super::TERMINAL, &other],
    ] {
        let written = yard.write(session, stage, &["--host", host, "--tree", tree]);
        assert_eq!(written["outcome"], "written", "{written}");
        assert_eq!(reply(&yard, commit), json!({}), "{session} {host} {tree}");
    }
    yard.write("s2", stage, &["--host", client.host(), "--tree", "."]);
    client.refusal(&reply(&yard, commit));
    // A tool in the repository nested there is not judged by the tree around it even so.
    let above = Tool::Runs("cd .. && git commit -m both");
    let above = client.begins(&yard, "s2", "above", above);
    let above = merged(above, &json!({ "cwd": nested }));
    assert_eq!(reply(&yard, &above), json!({}));
    // A damaged record holds no write.
    let mut record = yard.home_file("session-trees.json");
    record[format!("{}~s2", client.host())][root(&yard)] = json!({ "main": 5 });
    let kept = yard.scratch.home().join(".yard/session-trees.json");
    fs::write(kept, record.to_string()).unwrap();
    assert_eq!(reply(&yard, commit), json!({}));
}

#[test]
fn a_prompt_whose_directory_cannot_be_saved_gives_a_session_back_no_tree_it_left() {
    let client = Client::Terminal;
    let (yard, nested) = around_a_plain_repository();
    let second = directory(&yard, "second");
    fs::create_dir(yard.scratch.0.join("second/.git")).unwrap();
    fs::write(yard.scratch.0.join("second/loft.lock.json"), "{}").unwrap();
    let commit = &calls_in(&yard, &root(&yard))[0];
    let prompt = |dir: &str, turn| {
        let hook = client.prompt(&yard, "s2", turn);
        reply(&yard, &merged(hook, &json!({ "cwd": dir })));
    };
    reply(&yard, &client.start(&yard, "s2"));
    prompt(&nested, "turn-one");
    // A directory in its lock's place: the state can be read, and never locked or written.
    let lock = super::state_path(&yard, client.host(), "s2").with_extension("lock");
    let _ = fs::remove_file(&lock);
    fs::create_dir(&lock).unwrap();
    prompt(&second, "turn-two");
    assert_eq!(reply(&yard, commit), json!({}), "the tree it left");
    fs::remove_dir(&lock).unwrap();
    // One that can be saved does, a state that no longer reads included.
    fs::write(lock.with_extension("json"), "{broken").unwrap();
    prompt(&root(&yard), "turn-three");
    client.refusal(&reply(&yard, commit));
}
