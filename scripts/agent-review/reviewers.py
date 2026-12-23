"""The two reviewers review.py runs: how each is started, and what its run left.

A run counts as a review only when its reviewer read the round's diff: the exact
`git diff <base>...<head>` the prompt names, run with success. Anything less, from a refused
command to output the runner cannot read, fails the run with its reason, and never raises.
"""

from __future__ import annotations

import json
import os
import secrets
import shlex
import subprocess
import tempfile
import uuid
from collections.abc import Callable
from datetime import datetime, timezone
from pathlib import Path

CLAUDE_MODEL = "claude-opus-5-5"
CODEX_MODEL = "gpt-6.2-astra"
# The reasoning effort of both models, which is also /code-review's level; the first is the floor.
EFFORTS = ("high", "xhigh")

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SETTINGS = HERE / "reviewer-settings.json"
CLAUDE_TOOLS = ("Agent", "Bash", "Read", "Skill")
NO_DIFF = "the reviewer never read the diff"
# Each count of a model's request in Claude's modelUsage, by the name `loft yard usage` gives it.
CLAUDE_COUNTS = {"input": "inputTokens", "cacheRead": "cacheReadInputTokens",
                 "cacheWrite": "cacheCreationInputTokens", "output": "outputTokens"}


def read_only_rule() -> str:
    """The Claude reviewer's system rule, naming the commands its settings allow."""
    allowed = json.loads(SETTINGS.read_text())["permissions"]["allow"]
    commands = ", ".join(rule.removeprefix("Bash(").removesuffix(":*)") for rule in allowed)
    return (
        "Read-only reviewer. The branch is already in the repository: never fetch, check out or "
        f"write. Run only these commands, alone or piped into each other: {commands}. No "
        "redirects, cd, variables or loops."
    )


def json_lines(text: str) -> list[dict]:
    """The JSON objects of a stream, one per line; any other line is skipped."""
    events = []
    for line in text.splitlines():
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(event, dict):
            events.append(event)
    return events


class Target:
    """What a round reviews: the base and head commits, and the names they are known by."""

    def __init__(self, base: str, base_commit: str, head: str, branch: str) -> None:
        self.base, self.base_commit, self.head, self.branch = base, base_commit, head, branch
        self.short = head[:12]
        self.range = f"{base_commit}...{head}"
        self.diff = f"git diff {self.range}"

    def is_diff(self, command: str) -> bool:
        """Whether a shell command a reviewer ran is exactly this round's diff: no statistics,
        no path filter and no pipe count, nor any other range."""
        return unwrapped(command).strip() == self.diff

    def saved_to(self, command: str) -> str | None:
        """The file a shell command wrote exactly this round's diff into, and nothing more, as a
        reviewer does with a diff too large to be shown; commands after `&&` are its own."""
        first = unwrapped(command).split("&&")[0].strip()
        prefix = f"{self.diff} > "
        path = first[len(prefix):].strip() if first.startswith(prefix) else ""
        return path if path and not any(c in path for c in " ;|&<>") else None


def unwrapped(command: str) -> str:
    """A command without the shell Codex runs it through (`/bin/zsh -lc '…'`)."""
    try:
        words = shlex.split(command)
    except ValueError:
        return command
    if len(words) == 3 and words[0].endswith("sh") and words[1] in ("-c", "-lc"):
        return words[2]
    return command


def counts(usage: dict, names: dict[str, str]) -> dict:
    """The counts `usage` reports, by the names `loft yard usage` gives them; a count it leaves
    out stays out, so that Loft counts it as unreported rather than as zero."""
    return {loft: usage[key] for loft, key in names.items() if type(usage.get(key)) is int}


def utc_now() -> str:
    """The time now in UTC, to the second, as Loft writes a time."""
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def path_free(text: str, out: Path) -> str:
    """Text with the machine's directories it may name, the output directory, the tree and the
    home directory, in each spelling the system gives them, replaced by a label, so that no
    record names where the run happened."""
    labels = {}
    for directory, label in ((out, "<out>"), (ROOT, "<tree>"), (Path.home(), "~")):
        for spelling in {str(directory), os.path.realpath(directory)}:
            labels.setdefault(spelling, label)
    for spelling in sorted(labels, key=len, reverse=True):
        text = text.replace(spelling, labels[spelling])
    return text


