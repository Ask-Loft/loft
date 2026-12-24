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
import reviewers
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
        usage = {"input_tokens": 7, "cached_input_tokens": 4, "output_tokens": 2}
        events.append({"type": "turn.completed", "usage": usage})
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

    def loft(self, script: str):
        """A stand-in for loft that runs `script`, found on PATH while the result is entered."""
        loft = self.out / "loft"
        loft.write_text(f"#!/bin/sh\n{script}\n")
        loft.chmod(0o755)
        return mock.patch.dict(os.environ, {"PATH": f"{self.out}:/bin:/usr/bin"})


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


def claude_saving(path: str, read: bool) -> str:
    """A Claude stream in which the reviewer saved the diff to `path`, read it or not, then
    answered."""
    calls = [{"type": "tool_use", "id": "t1", "name": "Bash",
              "input": {"command": f"{DIFF} > {path} && wc -l {path}"}}]
    results = [{"type": "tool_result", "tool_use_id": "t1", "is_error": False}]
    if read:
        calls.append({"type": "tool_use", "id": "t2", "name": "Read", "input": {"file_path": path}})
        results.append({"type": "tool_result", "tool_use_id": "t2", "is_error": False})
    return lines(
        {"type": "assistant", "message": {"content": calls}},
        {"type": "user", "message": {"content": results}},
        {"type": "result", "subtype": "success", "is_error": False, "result": "No findings.",
         "modelUsage": {"claude-opus-5-5": {"inputTokens": 3, "outputTokens": 5}}},
    )


class SavedDiffTests(Fixture):
    def judged(self, stdout: str) -> ClaudeRun:
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(stdout)
        run.judge(0, "")
        return run

    def test_a_diff_saved_to_a_file_the_reviewer_read_is_a_review(self) -> None:
        self.assertEqual(self.judged(claude_saving("/tmp/x/diff.txt", read=True)).error, "")

    def test_a_diff_saved_but_never_read_is_no_review(self) -> None:
        self.assertIn("never read the diff", self.judged(claude_saving("/tmp/x/diff.txt", False)).error)

    def test_only_the_exact_diff_saved_whole_counts(self) -> None:
        for command in (f"{DIFF} -- src > /tmp/d", f"git diff --stat {BASE}...{HEAD} > /tmp/d",
                        f"{DIFF} > /tmp/d; cat /etc/passwd", f"{DIFF} | head > /tmp/d"):
            with self.subTest(command=command):
                self.assertIsNone(TARGET.saved_to(command))
        self.assertEqual(TARGET.saved_to(f"{DIFF} > /tmp/d && wc -l /tmp/d"), "/tmp/d")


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

    def test_its_task_is_assigned_to_its_thread_once_the_thread_is_known(self) -> None:
        run = CodexRun(TARGET, self.out, "high")
        self.assertNotIn("assignee", run.task("s", "active"))
        run.read(codex_stream(command(DIFF, 0)))
        self.assertEqual(run.task("s", "done")["assignee"], {"host": "codex", "session": "th1"})

    def test_its_task_is_active_only_once_its_thread_is_known(self) -> None:
        # Active with no assignee, it would be the author's own, and take the author's tokens.
        run = CodexRun(TARGET, self.out, "high")
        waiting = run.task("s", "active")
        self.assertEqual(waiting["state"], "open")
        self.assertIn("reviewing", waiting["detail"])
        run.ident = "th1"
        self.assertEqual(run.task("s", "active")["state"], "active")

    def executed(self, script: str, known, prompt: str = "prompt") -> CodexRun:
        run = CodexRun(TARGET, self.out, "high")
        with mock.patch.object(run, "command", return_value=[sys.executable, "-c", script]):
            run.execute(prompt, known)
        return run

    def test_its_thread_is_told_of_while_it_still_runs_and_once(self) -> None:
        # The run ends only once the file its thread's news makes is there.
        told, threads = self.out / "told", []

        def known(run: CodexRun) -> None:
            threads.append(run.ident)
            told.touch()

        started = json.dumps({"type": "thread.started", "thread_id": "th1"})
        run = self.executed(
            f"import pathlib, sys, time\nprint({started!r}, flush=True)\n"
            f"until = time.monotonic() + 10\n"
            f"while not pathlib.Path({str(told)!r}).exists():\n"
            "    if time.monotonic() > until: sys.exit('the thread was never told of')\n"
            "    time.sleep(0.01)\n"
            f"print({started!r})", known)
        self.assertNotIn("never told of", run.error)
        self.assertEqual(threads, ["th1"])

    def test_a_long_prompt_and_a_long_stream_pass_whole(self) -> None:
        text = "x" * 300_000
        run = self.executed(
            "import sys\nprint('y' * 300_000, flush=True)\nsys.stderr.write('z' * 300_000)\n"
            "print(len(sys.stdin.read()))", None, text)
        self.assertEqual(run.raw_path.read_text(), "y" * 300_000 + "\n300000\n")


