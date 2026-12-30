//! What a Codex tool call consults, on its `tool.start`, through the shipped binary with
//! simulated git: the `loft` subcommands and the classes of a shell command's reads, the classes
//! of a patch's files, and the descriptor that declares them.

use serde_json::{Value, json};

use crate::common::yard::Yard;
use crate::yard::codex::{event, hook, state};

/// The `tool.start` event kept for a Codex `tool` call whose input is `input`.
fn started(yard: &Yard, call: &str, tool: &str, input: &Value) -> Value {
    let mut pre = event(yard, "PreToolUse");
    pre["tool_name"] = json!(tool);
    pre["tool_use_id"] = json!(call);
    pre["tool_input"] = input.clone();
    hook(yard, &pre);
    state(yard)["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|event| event["kind"] == "tool.start" && event["call"] == call)
        .cloned()
        .unwrap()
}

#[test]
fn a_codex_shell_command_names_its_loft_subcommands_and_the_classes_its_readers_read() {
    let yard = Yard::opted_in();
    let start = started(
        &yard,
        "call-one",
        "Bash",
        &json!({"command":"loft find PRIVATE-LABEL && cat spec/PRIVATE-NAME.yaml && rg PRIVATE-WORD"}),
    );
    assert_eq!(start["loft"], json!(["find"]), "{start}");
    assert_eq!(start["reads"], json!(["spec", "code"]), "{start}");
    assert!(start.get("edits").is_none());
    let build = started(&yard, "call-two", "Bash", &json!({"command":"cargo test"}));
    assert!(
        build.get("reads").is_none() && build.get("loft").is_none(),
        "{build}"
    );
    assert!(!state(&yard).to_string().contains("PRIVATE"));
}

#[test]
fn a_codex_patch_names_the_classes_of_the_files_it_edits() {
    let yard = Yard::opted_in();
    let patch = "*** Begin Patch\n*** Update File: spec/PRIVATE-A.yaml\n@@\n-a\n+b\n\
                 *** Add File: src/PRIVATE-B.rs\n+fn b() {}\n*** End Patch\n";
    for (call, input) in [
        ("as-text", json!(patch)),
        ("as-command", json!({"command":patch})),
    ] {
        let start = started(&yard, call, "apply_patch", &input);
        assert_eq!(start["edits"], json!(["spec", "code"]), "{start}");
        assert!(start.get("reads").is_none());
    }
    // Codex 0.164 runs a patch as a shell command whose heredoc holds it.
    let shell = format!("apply_patch <<'PATCH'\n{patch}PATCH\n");
    let start = started(&yard, "as-shell", "Bash", &json!({"command":shell}));
    assert_eq!(start["edits"], json!(["spec", "code"]), "{start}");
    assert!(start.get("reads").is_none(), "{start}");
    let mention = started(
        &yard,
        "mention",
        "Bash",
        &json!({"command":"echo apply_patch"}),
    );
    assert!(mention.get("edits").is_none(), "{mention}");
    assert!(!state(&yard).to_string().contains("PRIVATE"));
}

#[test]
fn a_codex_patch_run_after_cd_names_its_files_from_where_it_runs() {
    let yard = Yard::opted_in();
    let patch = "*** Begin Patch\n*** Update File: spec/a.yaml\n@@\n-a\n+b\n*** End Patch\n";
    let shell = format!("cd crates && apply_patch <<'PATCH'\n{patch}PATCH\n");
    let start = started(&yard, "after-cd", "Bash", &json!({"command":shell}));
    assert_eq!(start["edits"], json!(["code"]), "{start}");
    let shell = format!("(cd crates) && apply_patch <<'PATCH'\n{patch}PATCH\n");
    let start = started(&yard, "after-subshell", "Bash", &json!({"command":shell}));
    assert_eq!(start["edits"], json!(["spec"]), "{start}");
}

#[cfg(unix)]
#[test]
fn a_codex_hook_from_a_linked_directory_classes_its_paths_in_the_tree_it_leads_to() {
    let yard = Yard::opted_in();
    let link = yard.scratch.home().join("linked");
    std::os::unix::fs::symlink(yard.scratch.0.canonicalize().unwrap(), &link).unwrap();
    let mut pre = event(&yard, "PreToolUse");
    pre["cwd"] = json!(link);
    pre["tool_name"] = json!("Bash");
    pre["tool_use_id"] = json!("linked");
    pre["tool_input"] = json!({"command":"cat spec/a.yaml"});
    hook(&yard, &pre);
    let kept = state(&yard);
    let start = kept["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|event| event["call"] == "linked")
        .cloned()
        .unwrap();
    assert_eq!(start["reads"], json!(["spec"]), "{start}");
}

#[test]
fn the_codex_descriptor_declares_that_it_classifies_what_each_tool_call_consults() {
    let yard = Yard::opted_in();
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    let kept = state(&yard);
    assert_eq!(
        kept["events"][0]["adapter"]["capabilities"]["consults"],
        true
    );
}

#[test]
fn a_shell_write_names_only_its_class_and_leaves_consultation_alone() {
    let yard = Yard::opted_in();
    let start = started(
        &yard,
        "output",
        "Bash",
        &json!({"command":"cat src/file > spec/PRIVATE.yaml"}),
    );
    assert_eq!(start["shellWork"], "write", "{start}");
    assert_eq!(start["reads"], json!(["code"]));
    assert!(start.get("edits").is_none());
    assert!(!state(&yard).to_string().contains("PRIVATE"));
}

#[test]
fn a_redirect_from_a_subdirectory_can_name_a_sibling_in_the_same_worktree() {
    let yard = Yard::opted_in();
    let dir = yard.scratch.0.join("src");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(yard.scratch.0.join(".git")).unwrap();
    let mut pre = event(&yard, "PreToolUse");
    pre["cwd"] = json!(dir);
    pre["tool_name"] = json!("Bash");
    pre["tool_use_id"] = json!("subdir");
    pre["tool_input"] = json!({"command":"printf x > ../README.md"});
    hook(&yard, &pre);
    let queued = state(&yard);
    let events = queued["events"].as_array().unwrap();
    let start = events.iter().find(|e| e["call"] == "subdir").unwrap();
    assert_eq!(start["shellWork"], "write");
}

#[test]
fn a_redirect_to_another_served_tree_requests_only_comparison() {
    let yard = Yard::opted_in();
    let other = Yard::opted_in();
    let tree = other.scratch.0.canonicalize().unwrap();
    let home = yard.scratch.home().join(".yard");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("trees.json"), json!({"trees":[tree]}).to_string()).unwrap();
    let path = tree
        .join("PRIVATE")
        .display()
        .to_string()
        .replace('\\', "/");
    let start = started(
        &yard,
        "other",
        "Bash",
        &json!({"command":format!("cat > '{path}'")}),
    );
    assert_eq!(start["shellWork"], "compare", "{start}");
    assert!(!start.to_string().contains("PRIVATE"));
}

#[cfg(unix)]
#[test]
fn an_absolute_output_through_a_link_is_judged_by_its_destination() {
    use std::os::unix::fs::symlink;
    let yard = Yard::opted_in();
    let outside = Yard::opted_in();
    symlink(
        outside.scratch.0.join("new"),
        yard.scratch.0.join("dangling"),
    )
    .unwrap();
    let link = outside.scratch.0.join("alias");
    symlink(&yard.scratch.0, &link).unwrap();
    symlink(&outside.scratch.0, yard.scratch.0.join("away")).unwrap();
    std::fs::create_dir_all(yard.scratch.0.join(".yard")).unwrap();
    symlink(&yard.scratch.0, yard.scratch.0.join(".yard/back")).unwrap();
    for (id, file, writes) in [
        ("direct", "a", true),
        ("dangling", "dangling", false),
        ("outside", "away/a", false),
        ("hidden", ".yard/back/a", false),
    ] {
        let path = link.join(file);
        let start = started(
            &yard,
            id,
            "Bash",
            &json!({"command":format!("cat > '{}'",path.display())}),
        );
        assert_eq!(
            start.get("shellWork").and_then(Value::as_str),
            writes.then_some("write"),
            "{id}: {start}"
        );
    }
}

#[test]
fn a_quoted_tilde_is_a_literal_filename_in_the_worktree() {
    let yard = Yard::opted_in();
    let start = started(
        &yard,
        "literal",
        "Bash",
        &json!({"command":"printf x > '~report'"}),
    );
    assert_eq!(start["shellWork"], "write");
}