class Run:
    """One reviewer's run on a target: its command, and what it left."""

    name = label = model = host = ident_noun = raw_suffix = ""

    def __init__(self, target: Target, out: Path, effort: str) -> None:
        self.target, self.effort, self.out = target, effort, out
        self.name_files(secrets.token_hex(6))
        self.text = self.ident = self.tokens = self.error = ""
        self.read_the_diff = False
        self.events: list[dict] = []
        # The requests the reviewer made, each a model and its counts, as its output names them.
        self.requests: list[dict] = []
        self.started = self.ended = ""

    def name_files(self, suffix: str) -> None:
        self.key = f"{self.target.short}-{suffix}"
        self.task_id = f"review-{self.name}-{self.key}"
        self.review_path = self.out / f"{self.key}-{self.name}.md"
        self.raw_path = self.out / f"{self.key}-{self.name}.{self.raw_suffix}"

    def reserve(self) -> None:
        """Claim the run's files by creating its raw output exclusively, drawing another name
        while one is taken, so that no run overwrites another's files or Yard task."""
        while True:
            try:
                self.raw_path.open("x").close()
                return
            except FileExistsError:
                self.name_files(secrets.token_hex(6))

    def prompt(self, text: str) -> str:
        return text

    def command(self, prompt: str) -> list[str]:
        raise NotImplementedError

    def stdin(self, prompt: str) -> str:
        """What the reviewer reads on standard input, which ends there."""
        raise NotImplementedError

    def read(self, stdout: str) -> None:
        raise NotImplementedError

    def identify(self, events: list[dict]) -> None:
        """Take the run's session from events of its output, where the reviewer names it there."""

    def execute(self, prompt: str, known: Callable[[Run], None] | None = None) -> None:
        """Run the reviewer to its end and keep what it left; a failure is kept, never raised.
        `known` is told of the run once its output names a session not known before, while the
        reviewer goes on."""
        self.started = utc_now()
        try:
            returncode, stdout, stderr = self.stream(prompt, known)
            self.raw_path.write_text(stdout)
            self.read(stdout)
            self.judge(returncode, stderr)
        except Exception as error:  # A run's failure is its task's reason, not a traceback.
            self.error = self.error or f"{type(error).__name__}: {error}"
        self.ended = utc_now()
        self.set_aside()

    def stream(self, prompt: str, known: Callable[[Run], None] | None) -> tuple[int, str, str]:
        """Run the reviewer, reading its output as it comes: its exit code and both its outputs.
        Its input and its errors are files, so that no full pipe holds it or this script up."""
        with tempfile.TemporaryFile("w+") as given, tempfile.TemporaryFile("w+") as errors:
            given.write(self.stdin(prompt))
            given.seek(0)
            output = []
            with subprocess.Popen(
                self.command(prompt), cwd=ROOT, stdin=given, stdout=subprocess.PIPE,
                stderr=errors, text=True,
            ) as process:
                for line in process.stdout:
                    output.append(line)
                    if not self.ident:
                        self.identify(json_lines(line))
                        if self.ident and known:
                            known(self)
            errors.seek(0)
            return process.returncode, "".join(output), errors.read()

    def fail(self, reason: str) -> None:
        """Fail a run after it ended, as when the tree moved under it."""
        self.error = self.error or reason
        self.set_aside()

    def set_aside(self) -> None:
        """Rename a failed run's review, so that what it left never passes for a review."""
        if self.error and self.review_path.exists():
            failed = self.review_path.with_name(f"{self.key}-{self.name}-failed.md")
            self.review_path.rename(failed)
            self.review_path = failed

    def judge(self, returncode: int, stderr: str) -> None:
        """Set the run's error from what it left, when what it left is not a review."""
        if self.error:
            return
        if returncode != 0:
            self.error = f"exited {returncode}: {stderr.strip()[-400:]}"
        elif not self.text.strip():
            self.error = "the reviewer printed no review"
        elif not self.read_the_diff:
            self.error = f"{NO_DIFF} ({self.target.diff})"

    def task(self, stage: str, state: str) -> dict:
        """The run's Yard task, in the state given, but `open` for `active` while the reviewer's
        session is not known: an active task with no assignee is the work of the agent that wrote
        it, so the author's own tokens would count toward it."""
        head = f"{self.label} {self.model}, effort {self.effort}"
        where = f"{self.target.short} against {self.target.base}"
        detail = {
            "active": f"{head}, reviewing {where}.",
            "done": f"{head}, reviewed {where}; {self.ident_noun} {self.ident}; "
                    f"tokens: {self.tokens}. Review: {self.review_path.name}",
            "open": f"{head}, on {where} failed: {path_free(self.error, self.out)}"
                    + (f"; tokens: {self.tokens}" if self.tokens else ""),
        }[state]
        task = {
            "id": self.task_id, "kind": "task", "stage": stage, "type": "review",
            "title": f"{self.label} review of {self.target.short}",
            "state": state if self.ident or state != "active" else "open", "detail": detail,
        }
        if self.ident:
            # Assigned to the reviewer's session once it is known, so that the run's tokens
            # count toward the task's stage.
            task["assignee"] = {"host": self.host, "session": self.ident}
        return task

    def usage(self) -> dict | None:
        """The run's requests as `loft yard usage` reads them, recorded by its task, each with an
        event id of its own and the run's end as its time, so that recording them again counts
        them once; with the run's start and end, which make its turn. Nothing while the run made
        no request or its session is unknown."""
        if not (self.requests and self.ident):
            return None
        at = {"at": self.ended} if self.ended else {}
        requests = [{"eventId": f"{self.task_id}-{r['model']}", **r, **at} for r in self.requests]
        span = {key: value for key, value in (("started", self.started), ("ended", self.ended))
                if value}
        return {"host": self.host, "session": self.ident, "task": self.task_id, **span,
                "requests": requests}


