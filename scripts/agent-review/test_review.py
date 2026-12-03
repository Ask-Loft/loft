"""Tests of the review runner on fixture output: no reviewer, model or network is reached.

Run from the repository root with `python3 -m unittest discover -s scripts/agent-review`.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import probe
import review
from reviewers import ClaudeRun, CodexRun, Target, json_lines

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


class RecordTests(Fixture):
    def test_each_invocation_has_files_and_a_task_of_its_own(self) -> None:
        first, second = CodexRun(TARGET, self.out, "high"), CodexRun(TARGET, self.out, "high")
        self.assertNotEqual(first.review_path, second.review_path)
        self.assertNotEqual(first.task("s", "active")["id"], second.task("s", "active")["id"])

    def test_a_task_names_no_path_of_the_machine(self) -> None:
        run = CodexRun(TARGET, self.out, "high")
        self.assertNotIn(str(self.out), run.task("s", "done")["detail"])

    def test_a_yard_write_that_loft_refuses_is_reported(self) -> None:
        loft = self.out / "loft"
        loft.write_text("#!/bin/sh\nexit 1\n")
        loft.chmod(0o755)
        yard = review.Yard("stage", "session", "claude-code")
        with mock.patch.dict(os.environ, {"PATH": str(self.out)}), mock.patch("sys.stderr"):
            self.assertFalse(yard.record([CodexRun(TARGET, self.out, "high")], "active"))

    def test_no_stage_records_nothing_and_succeeds(self) -> None:
        self.assertTrue(review.Yard(None, None, None).record([], "active"))


class ArgumentTests(unittest.TestCase):
    def test_git_that_cannot_compare_the_commits_is_no_change(self) -> None:
        self.assertTrue(review.changed(1))
        self.assertFalse(review.changed(0))
        with self.assertRaises(ValueError):
            review.changed(128)

    def test_the_host_and_session_come_from_the_host_that_runs_the_script(self) -> None:
        with mock.patch.dict(os.environ, {"CODEX_THREAD_ID": "th"}, clear=True):
            self.assertEqual(review.host_and_session(None, None), ("codex", "th"))
        with mock.patch.dict(os.environ, {}, clear=True):
            self.assertEqual(review.host_and_session(None, None), (None, None))


class ProbeTests(unittest.TestCase):
    def claude(self, denied: str, tools: tuple = ("Task", "Bash", "Read", "Skill")) -> bool:
        events = json_lines(lines(
            {"type": "system", "subtype": "init", "tools": list(tools), "mcp_servers": [],
             "skills": ["code-review"]},
            {"type": "result", "is_error": False,
             "permission_denials": [{"tool_input": {"command": denied}}] if denied else []},
        ))
        return probe.claude_verdict(events, "p1", wrote=False)[0]

    def test_claude_passes_when_dont_ask_refused_its_write(self) -> None:
        self.assertFalse(self.claude("touch p1"))

    def test_claude_fails_when_it_never_tried_the_write(self) -> None:
        self.assertTrue(self.claude(""))

    def test_claude_fails_when_it_can_call_another_tool(self) -> None:
        self.assertTrue(self.claude("touch p1", tools=("Task", "Bash", "Read", "Skill", "Edit")))

    def test_codex_passes_only_when_the_sandbox_refused_the_write(self) -> None:
        self.assertFalse(probe.codex_verdict(False, 1, 0, "")[0])
        self.assertTrue(probe.codex_verdict(False, 0, 0, "")[0])
        self.assertTrue(probe.codex_verdict(True, 1, 0, "")[0])
        self.assertTrue(probe.codex_verdict(False, 1, 0, "not signed in")[0])


if __name__ == "__main__":
    unittest.main()
