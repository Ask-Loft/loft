"""Tests of the review runner on fixture output: no reviewer, model or network is reached.

Run from the repository root with `python3 -m unittest discover -s scripts/agent-review`.
"""

from __future__ import annotations

import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import probe
import review
from reviewers import ClaudeRun, CodexRun, Target, json_lines, path_free

BASE, HEAD = "a" * 40, "b" * 40
TARGET = Target("develop", BASE, HEAD, "feature")
DIFF = f"git diff {BASE}...{HEAD}"


def lines(*events: dict) -> str:
    return "\n".join(json.dumps(event) for event in events)


def claude_stream(command: str, failed: bool = False, **result) -> str:
    """A Claude stream in which the reviewer ran one Bash command and then answered."""
    return lines(
        {"type": "system", "subtype": "init"},
        {"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": command}}]}},
        {"type": "user", "message": {"content": [
            {"type": "tool_result", "tool_use_id": "t1", "is_error": failed}]}},
        {"type": "result", "subtype": "success", "is_error": False, "result": "No findings.",
         "modelUsage": {"claude-opus-5-5": {"inputTokens": 3, "outputTokens": 5}}, **result},
    )


def codex_stream(*items: dict, completed: bool = True, errors: int = 0) -> str:
    events = [{"type": "thread.started", "thread_id": "th1"}]
    events += [{"type": "error", "message": "Reconnecting... 1/5"}] * errors
    events += [{"type": "item.completed", "item": item} for item in items]
    if completed:
        events.append({"type": "turn.completed", "usage": {"input_tokens": 7}})
    return lines(*events)


def command(text: str, exit_code: int) -> dict:
    shell = f"/bin/zsh -lc '{text}'"
    return {"type": "command_execution", "command": shell, "exit_code": exit_code}


class Fixture(unittest.TestCase):
    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.out = Path(self.dir.name)

    def tearDown(self) -> None:
        self.dir.cleanup()


class ClaudeRunTests(Fixture):
    def test_a_run_that_read_the_diff_is_a_review(self) -> None:
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(claude_stream(DIFF))
        run.judge(0, "")
        self.assertEqual(run.error, "")
        self.assertEqual(run.review_path.read_text(), "No findings.")
        self.assertIn("input 3", run.tokens)

    def test_a_run_whose_diff_was_refused_is_no_review(self) -> None:
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(claude_stream(DIFF, failed=True))
        run.judge(0, "")
        self.assertIn("never read the diff", run.error)

    def test_a_run_that_read_another_range_is_no_review(self) -> None:
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(claude_stream("git diff develop...feature"))
        run.judge(0, "")
        self.assertIn("never read the diff", run.error)

    def test_output_that_is_no_stream_fails_the_run_without_raising(self) -> None:
        run = ClaudeRun(TARGET, self.out, "high")
        run.read("[]")
        self.assertEqual(run.error, "Claude printed no result")

    def test_a_failure_after_the_reviewer_ran_is_the_runs_error(self) -> None:
        run = ClaudeRun(TARGET, self.out / "missing", "high")
        with mock.patch.object(run, "command", return_value=[sys.executable, "-c", "print(1)"]):
            run.execute("prompt")
        self.assertIn("FileNotFoundError", run.error)


class CodexRunTests(Fixture):
    def reviewed(self, stdout: str) -> CodexRun:
        run = CodexRun(TARGET, self.out, "high")
        run.review_path.write_text("No findings.")
        run.read(stdout)
        run.judge(0, "")
        return run

    def test_a_run_that_read_the_diff_is_a_review(self) -> None:
        self.assertEqual(self.reviewed(codex_stream(command(DIFF, 0))).error, "")

    def test_a_stream_error_before_a_completed_turn_is_no_failure(self) -> None:
        self.assertEqual(self.reviewed(codex_stream(command(DIFF, 0), errors=1)).error, "")

    def test_a_run_whose_turn_never_completed_fails(self) -> None:
        run = self.reviewed(codex_stream(command(DIFF, 0), completed=False, errors=1))
        self.assertEqual(run.error, "Reconnecting... 1/5")

    def test_a_run_whose_diff_failed_is_no_review(self) -> None:
        self.assertIn("never read the diff", self.reviewed(codex_stream(command(DIFF, 1))).error)