class ClaudeRun(Run):
    name, label, model, host = "claude", "Claude /code-review", CLAUDE_MODEL, "claude-code"
    ident_noun, raw_suffix = "session", "jsonl"

    def __init__(self, *args, **kwargs) -> None:
        super().__init__(*args, **kwargs)
        self.ident = str(uuid.uuid4())

    def prompt(self, text: str) -> str:
        target = self.target
        return f"/code-review {self.effort} the commits {target.range}. {text}"

    def command(self, prompt: str, rule: bool = True) -> list[str]:
        # The stream shows each command the reviewer ran, and so whether it read the diff.
        # Without the rule, the session keeps its permissions but is not told them, as the probe
        # needs it: a model told which commands it may run declines to try another.
        told = ["--append-system-prompt", read_only_rule()] if rule else []
        return [
            "claude", "-p", "--session-id", self.ident, prompt,
            "--model", self.model, "--effort", self.effort,
            "--output-format", "stream-json", "--verbose",
            "--strict-mcp-config", "--permission-mode", "dontAsk",
            "--tools", ",".join(CLAUDE_TOOLS), "--setting-sources", "project",
            "--settings", str(SETTINGS), *told,
        ]

    def stdin(self, prompt: str) -> str:
        # The prompt is an argument; the session must not wait on a terminal.
        return ""

    def read(self, stdout: str) -> None:
        self.events = json_lines(stdout)
        result = next((e for e in reversed(self.events) if e.get("type") == "result"), None)
        if result is None:
            self.error = "Claude printed no result"
            return
        self.text = result.get("result") or ""
        # The top-level usage of a print-mode result can read zero; each model's own counts,
        # subagents included, are in modelUsage, which a failed result gives too.
        self.read_usage(result.get("modelUsage") or {})
        if result.get("is_error") or result.get("subtype") != "success":
            self.error = f"Claude ended with {result.get('subtype')}: {self.text[:400]}"
            return
        # The diff counts as read where it was shown, or saved to a file the reviewer then read.
        read_files = {call.get("file_path") for call in succeeded_calls(self.events, "Read")}
        self.read_the_diff = any(
            self.target.is_diff(command) or self.target.saved_to(command) in read_files
            for command in (call.get("command", "") for call in succeeded_calls(self.events, "Bash"))
        )
        self.review_path.write_text(self.text)

    def read_usage(self, models: dict) -> None:
        """Keep each model's counts, as requests and in words."""

        def total(key: str) -> int:
            return sum(usage.get(key, 0) for usage in models.values())

        # A model with no count of its own adds nothing, and would empty the document.
        self.requests = [{"model": model, "tokens": tokens} for model, usage in models.items()
                         if (tokens := counts(usage, CLAUDE_COUNTS))]
        if not models:
            self.tokens = "none reported per model, so none are counted"
            return
        self.tokens = (
            f"input {total('inputTokens')}, cache read {total('cacheReadInputTokens')}, "
            f"cache write {total('cacheCreationInputTokens')}, output {total('outputTokens')}; "
            f"models that ran: {', '.join(models) or 'unknown'}"
        )


