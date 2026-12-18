//! The Codex plugin carries one composed Yard workflow and only native command hooks.

use std::fs;

use serde_json::Value;

use crate::common::workspace;

const SOURCE: &str = "crates/loft-cli/skill/yard";
const PACKAGE: &str = "plugins/codex/loft/skills/yard";

fn read(path: &str) -> String {
    fs::read_to_string(workspace().join(path)).unwrap()
}

/// The Codex adaptation's text, its own references after it in the order of their names.
fn adaptation() -> String {
    crate::common::skill::disclosure::disclosed(
        &format!("{SOURCE}/agents/codex.md"),
        &format!("{SOURCE}/agents/codex"),
    )
}

#[test]
fn the_codex_yard_package_opens_with_the_shared_source_and_ends_with_its_codex_adaptation() {
    let shared = read(&format!("{SOURCE}/SKILL.md"));
    let adapted = read(&format!("{SOURCE}/agents/codex.md"));
    let package = read(&format!("{PACKAGE}/SKILL.md"));
    assert!(package.starts_with(&shared) && package.ends_with(&adapted));
    assert!(package.lines().count() <= 500);
    assert!(!adapted.starts_with("---"));
    let whole = crate::common::skill::disclosure::disclosed(
        &format!("{PACKAGE}/SKILL.md"),
        &format!("{PACKAGE}/references"),
    );
    assert!(!whole.contains("Claude"));
    assert!(!whole.contains("mcp__"));
    let frontmatter = package
        .strip_prefix("---\n")
        .unwrap()
        .split_once("\n---\n")
        .unwrap()
        .0;
    let fields: Vec<_> = frontmatter
        .lines()
        .map(|line| line.split_once(':').unwrap().0)
        .collect();
    assert_eq!(fields, ["name", "description"]);
    assert!(frontmatter.starts_with("name: yard\n"));
}

#[test]
fn the_codex_yard_adaptation_teaches_cli_identity_revisions_tasks_and_page_submissions() {
    let text = adaptation();
    for operation in ["read", "write", "wait", "withdraw", "close", "published"] {
        assert!(
            text.contains(&format!("loft yard {operation}")),
            "{operation}"
        );
    }
    for habit in [
        "--host codex",
        "--session",
        "--agent",
        "--agent-type",
        "--format json",
        "Give that identity and `--format json` to the six operations below; they are not for every `loft yard` command.",
        "--mark-read",
        "--based-on",
        "--send",
        "--submission",
        "540",
        "pending",
        "update_plan",
        "active stage",
        "fix",
        "Yard page",
        "unavailable",
    ] {
        assert!(text.contains(habit), "{habit}");
    }
    assert!(
        text.contains("When Codex does not offer `update_plan`, write Yard task blocks yourself")
    );
}