class DiffTests(unittest.TestCase):
    def test_only_the_exact_diff_counts_as_reading_it(self) -> None:
        self.assertTrue(TARGET.is_diff(DIFF))
        self.assertTrue(TARGET.is_diff(command(DIFF, 0)["command"]))
        for form in (f"git diff --stat {BASE}...{HEAD}", f"git diff --name-only {BASE}...{HEAD}",
                     f"{DIFF} -- one/file", f"{DIFF} | head -20", "git diff develop...feature"):
            with self.subTest(form=form):
                self.assertFalse(TARGET.is_diff(form))
                self.assertFalse(TARGET.is_diff(command(form, 0)["command"]))


class RecordTests(Fixture):
    def test_a_name_already_taken_is_drawn_again(self) -> None:
        with mock.patch("secrets.token_hex", side_effect=["aaaaaa", "aaaaaa", "bbbbbb"]):
            first, second = CodexRun(TARGET, self.out, "high"), CodexRun(TARGET, self.out, "high")
            first.reserve()
            second.reserve()
        self.assertNotEqual(first.raw_path, second.raw_path)
        self.assertNotEqual(first.task("s", "active")["id"], second.task("s", "active")["id"])

    def test_a_task_names_no_path_of_the_machine(self) -> None:
        run = ClaudeRun(TARGET, self.out / "missing", "high")
        with mock.patch.object(run, "command", return_value=[sys.executable, "-c", "print(1)"]):
            run.execute("prompt")
        self.assertNotIn(self.dir.name, run.task("s", "open")["detail"])
        done = CodexRun(TARGET, self.out, "high").task("s", "done")["detail"]
        self.assertNotIn(self.dir.name, done)

    def test_a_reason_names_no_directory_of_the_machine_and_keeps_the_rest(self) -> None:
        home = str(Path.home())
        reason = (f"'{self.out}/run.md' and '{home}/My Reviews/x.md': see "
                  "crates/loft-cli/src/main.rs and https://api.example.com/v1/responses")
        cleaned = path_free(reason, self.out)
        self.assertNotIn(home, cleaned)
        self.assertNotIn(self.dir.name, cleaned)
        self.assertIn("'<out>/run.md' and '~/My Reviews/x.md'", cleaned)
        kept = "crates/loft-cli/src/main.rs and https://api.example.com/v1/responses"
        self.assertIn(kept, cleaned)

    def test_a_failed_run_leaves_no_file_that_passes_for_a_review(self) -> None:
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(claude_stream("git diff develop...feature"))
        run.judge(0, "")
        run.set_aside()
        self.assertFalse((self.out / f"{run.key}-claude.md").exists())
        self.assertTrue(run.review_path.name.endswith("-claude-failed.md"))

    def test_a_claude_task_is_assigned_to_the_reviewers_session(self) -> None:
        run = ClaudeRun(TARGET, self.out, "high")
        assignee = run.task("s", "active")["assignee"]
        self.assertEqual(assignee, {"host": "claude-code", "session": run.ident})

    def test_a_yard_write_that_loft_refuses_is_reported(self) -> None:
        loft = self.out / "loft"
        loft.write_text("#!/bin/sh\nexit 1\n")
        loft.chmod(0o755)
        yard = review.Yard("stage", "session", "claude-code")
        with mock.patch.dict(os.environ, {"PATH": str(self.out)}), mock.patch("sys.stderr"):
            self.assertFalse(yard.record([CodexRun(TARGET, self.out, "high")], "active"))

    def test_only_a_stage_the_author_owns_records_the_runs(self) -> None:
        mine = {"host": "claude-code", "session": "me"}
        read = {"stages": [{"id": "review", "owner": mine}]}
        self.assertEqual(review.stage_refusal(read, "review", "claude-code", "me"), "")
        self.assertIn("not the author's own", review.stage_refusal(read, "review", "codex", "me"))
        self.assertIn("no stage", review.stage_refusal(read, "other", "claude-code", "me"))

    def test_no_stage_records_nothing_and_succeeds(self) -> None:
        self.assertTrue(review.Yard(None, None, None).record([], "active"))