def succeeded_calls(events: list[dict], tool: str) -> list[dict]:
    """The inputs of a Claude stream's calls of `tool`, its subagents' included, whose result was
    no error."""
    calls, succeeded = {}, set()
    for event in events:
        content = (event.get("message") or {}).get("content")
        for block in content if isinstance(content, list) else []:
            if block.get("type") == "tool_use" and block.get("name") == tool:
                calls[block.get("id")] = block.get("input") or {}
            elif block.get("type") == "tool_result" and not block.get("is_error"):
                succeeded.add(block.get("tool_use_id"))
    return [given for id_, given in calls.items() if id_ in succeeded]


class CodexRun(Run):
    name, label, model, host = "codex", "Codex", CODEX_MODEL, "codex"
    ident_noun, raw_suffix = "thread", "jsonl"

    def command(self, prompt: str) -> list[str]:
        return [
            "codex", "exec", "--json", "--ignore-user-config",
            "--disable", "apps", "--disable", "browser_use", "--disable", "computer_use",
            "--sandbox", "read-only", "-C", str(ROOT), "-m", self.model,
            "-c", f'model_reasoning_effort="{self.effort}"',
            "-o", str(self.review_path), "-",
        ]

    def stdin(self, prompt: str) -> str:
        return prompt

    def identify(self, events: list[dict]) -> None:
        for event in events:
            if event.get("type") == "thread.started":
                self.ident = event.get("thread_id", "")

    def read(self, stdout: str) -> None:
        self.events = json_lines(stdout)
        self.identify(self.events)
        completed, errors = False, []
        for event in self.events:
            kind = event.get("type")
            if kind == "turn.completed":
                completed = True
                usage = event.get("usage") or {}
                self.tokens = codex_tokens(usage)
                tokens = codex_counts(usage)
                self.requests = [{"model": self.model, "tokens": tokens}] if tokens else []
            elif kind == "turn.failed":
                self.error = (event.get("error") or {}).get("message", "the turn failed")
            elif kind == "error":
                # A stream that reconnects reports an error and goes on; only a turn that never
                # completes makes it the run's failure.
                errors.append(event.get("message", "Codex reported an error"))
        if not completed and not self.error:
            self.error = errors[-1] if errors else "Codex completed no turn"
        self.read_the_diff = any(
            self.target.is_diff(item.get("command", "")) and item.get("exit_code") == 0
            for item in codex_commands(self.events)
        )
        if self.review_path.exists():
            self.text = self.review_path.read_text()


def codex_tokens(usage: dict) -> str:
    return (
        f"input {usage.get('input_tokens', 0)}, cached {usage.get('cached_input_tokens', 0)}, "
        f"output {usage.get('output_tokens', 0)}, reasoning "
        f"{usage.get('reasoning_output_tokens', 0)}"
    )


def codex_counts(usage: dict) -> dict:
    """Codex's counts as `loft yard usage` names them: Codex's input holds the cached tokens,
    which Loft counts apart, and Codex reports no cache write."""
    tokens = counts(usage, {"cacheRead": "cached_input_tokens", "output": "output_tokens"})
    total, cached = usage.get("input_tokens"), tokens.get("cacheRead")
    # The fresh input is the total less the cached part. Without the cached count, or with one
    # above the total, it is unknown, so it is left out, unreported, rather than guessed.
    if isinstance(total, int) and cached is not None and total >= cached:
        tokens["input"] = total - cached
    return tokens


def codex_commands(events: list[dict]) -> list[dict]:
    """The shell commands a Codex stream completed, each with its command and exit code."""
    items = [event.get("item") or {} for event in events if event.get("type") == "item.completed"]
    return [item for item in items if item.get("type") == "command_execution"]


RUNS = {"claude": ClaudeRun, "codex": CodexRun}
