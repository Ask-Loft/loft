"""The two reviewers review.py runs: how each is started, and what its run left.

A run counts as a review only when its reviewer read the round's diff: the exact
`git diff <base>...<head>` the prompt names, run with success. Anything less, from a refused
command to output the runner cannot read, fails the run with its reason, and never raises.
"""

from __future__ import annotations

import json
import secrets
import subprocess
import uuid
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
        """Whether a shell command a reviewer ran reads this round's diff."""
        return "git diff" in command and self.range in command


class Run:
    """One reviewer's run on a target: its command, and what it left."""

    name = label = model = ident_noun = raw_suffix = ""

    def __init__(self, target: Target, out: Path, effort: str) -> None:
        self.target, self.effort = target, effort
        # Each invocation has its own files and its own Yard task, so no run overwrites another.
        self.key = f"{target.short}-{secrets.token_hex(3)}"
        self.review_path = out / f"{self.key}-{self.name}.md"
        self.raw_path = out / f"{self.key}-{self.name}.{self.raw_suffix}"
        self.text = self.ident = self.tokens = self.error = ""
        self.read_the_diff = False
        self.events: list[dict] = []

    def prompt(self, text: str) -> str:
        return text

    def command(self, prompt: str) -> list[str]:
        raise NotImplementedError

    def stdin(self, prompt: str) -> dict:
        raise NotImplementedError

    def read(self, stdout: str) -> None:
        raise NotImplementedError

    def execute(self, prompt: str) -> None:
        """Run the reviewer to its end and keep what it left; a failure is kept, never raised."""
        try:
            done = subprocess.run(
                self.command(prompt), cwd=ROOT, capture_output=True, text=True,
                **self.stdin(prompt),
            )
            self.raw_path.write_text(done.stdout)
            self.read(done.stdout)
            self.judge(done.returncode, done.stderr)
        except Exception as error:  # A run's failure is its task's reason, not a traceback.
            self.error = self.error or f"{type(error).__name__}: {error}"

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
        """The run's Yard task, in the state given."""
        head = f"{self.label} {self.model}, effort {self.effort}"
        where = f"{self.target.short} against {self.target.base}"
        detail = {
            "active": f"{head}, reviewing {where}.",
            "done": f"{head}, reviewed {where}; {self.ident_noun} {self.ident}; "
                    f"tokens: {self.tokens}. Review: {self.review_path.name}",
            "open": f"{head}, on {where} failed: {self.error}",
        }[state]
        return {
            "id": f"review-{self.name}-{self.key}", "kind": "task", "stage": stage,
            "title": f"{self.label} review of {self.target.short}", "state": state,
            "detail": detail,
        }


class ClaudeRun(Run):
    name, label, model = "claude", "Claude /code-review", CLAUDE_MODEL
    ident_noun, raw_suffix = "session", "jsonl"

    def __init__(self, *args, **kwargs) -> None:
        super().__init__(*args, **kwargs)
        self.ident = str(uuid.uuid4())

    def prompt(self, text: str) -> str:
        target = self.target
        return f"/code-review {self.effort} {target.branch} against {target.base}. {text}"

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

    def stdin(self, prompt: str) -> dict:
        # The prompt is an argument; the session must not wait on a terminal.
        return {"stdin": subprocess.DEVNULL}

    def read(self, stdout: str) -> None:
        self.events = json_lines(stdout)
        result = next((e for e in reversed(self.events) if e.get("type") == "result"), None)
        if result is None:
            self.error = "Claude printed no result"
            return
        self.text = result.get("result") or ""
        if result.get("is_error") or result.get("subtype") != "success":
            self.error = f"Claude ended with {result.get('subtype')}: {self.text[:400]}"
            return
        self.read_the_diff = any(self.target.is_diff(c) for c in succeeded_commands(self.events))
        # The top-level usage of a print-mode result can read zero; each model's own counts,
        # subagents included, are in modelUsage.
        models = result.get("modelUsage") or {}

        def total(key: str) -> int:
            return sum(usage.get(key, 0) for usage in models.values())

        self.tokens = (
            f"input {total('inputTokens')}, cache read {total('cacheReadInputTokens')}, "
            f"cache write {total('cacheCreationInputTokens')}, output {total('outputTokens')}; "
            f"models that ran: {', '.join(models) or 'unknown'}"
        )
        self.review_path.write_text(self.text)


def succeeded_commands(events: list[dict]) -> list[str]:
    """The Bash commands of a Claude stream, its subagents' included, whose result was no error."""
    calls, succeeded = {}, set()
    for event in events:
        content = (event.get("message") or {}).get("content")
        for block in content if isinstance(content, list) else []:
            if block.get("type") == "tool_use" and block.get("name") == "Bash":
                calls[block.get("id")] = (block.get("input") or {}).get("command", "")
            elif block.get("type") == "tool_result" and not block.get("is_error"):
                succeeded.add(block.get("tool_use_id"))
    return [command for id_, command in calls.items() if id_ in succeeded]


class CodexRun(Run):
    name, label, model = "codex", "Codex", CODEX_MODEL
    ident_noun, raw_suffix = "thread", "jsonl"

    def command(self, prompt: str) -> list[str]:
        return [
            "codex", "exec", "--json", "--ignore-user-config",
            "--disable", "apps", "--disable", "browser_use", "--disable", "computer_use",
            "--sandbox", "read-only", "-C", str(ROOT), "-m", self.model,
            "-c", f'model_reasoning_effort="{self.effort}"',
            "-o", str(self.review_path), "-",
        ]

    def stdin(self, prompt: str) -> dict:
        return {"input": prompt}

    def read(self, stdout: str) -> None:
        self.events = json_lines(stdout)
        completed, errors = False, []
        for event in self.events:
            kind = event.get("type")
            if kind == "thread.started":
                self.ident = event.get("thread_id", "")
            elif kind == "turn.completed":
                completed = True
                self.tokens = codex_tokens(event.get("usage") or {})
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


def codex_commands(events: list[dict]) -> list[dict]:
    """The shell commands a Codex stream completed, each with its command and exit code."""
    items = [event.get("item") or {} for event in events if event.get("type") == "item.completed"]
    return [item for item in items if item.get("type") == "command_execution"]


RUNS = {"claude": ClaudeRun, "codex": CodexRun}