class UsageTests(Fixture):
    def test_a_claude_run_records_one_request_per_model_by_its_task(self) -> None:
        models = {"claude-opus-5-5": {"inputTokens": 3, "cacheReadInputTokens": 9,
                                      "cacheCreationInputTokens": 1, "outputTokens": 5},
                  "claude-haiku-5-5": {"inputTokens": 2, "outputTokens": 1}}
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(claude_stream(DIFF, modelUsage=models))
        usage = run.usage()
        self.assertEqual((usage["host"], usage["session"], usage["task"]),
                         ("claude-code", run.ident, run.task_id))
        self.assertEqual(usage["requests"], [
            {"eventId": f"{run.task_id}-claude-opus-5-5", "model": "claude-opus-5-5",
             "tokens": {"input": 3, "cacheRead": 9, "cacheWrite": 1, "output": 5}},
            # A count Claude leaves out stays out, unreported rather than zero.
            {"eventId": f"{run.task_id}-claude-haiku-5-5", "model": "claude-haiku-5-5",
             "tokens": {"input": 2, "output": 1}},
        ])

    def test_a_codex_run_counts_its_cached_input_apart_from_its_input(self) -> None:
        run = CodexRun(TARGET, self.out, "high")
        run.read(codex_stream(command(DIFF, 0)))
        self.assertEqual(run.usage(), {"host": "codex", "session": "th1", "task": run.task_id,
                                       "requests": [{"eventId": f"{run.task_id}-gpt-6.2-astra",
                                                     "model": "gpt-6.2-astra",
                                                     "tokens": {"cacheRead": 4, "output": 2,
                                                                "input": 3}}]})

    def test_a_finished_run_names_its_span_and_times_each_request_at_its_end(self) -> None:
        run = ClaudeRun(TARGET, self.out, "high")
        stream = claude_stream(DIFF)
        with mock.patch.object(run, "command", return_value=[sys.executable, "-c",
                                                             f"print({stream!r})"]):
            run.execute("prompt")
        usage = run.usage()
        self.assertTrue(usage["started"] <= usage["ended"])
        self.assertEqual({r["at"] for r in usage["requests"]}, {usage["ended"]})

    def test_a_failed_claude_result_keeps_its_tokens(self) -> None:
        models = {"claude-opus-5-5": {"inputTokens": 3, "outputTokens": 5}}
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(claude_stream(DIFF, subtype="error_max_turns", is_error=True, modelUsage=models))
        self.assertIn("error_max_turns", run.error)
        self.assertEqual(len(run.usage()["requests"]), 1)
        self.assertIn("tokens: input 3", run.task("s", "open")["detail"])

    def test_a_codex_cached_count_above_its_input_leaves_the_input_out(self) -> None:
        usage = {"input_tokens": 3, "cached_input_tokens": 5, "output_tokens": 1}
        self.assertEqual(reviewers.codex_counts(usage), {"cacheRead": 5, "output": 1})

    def test_a_codex_usage_without_its_cached_count_leaves_the_input_out(self) -> None:
        usage = {"input_tokens": 100, "output_tokens": 1}
        self.assertEqual(reviewers.codex_counts(usage), {"output": 1})

    def test_a_model_without_counts_is_left_out_and_a_flag_is_no_count(self) -> None:
        models = {"claude-opus-5-5": {"inputTokens": 3, "outputTokens": True},
                  "claude-haiku-5-5": {"costUSD": 0.01}}
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(claude_stream(DIFF, modelUsage=models))
        self.assertEqual([r["tokens"] for r in run.usage()["requests"]], [{"input": 3}])

    def test_a_claude_result_without_model_usage_says_none_are_counted(self) -> None:
        run = ClaudeRun(TARGET, self.out, "high")
        run.read(claude_stream(DIFF, modelUsage={}))
        self.assertIsNone(run.usage())
        self.assertIn("none reported per model", run.task("s", "done")["detail"])
        said = io.StringIO()
        with mock.patch("sys.stderr", said):
            self.assertTrue(review.Yard("stage", "me", "claude-code").record_usage(run))
        self.assertIn("reported no tokens per model", said.getvalue())

    def test_tokens_of_a_run_that_names_no_session_are_a_failure(self) -> None:
        whole = codex_stream(command(DIFF, 0)).split("\n", 1)[1]
        in_part = lines({"type": "turn.completed", "usage": {"input_tokens": 100}})
        for stream in (whole, in_part):
            run, stderr = CodexRun(TARGET, self.out, "high"), io.StringIO()
            run.read(stream)
            with self.subTest(stream=stream), mock.patch("sys.stderr", stderr):
                self.assertFalse(review.Yard("stage", "me", "claude-code").record_usage(run))
                self.assertTrue(review.Yard(None, None, None).record_usage(run))
                self.assertIn("names no thread", stderr.getvalue())

    def test_a_run_that_made_no_request_records_none(self) -> None:
        run = CodexRun(TARGET, self.out, "high")
        run.read(codex_stream(command(DIFF, 0), completed=False))
        self.assertIsNone(run.usage())
        self.assertTrue(review.Yard("stage", "me", "claude-code").record_usage(run))

    def counted(self, script: str) -> tuple[bool, str]:
        run = CodexRun(TARGET, self.out, "high")
        run.read(codex_stream(command(DIFF, 0)))
        yard, stderr = review.Yard("stage", "me", "claude-code"), io.StringIO()
        with self.loft(script), mock.patch("sys.stderr", stderr):
            return yard.record_usage(run), stderr.getvalue()

    def test_the_runs_document_reaches_loft_yard_usage(self) -> None:
        seen = self.out / "seen"
        counted, _ = self.counted(f'echo "$@" > {seen}.args; cat > {seen}')
        self.assertTrue(counted)
        self.assertTrue(seen.with_suffix(".args").read_text().startswith("yard usage --input -"))
        self.assertEqual(json.loads(seen.read_text())["session"], "th1")

    def test_a_loft_without_the_command_leaves_the_tokens_in_the_task_and_succeeds(self) -> None:
        counted, said = self.counted("echo \"error: unrecognized subcommand 'usage'\" >&2; exit 2")
        self.assertTrue(counted)
        self.assertIn("has no `loft yard usage`", said)

    def test_any_other_usage_error_of_loft_is_a_failure(self) -> None:
        counted, said = self.counted("echo \"error: unexpected argument '--tree'\" >&2; exit 2")
        self.assertFalse(counted)
        self.assertNotIn("has no `loft yard usage`", said)

    def test_a_record_that_loft_refuses_is_reported(self) -> None:
        counted, said = self.counted('echo refused; exit 1')
        self.assertFalse(counted)
        self.assertIn("refused", said)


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

    def recorded(self, script: str) -> tuple[bool, list[list[dict]], str]:
        """Two writes of a run's task to a loft that runs `script` with each batch in `$batch`:
        whether both were taken, the batches it was given, and what the script said."""
        seen = self.out / "seen"
        loft = self.loft(f'batch=$(cat)\necho "$batch" >> {seen}\n{script}')
        yard, stderr = review.Yard("stage", "session", "claude-code"), io.StringIO()
        run = ClaudeRun(TARGET, self.out, "high")
        with loft, mock.patch("sys.stderr", stderr):
            taken = [yard.record([run], state) for state in ("active", "done")]
        batches = [json.loads(line) for line in seen.read_text().splitlines()]
        return all(taken), batches, stderr.getvalue()

    def test_a_runs_task_is_a_review(self) -> None:
        taken, batches, said = self.recorded("exit 0")
        self.assertTrue(taken)
        self.assertEqual([batch[0]["type"] for batch in batches], ["review", "review"])
        self.assertEqual(said, "")

    def test_a_loft_that_knows_no_review_is_given_the_task_without_its_type(self) -> None:
        refusal = '{"errors":[{"message":"block `r`, field `type`: is not one of `regular`, `fix`"}]}'
        taken, batches, said = self.recorded(
            f"case \"$batch\" in *'\"type\"'*) echo '{refusal}'; exit 1;; esac")
        self.assertTrue(taken)
        self.assertEqual(["type" in batch[0] for batch in batches], [True, False, False])
        self.assertEqual(said.count("knows no task of the type `review`"), 1)

    def test_a_refusal_of_another_field_is_reported_and_not_written_again(self) -> None:
        taken, batches, said = self.recorded("echo 'block `r`, field `serves`: is required'; exit 1")
        self.assertFalse(taken)
        self.assertEqual(len(batches), 2)
        self.assertIn("Yard Log refused the tasks", said)

    def test_only_a_stage_the_author_owns_records_the_runs(self) -> None:
        mine = {"host": "claude-code", "session": "me"}
        read = {"stages": [{"id": "review", "owner": mine}]}
        self.assertEqual(review.stage_refusal(read, "review", "claude-code", "me"), "")
        self.assertIn("not the author's own", review.stage_refusal(read, "review", "codex", "me"))
        self.assertIn("no stage", review.stage_refusal(read, "other", "claude-code", "me"))

    def test_a_session_that_continues_the_owner_records_the_runs(self) -> None:
        earlier = {"host": "claude-code", "session": "before-clear"}
        read = {"stages": [{"id": "review", "owner": earlier}],
                "context": {"stage": {"id": "review", "title": "Review"}}}
        self.assertEqual(review.stage_refusal(read, "review", "claude-code", "after-clear"), "")
        read["context"]["stage"]["id"] = "build"
        self.assertIn("not the author's own",
                      review.stage_refusal(read, "review", "claude-code", "after-clear"))

    def test_no_stage_records_nothing_and_succeeds(self) -> None:
        self.assertTrue(review.Yard(None, None, None).record([], "active"))

    def warned(self, answer: str, code: int = 0) -> str:
        with self.loft(f"cat <<'END'\n{answer}\nEND\nexit {code}"):
            return review.unrecorded("feature")

    def test_a_run_without_a_stage_beside_an_open_yard_log_is_warned_of(self) -> None:
        def read(revision: int, closed: str) -> str:
            return json.dumps({"revision": revision, "yardLog": {"closedBy": closed}})
        said = self.warned(read(3, "open"))
        self.assertIn("feature", said)
        self.assertIn("--stage", said)
        for answer in (read(0, "open"), read(3, "agent")):
            with self.subTest(answer=answer):
                self.assertEqual(self.warned(answer), "")
        self.assertEqual(self.warned(read(3, "open"), 1), "")

    def test_a_run_without_a_stage_and_without_loft_is_silent(self) -> None:
        with mock.patch.dict(os.environ, {"PATH": str(self.out)}):
            self.assertEqual(review.unrecorded("feature"), "")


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
        yard.record.return_value = yard.record_usage.return_value = True
        with mock.patch("review.git", git), mock.patch("sys.stderr"):
            return review.finish(run, TARGET, yard), run, yard

    def test_a_run_on_an_unmoved_tree_records_its_end(self) -> None:
        recorded, run, yard = self.finish(stub_git())
        self.assertTrue(recorded)
        self.assertEqual(run.error, "")
        yard.record.assert_called_once_with([run])
        yard.record_usage.assert_called_once_with(run)

    def test_tokens_are_counted_only_once_yard_log_took_the_runs_end(self) -> None:
        run, yard = CodexRun(TARGET, self.out, "high"), mock.Mock()
        yard.record.return_value = False
        with mock.patch("review.git", stub_git()), mock.patch("sys.stderr"):
            self.assertFalse(review.finish(run, TARGET, yard))
        yard.record_usage.assert_not_called()

    def test_a_run_during_which_head_moved_fails_and_records_its_end(self) -> None:
        recorded, run, yard = self.finish(stub_git(head="c" * 40))
        self.assertIn("the tree moved during the run", run.error)
        yard.record.assert_called_once_with([run])

    def test_a_run_whose_session_is_known_is_active_only_on_the_branch_it_began_on(self) -> None:
        for git, writes in ((stub_git(), 1), (stub_git(head="c" * 40), 1),
                            (stub_git(branch="other"), 0)):
            run, yard = CodexRun(TARGET, self.out, "high"), mock.Mock()
            yard.record.return_value = True
            with self.subTest(writes=writes), mock.patch("review.git", git), \
                    mock.patch("sys.stderr"):
                self.assertEqual(review.known(run, TARGET, yard), writes == 1)
                self.assertEqual(yard.record.mock_calls, [mock.call([run], "active")] * writes)

    def test_a_round_whose_start_yard_log_refused_fails_though_its_end_was_taken(self) -> None:
        for refused, passes in ((True, False), (False, True)):
            run, yard = CodexRun(TARGET, self.out, "high"), mock.Mock()
            yard.record.side_effect = lambda runs, state=None, no=refused: state is None or not no
            yard.record_usage.return_value = True
            started = json.dumps({"type": "thread.started", "thread_id": "th1"})
            answer = [sys.executable, "-c", f"print({started!r})"]
            with self.subTest(refused=refused), mock.patch("review.git", stub_git()), \
                    mock.patch.object(run, "command", return_value=answer):
                self.assertEqual(review.reviewed(run, "prompt", TARGET, yard), passes)
                yard.record_usage.assert_called_once_with(run)

    def without_loft(self, git, stage: str | None) -> tuple[bool, CodexRun, str]:
        """A run to its end with `git` and no `loft` to start; whether its records were taken, and
        what was printed."""
        run, yard = CodexRun(TARGET, self.out, "high"), review.Yard(stage, "a", "claude-code")
        run.review_path.write_text("No findings.")
        answer = [sys.executable, "-c", f"print({codex_stream(command(DIFF, 0))!r})"]
        with mock.patch.dict(os.environ, {"PATH": str(self.out)}), mock.patch("review.git", git), \
                mock.patch.object(run, "command", return_value=answer), \
                mock.patch("sys.stderr", io.StringIO()) as printed:
            taken = review.reviewed(run, "prompt", TARGET, yard)
        return taken, run, printed.getvalue()

    def test_a_review_is_kept_though_loft_cannot_be_started(self) -> None:
        taken, run, printed = self.without_loft(stub_git(), "s")
        self.assertEqual((taken, run.error, run.text), (False, "", "No findings."))
        self.assertIn("could not be started", printed)

    def test_a_review_is_kept_though_recording_its_start_raises(self) -> None:
        run, yard = CodexRun(TARGET, self.out, "high"), mock.Mock()
        yard.record.side_effect = ValueError("not UTF-8")
        with mock.patch("review.git", stub_git()), \
                mock.patch("sys.stderr", io.StringIO()) as printed:
            self.assertFalse(review.known(run, TARGET, yard))
        self.assertIn("start was not recorded in Yard Log: ValueError: not UTF-8",
                      printed.getvalue())

    def test_git_that_cannot_be_started_is_a_tree_that_cannot_be_read(self) -> None:
        with mock.patch("review.git", side_effect=FileNotFoundError("git")):
            self.assertEqual(review.moved(TARGET)[0], "unreadable")

    def test_a_skipped_start_is_named_and_not_taken_only_where_a_stage_is_given(self) -> None:
        for stage, skipped in (("s", True), (None, False)):
            run, yard = CodexRun(TARGET, self.out, "high"), review.Yard(stage, "a", "claude-code")
            with self.subTest(stage=stage), mock.patch("review.git", stub_git(branch="other")), \
                    mock.patch("sys.stderr", io.StringIO()) as printed:
                self.assertEqual(review.known(run, TARGET, yard), not skipped)
                self.assertEqual("start was not recorded in Yard Log: the branch feature is no "
                                 "longer checked out" in printed.getvalue(), skipped)

    def test_a_run_without_a_stage_that_ended_elsewhere_names_no_task(self) -> None:
        _, run, printed = self.without_loft(stub_git(branch="other"), None)
        self.assertIn("the tree moved during the run", run.error)
        self.assertEqual(printed, "")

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