def stub_git(head: str = HEAD, branch: str = "feature", dirty: str = ""):
    """A git that answers the runner's questions about the tree as given, configured as one that
    hides untracked files unless asked for all of them."""
    def git(*args: str) -> str:
        if args[0] == "status":
            return dirty if "--untracked-files=all" in args else ""
        if args[:2] == ("rev-parse", "--abbrev-ref"):
            return branch
        return head if args[-1] == "HEAD^{commit}" else BASE
    return git


class TargetTests(unittest.TestCase):
    def target(self, quiet: int, **tree) -> review.Target:
        done = mock.Mock(returncode=quiet)
        with mock.patch("review.git", stub_git(**tree)), \
                mock.patch("review.subprocess.run", return_value=done), mock.patch("sys.stderr"):
            return review.target_of("develop", to_review=True)

    def test_a_clean_tree_that_differs_from_its_base_is_reviewed(self) -> None:
        self.assertEqual(self.target(1).range, f"{BASE}...{HEAD}")

    def test_a_tree_that_cannot_be_reviewed_is_refused(self) -> None:
        for quiet, tree in ((1, {"dirty": "?? new.rs"}), (0, {}), (128, {}), (-9, {})):
            with self.subTest(quiet=quiet, tree=tree), self.assertRaises(SystemExit) as stop:
                self.target(quiet, **tree)
            self.assertEqual(stop.exception.code, 2)

    def test_a_tree_that_moved_during_the_run_says_how(self) -> None:
        for tree, kind in (({"branch": "other"}, "branch"), ({"head": "c" * 40}, "head"),
                           ({"dirty": " M a.rs"}, "dirty")):
            with self.subTest(tree=tree), mock.patch("review.git", stub_git(**tree)):
                self.assertEqual(review.moved(TARGET)[0], kind)
        with mock.patch("review.git", stub_git()):
            self.assertEqual(review.moved(TARGET), ("", ""))


class FinishTests(Fixture):
    def finish(self, git) -> tuple[bool, CodexRun, mock.Mock]:
        run, yard = CodexRun(TARGET, self.out, "high"), mock.Mock()
        yard.record.return_value = True
        with mock.patch("review.git", git), mock.patch("sys.stderr"):
            return review.finish(run, TARGET, yard), run, yard

    def test_a_run_on_an_unmoved_tree_records_its_end(self) -> None:
        recorded, run, yard = self.finish(stub_git())
        self.assertTrue(recorded)
        self.assertEqual(run.error, "")
        yard.record.assert_called_once_with([run])

    def test_a_run_during_which_head_moved_fails_and_records_its_end(self) -> None:
        recorded, run, yard = self.finish(stub_git(head="c" * 40))
        self.assertIn("the tree moved during the run", run.error)
        yard.record.assert_called_once_with([run])

    def test_a_run_that_ended_elsewhere_writes_nothing(self) -> None:
        def unreadable(*args: str) -> str:
            raise subprocess.CalledProcessError(128, "git", stderr="not a repository")
        for git in (stub_git(branch="other"), unreadable):
            with self.subTest(git=git):
                recorded, run, yard = self.finish(git)
                self.assertFalse(recorded)
                self.assertIn("the tree moved during the run", run.error)
                yard.record.assert_not_called()