#[test]
fn codex_usage_guidance_distinguishes_app_server_observation_from_native_hook_coverage() {
    let text = adaptation();
    for phrase in [
        "PostModelRequest",
        "request_id",
        "/hooks",
        "one source per turn",
        "first valid request",
        "already running local Codex app server",
        "--app-server-socket ABSOLUTE_PATH",
        "500 milliseconds",
        "unavailable or partial",
        "reconnecting imports no historical token totals",
        "absent cache-write counter stays unavailable",
        "Native activity and heartbeats continue",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
}

#[test]
fn the_codex_yard_adaptation_keeps_page_approval_separate_from_native_controls() {
    let text = adaptation();
    for phrase in [
        "does not switch Codex out of plan mode",
        "permissions",
        "native questions",
        "never write the person's answers",
        "only the steps",
        "--reports",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
}

#[test]
fn codex_planning_retains_its_versioned_upstream_source_and_attribution() {
    let text = adaptation();
    assert!(text.contains(
        "https://github.com/openai/codex/blob/rust-v0.164.0/codex-rs/collaboration-mode-templates/templates/plan.md"
    ));
    assert!(text.contains("OpenAI Codex"));
    assert!(text.contains("Apache-2.0"));
    let notice = read("NOTICE");
    assert!(notice.contains("OpenAI Codex"));
    assert!(notice.contains("Copyright 2025 OpenAI"));
    assert!(notice.contains("planning workflow"));
}

#[test]
fn codex_planning_explores_then_clarifies_intent_and_implementation() {
    let text = adaptation();
    let phases = [
        "### 1. Explore the repository",
        "### 2. Clarify intent",
        "### 3. Resolve implementation",
    ];
    let positions: Vec<_> = phases
        .iter()
        .map(|phase| text.find(phase).unwrap_or_else(|| panic!("no {phase}")))
        .collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    for phrase in [
        "when the person asks for a plan",
        "after specification approval",
        "Explore before asking about discoverable facts",
        "goal and success criteria",
        "scope, constraints and material tradeoffs",
        "interfaces and data flow",
        "failure cases",
        "compatibility and migrations",
        "verification and acceptance criteria",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
}

#[test]
fn codex_planning_defers_product_mutation_and_keeps_native_controls_authoritative() {
    let text = adaptation();
    for phrase in [
        "Do not implement the change while planning",
        "do not edit product files, specifications or tests",
        "Yard planning records are the only writes this workflow permits",
        "Native mode and permissions still govern those writes",
        "`update_plan` is an execution-progress checklist",
        "does not enter or exit native Plan mode",
        "If native Plan mode prevents a Yard write, keep the plan in the conversation",
        "No prompt in this skill changes Codex's native collaboration mode",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
    for native_declaration in [
        "You are in **Plan Mode** until a developer message explicitly ends it",
        "You are now in Plan mode",
        "## Mode rules (strict)",
    ] {
        assert!(!text.contains(native_declaration), "{native_declaration}");
    }
}

#[test]
fn codex_planning_uses_yard_questions_and_complete_plan_submissions_before_building() {
    let text = adaptation();
    for phrase in [
        "Required questions go through Yard submissions",
        "Do not replace an unanswered required decision with an assumed default",
        "one complete `plan` block with `title` and `markdown`",
        "summary, implementation steps, interfaces, tests and assumptions",
        "wait for approval before implementation",
        "Revise a rejected plan as a complete replacement",
        "new submission",
        "Do not put `<proposed_plan>` tags in the Yard plan's Markdown",
        "No question answer, timeout or native plan rendering counts as Yard plan approval",
        "An approved Yard plan authorizes only its described build when native mode and permissions allow it",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
}

#[test]
fn codex_plugin_hooks_use_the_native_adapter_with_bounded_commands_and_one_background_worker() {
    let plugin: Value = serde_json::from_str(&read("plugins/codex/loft/plugin.json")).unwrap();
    assert_eq!(plugin["hooks"], "./hooks/hooks.json");
    let manifest: Value =
        serde_json::from_str(&read("plugins/codex/loft/hooks/hooks.json")).unwrap();
    let hooks = manifest["hooks"].as_object().unwrap();
    let mut names: Vec<_> = hooks.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "Interrupt",
            "PostCompact",
            "PostModelRequest",
            "PostToolUse",
            "PreToolUse",
            "SessionEnd",
            "SessionStart",
            "Stop",
            "SubagentStart",
            "SubagentStop",
            "UserPromptSubmit"
        ]
    );
    for (name, groups) in hooks {
        let handlers = groups[0]["hooks"].as_array().unwrap();
        assert_eq!(handlers[0]["type"], "command");
        assert_eq!(handlers[0]["command"], "loft yard codex hook");
        let short = matches!(
            name.as_str(),
            "Interrupt" | "SessionEnd" | "PostModelRequest"
        );
        assert_eq!(handlers[0]["timeout"], if short { 3 } else { 10 });
        assert_eq!(handlers.len(), if short { 1 } else { 2 });
        if !short {
            assert_eq!(handlers[1]["command"], "loft yard codex watch");
            assert_eq!(handlers[1]["type"], "command");
            assert_eq!(handlers[1]["async"], true);
            assert_eq!(handlers[1]["timeout"], 86400);
        }
    }
}

#[test]
fn codex_decision_guidance_uses_automatic_monitoring_with_explicit_wait_fallback() {
    let text = adaptation();
    for phrase in [
        "When decision notifications are available",
        "end your turn after sending the submission",
        "worker monitors fully resolved submissions",
        "automatic monitoring fulfills the shared workflow's wait",
        "unavailable, uncertain or not reported",
        "wait with `--submission`",
        "Never treat a timeout as approval",
        "read with `--mark-read` using your supplied caller identity",
        "exceptional duplicate notification",
        "fresh Yard read",
        "not a new approval",
        "Interruption or session end disarms automatic continuation",
        "genuine user prompt can rearm",
        "Normal turn completion leaves monitoring armed",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
}

#[test]
fn codex_cache_write_guidance_lies_in_the_skill_and_not_in_the_session_context() {
    let text = adaptation();
    let yard = crate::common::yard::Yard::opted_in();
    let reply = super::hook(&yard, &super::event(&yard, "SessionStart"));
    let context = reply["hookOutput"]["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    for phrase in [
        "Zero cache writes from ChatGPT or unclassified sources are unavailable",
        "Verified API-key zeros and positive reported counts remain measured",
        "Raw source values are preserved",
    ] {
        assert!(text.contains(phrase), "{phrase}");
        assert!(!context.contains(phrase), "{phrase}");
    }
    assert!(!context.contains("usage"), "{context}");
}

#[test]
fn the_codex_yard_adaptation_plans_at_a_branch_s_start_and_ends_a_wave_with_codex_review() {
    let text = adaptation();
    for phrase in [
        "at the start of each branch that builds a change, waves included",
        "suggest that the person switch Codex to Plan mode",
        "A wave's closing review runs `codex review --base PARENT`",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
}

#[test]
fn the_codex_yard_adaptation_names_a_wave_s_parent_with_the_parent_option() {
    let text = adaptation();
    for phrase in [
        "Name a wave's parent with `--parent BRANCH:STAGE` on the write that opens the wave's Yard Log",
        "reach the parent's Yard Log with `--tree` naming the parent's worktree",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
}

#[test]
fn the_codex_yard_page_skill_has_the_agent_run_loft_yard_page_once_and_relay_its_words() {
    let package = read("plugins/codex/loft/skills/yard-page/SKILL.md");
    assert_eq!(package, read("crates/loft-cli/skill/yard-page/SKILL.md"));
    assert!(package.starts_with("---\nname: yard-page\ndescription: "));
    let words = package.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        words.contains("Run exactly `loft yard page` once"),
        "{words}"
    );
    assert!(
        words.contains("with no options: it needs no caller, so give it no `--host`, `--session` or other identity"),
        "{words}"
    );
    assert!(
        words.contains("Give the person the words it prints as they are, the address included"),
        "{words}"
    );
    assert!(words.contains("run nothing more"), "{words}");
    assert!(
        words.contains(
            "Where it gives no address, because no page server runs or because one runs but does not serve this tree yet, give the person those words as they are too, and run nothing more"
        ),
        "{words}"
    );
}

#[test]
fn the_claude_code_plugin_carries_no_yard_page_skill() {
    assert!(
        !workspace()
            .join("plugins/claude/loft/skills/yard-page")
            .exists()
    );
}

#[test]
fn both_yard_skills_verify_the_branch_link_and_resume_the_same_wait_after_recovery() {
    for host in ["claude", "codex"] {
        let package = read(&format!("plugins/{host}/loft/skills/yard/SKILL.md"));
        let text = package.split_whitespace().collect::<Vec<_>>().join(" ");
        for phrase in [
            "On first use of Yard",
            "before sending the person to the page for a decision",
            "loft yard page",
            "intended worktree",
            "selected Yard home",
            "verified address for this branch",
            "recover a crashed one",
            "After a deliberate stop",
            "loft yard start",
            "only when the person asks to restore",
            "After recovery run `loft yard page` again",
            "loft yard doctor",
            "without sensitive output",
            "blocked launch",
            "busy port",
            "stuck server",
            "rejected wildcard",
            "Do not kill processes",
            "keep the same submission open",
            "Read the same submission",
            "Never duplicate",
            "decision notifications are available",
        ] {
            assert!(text.contains(phrase), "{host} {phrase}");
        }
        if host == "codex" {
            for phrase in [
                "After a plugin update",
                "modified or untrusted",
                "/hooks",
                "trust only intended changes",
                "Never change or bypass trust",
                "Leave disabled hooks alone",
            ] {
                assert!(text.contains(phrase), "{phrase}");
            }
        }
    }
}