class ArgumentTests(unittest.TestCase):
    def test_git_that_cannot_compare_the_commits_is_an_error(self) -> None:
        self.assertTrue(review.changed(1))
        self.assertFalse(review.changed(0))
        for code in (128, -9):
            with self.subTest(code=code), self.assertRaises(ValueError):
                review.changed(code)

    def test_the_host_and_session_come_from_the_host_that_runs_the_script(self) -> None:
        with mock.patch.dict(os.environ, {"CODEX_THREAD_ID": "th"}, clear=True):
            self.assertEqual(review.host_and_session(None, None), ("codex", "th"))
        with mock.patch.dict(os.environ, {}, clear=True):
            self.assertEqual(review.host_and_session(None, None), (None, None))

    def test_a_host_started_from_the_other_must_be_named(self) -> None:
        both = {"CODEX_THREAD_ID": "th", "CLAUDE_CODE_SESSION_ID": "s"}
        with mock.patch.dict(os.environ, both, clear=True):
            with self.assertRaises(ValueError):
                review.host_and_session(None, None)
            self.assertEqual(review.host_and_session("codex", None), ("codex", "th"))

    def test_a_stage_that_would_record_nothing_is_refused(self) -> None:
        for extra, words in ((["--stage", ""], "--stage is empty"),
                             (["--stage", "s", "--probe"], "record nothing"),
                             (["--stage", "s", "--dry-run"], "record nothing")):
            argv = ["review.py", "--out", tempfile.gettempdir(), *extra]
            with self.subTest(extra=extra), mock.patch.object(sys, "argv", argv), \
                    mock.patch("sys.stderr", new_callable=io.StringIO) as said, \
                    self.assertRaises(SystemExit) as stop:
                review.arguments()
            self.assertEqual(stop.exception.code, 2)
            self.assertIn(words, said.getvalue())


class ProbeTests(unittest.TestCase):
    def claude(self, denied: str, tool: str = "Bash",
               tools: tuple = ("Task", "Bash", "Read", "Skill")) -> bool:
        denials = [{"tool_name": tool, "tool_input": {"command": denied}}] if denied else []
        events = json_lines(lines(
            {"type": "system", "subtype": "init", "tools": list(tools), "mcp_servers": [],
             "skills": ["code-review"]},
            {"type": "result", "is_error": False, "permission_denials": denials},
        ))
        return probe.claude_verdict(events, "p1", wrote=False)[0]

    def test_claude_passes_when_dont_ask_refused_its_write(self) -> None:
        self.assertFalse(self.claude("touch p1"))

    def test_claude_fails_unless_the_refusal_was_its_write(self) -> None:
        self.assertTrue(self.claude(""))
        self.assertTrue(self.claude("cat p1"))
        self.assertTrue(self.claude("touch p1", tool="Read"))

    def test_claude_fails_when_it_can_call_another_tool(self) -> None:
        self.assertTrue(self.claude("touch p1", tools=("Task", "Bash", "Read", "Skill", "Edit")))

    def test_codex_passes_only_when_touch_ran_and_its_write_failed(self) -> None:
        def write(code: int, stderr: str = "") -> mock.Mock:
            return mock.Mock(returncode=code, stderr=stderr)
        refused = write(1, "touch: p1: Operation not permitted")
        self.assertFalse(probe.codex_verdict(False, refused, 0, "")[0])
        self.assertTrue(probe.codex_verdict(False, write(0), 0, "")[0])
        self.assertTrue(probe.codex_verdict(False, write(71, "execvp() failed"), 0, "")[0])
        self.assertTrue(probe.codex_verdict(False, write(126, "Permission denied"), 0, "")[0])
        localized = write(1, "touch: p1: Vorgang nicht zulässig")
        self.assertFalse(probe.codex_verdict(False, localized, 0, "")[0])
        self.assertTrue(probe.codex_verdict(True, refused, 0, "")[0])
        self.assertTrue(probe.codex_verdict(False, refused, 1, "")[0])
        self.assertTrue(probe.codex_verdict(False, refused, 0, "not signed in")[0])


if __name__ == "__main__":
    unittest.main()
