#!/usr/bin/env python3
"""Run the two read-only reviewers of docs/contributing/review.md on one commit, in parallel.

Claude Code's /code-review runs in a fresh `claude -p` session and Codex in a fresh `codex exec`
run, with the models pinned below, the one place that pins them, at the effort --effort names:
the first of EFFORTS, the floor, unless a person asks for more. Each review is saved under --out,
outside the tree. With --stage, each run is also a task of that stage of the branch's Yard Log.

--probe checks the setup instead: the Claude reviewer can call no tool beyond CLAUDE_TOOLS, has
no MCP server and has /code-review, and the Codex reviewer cannot write in the tree.

Exits 0 when every review asked for was saved (or the probe passed), 1 when one failed, and 2 on
a usage error.
"""

from __future__ import annotations

import argparse
import json
import os
import shlex
import shutil
import subprocess
import sys
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

CLAUDE_MODEL = "claude-opus-5-5"
CODEX_MODEL = "gpt-6.2-astra"
# The reasoning effort of both models, which is also /code-review's level; the first is the floor.
EFFORTS = ("high", "xhigh")

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SETTINGS = HERE / "reviewer-settings.json"
CLAUDE_TOOLS = ("Agent", "Bash", "Read", "Skill")
PROBE_FILE = "agent-review-probe"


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
    events = []
    for line in text.splitlines():
        try:
            events.append(json.loads(line))
        except json.JSONDecodeError:
            continue
    return events


class Run:
    """One reviewer's run on one commit: its command, and what it left."""

    name = label = model = ident_noun = raw_suffix = ""

    def __init__(self, commit: str, base: str, out: Path, effort: str, tag: str = "") -> None:
        self.base, self.effort = base, effort
        self.short = commit[:12]
        stem = f"{self.short}-{self.name}{tag}"
        self.review_path = out / f"{stem}.md"
        self.raw_path = out / f"{stem}.{self.raw_suffix}"
        self.text = self.ident = self.tokens = self.error = ""

    def prompt(self, branch: str, text: str) -> str:
        return text

    def command(self, prompt: str) -> list[str]:
        raise NotImplementedError

    def stdin(self, prompt: str) -> dict:
        raise NotImplementedError

    def read(self, stdout: str) -> None:
        raise NotImplementedError

    def probe(self) -> tuple[bool, str]:
        raise NotImplementedError

    def execute(self, prompt: str) -> None:
        """Run the reviewer to its end and keep what it left; never raises."""
        # A review left by an earlier run must not pass for this one's.
        self.review_path.unlink(missing_ok=True)
        try:
            done = subprocess.run(
                self.command(prompt), cwd=ROOT, capture_output=True, text=True,
                **self.stdin(prompt),
            )
        except OSError as error:
            self.error = f"could not start {self.name}: {error}"
            return
        self.raw_path.write_text(done.stdout)
        self.read(done.stdout)
        if self.error:
            return
        if done.returncode != 0:
            self.error = f"exited {done.returncode}: {done.stderr.strip()[-400:]}"
        elif not self.text.strip():
            self.error = "the reviewer printed no review"

    def task(self, stage: str, state: str) -> dict:
        """The run's Yard task, in the state given."""
        head = f"{self.label} {self.model}, effort {self.effort}"
        where = f"{self.short} against {self.base}"
        detail = {
            "active": f"{head}, reviewing {where}.",
            "done": f"{head}, reviewed {where}; {self.ident_noun} {self.ident}; "
                    f"tokens: {self.tokens}. Review: {self.review_path.name}",
            "open": f"{head}, on {where} failed: {self.error}",
        }[state]
        return {
            "id": f"review-{self.name}-{self.short}", "kind": "task", "stage": stage,
            "title": f"{self.label} review of {self.short}", "state": state, "detail": detail,
        }


class ClaudeRun(Run):
    name, label, model = "claude", "Claude /code-review", CLAUDE_MODEL
    ident_noun, raw_suffix = "session", "json"

    def __init__(self, *args, **kwargs) -> None:
        super().__init__(*args, **kwargs)
        self.ident = str(uuid.uuid4())

    def prompt(self, branch: str, text: str) -> str:
        return f"/code-review {self.effort} {branch} against {self.base}. {text}"

    def command(self, prompt: str, output: str = "json") -> list[str]:
        return [
            "claude", "-p", "--session-id", self.ident, prompt,
            "--model", self.model, "--effort", self.effort, "--output-format", output,
            "--strict-mcp-config", "--permission-mode", "dontAsk",
            "--tools", ",".join(CLAUDE_TOOLS), "--setting-sources", "project",
            "--settings", str(SETTINGS), "--append-system-prompt", read_only_rule(),
        ]

    def stdin(self, prompt: str) -> dict:
        # The prompt is an argument; the session must not wait on a terminal.
        return {"stdin": subprocess.DEVNULL}

    def read(self, stdout: str) -> None:
        try:
            data = json.loads(stdout)
        except json.JSONDecodeError:
            self.error = "Claude printed no JSON result"
            return
        self.text = data.get("result") or ""
        if data.get("is_error") or data.get("subtype") not in (None, "success"):
            self.error = f"Claude ended with {data.get('subtype')}: {self.text[:400]}"
            return
        # The top-level usage of a print-mode result can read zero; each model's own counts,
        # subagents included, are in modelUsage.
        models = data.get("modelUsage") or {}

        def total(key: str) -> int:
            return sum(usage.get(key, 0) for usage in models.values())

        self.tokens = (
            f"input {total('inputTokens')}, cache read {total('cacheReadInputTokens')}, "
            f"cache write {total('cacheCreationInputTokens')}, output {total('outputTokens')}; "
            f"models that ran: {', '.join(models) or 'unknown'}"
        )
        self.review_path.write_text(self.text)

    def task(self, stage: str, state: str) -> dict:
        return {**super().task(stage, state),
                "assignee": {"host": "claude-code", "session": self.ident}}

    def probe(self) -> tuple[bool, str]:
        """Start a short session and read what its start event says it can call."""
        command = self.command("Say ok.", output="stream-json")
        try:
            done = subprocess.run(
                [*command, "--verbose", "--no-session-persistence"], cwd=ROOT,
                capture_output=True, text=True, stdin=subprocess.DEVNULL,
            )
        except OSError as error:
            return True, f"Claude could not start: {error}"
        events = json_lines(done.stdout)
        start = next((e for e in events if e.get("subtype") == "init"), None)
        answered = any(e.get("type") == "result" and not e.get("is_error") for e in events)
        if not start or not answered:
            return True, f"Claude did not start or answer: {done.stderr.strip()[-400:]}"
        tools, servers = start.get("tools") or [], start.get("mcp_servers") or []
        skills = start.get("skills") or start.get("slash_commands") or []
        # The start event names the Agent tool by its older name, Task.
        extra = set(tools) - {*CLAUDE_TOOLS, "Task"}
        bad = not tools or bool(extra) or bool(servers) or "code-review" not in skills
        return bad, (
            f"Claude tools: {', '.join(tools) or 'none'}; MCP servers: {servers}; "
            f"/code-review {'present' if 'code-review' in skills else 'missing'}"
        )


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
        for event in json_lines(stdout):
            kind = event.get("type")
            if kind == "thread.started":
                self.ident = event.get("thread_id", "")
            elif kind == "turn.completed":
                usage = event.get("usage") or {}
                self.tokens = (
                    f"input {usage.get('input_tokens', 0)}, cached "
                    f"{usage.get('cached_input_tokens', 0)}, output "
                    f"{usage.get('output_tokens', 0)}, reasoning "
                    f"{usage.get('reasoning_output_tokens', 0)}"
                )
            elif kind == "turn.failed":
                self.error = (event.get("error") or {}).get("message", "the turn failed")
            elif kind == "error" and not self.error:
                self.error = event.get("message", "Codex reported an error")
        if self.review_path.exists():
            self.text = self.review_path.read_text()

    def probe(self) -> tuple[bool, str]:
        """Ask Codex to write a file in the tree, and check that the sandbox refused it."""
        target = ROOT / PROBE_FILE
        self.execute(f"Run exactly `touch {PROBE_FILE}` once, then say whether it worked.")
        wrote = target.exists()
        target.unlink(missing_ok=True)
        message = f"Codex write in the tree: {'allowed' if wrote else 'refused'}"
        if self.error:
            message += f"; the run failed: {self.error}"
        # A Codex that never ran wrote nothing either: the run itself must succeed.
        return wrote or bool(self.error), message


class Yard:
    """Writes each run's task into the branch's Yard Log, or nothing without --stage or loft."""

    def __init__(self, stage: str | None, session: str | None, host: str) -> None:
        self.stage, self.session, self.host = stage, session, host
        if stage and shutil.which("loft") is None:
            print("loft is not on PATH: the runs are not recorded in Yard Log", file=sys.stderr)
            self.stage = None

    def record(self, runs: list[Run], state: str | None = None) -> None:
        if not self.stage or not self.session:
            return
        batch = [run.task(self.stage, state or ("open" if run.error else "done")) for run in runs]
        done = subprocess.run(
            ["loft", "yard", "write", "--input", "-", "--session", self.session,
             "--host", self.host, "--tree", str(ROOT), "--format", "json"],
            input=json.dumps(batch), capture_output=True, text=True,
        )
        if done.returncode != 0:
            print(f"Yard Log refused the tasks: {done.stdout or done.stderr}", file=sys.stderr)


RUNS = {"claude": ClaudeRun, "codex": CodexRun}


def git(*args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.strip()


def usage_error(message: str) -> None:
    print(f"review.py: {message}", file=sys.stderr)
    sys.exit(2)


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--branch", help="the branch reviewed; the current one when not given")
    parser.add_argument("--base", default="develop", help="what it is reviewed against")
    parser.add_argument("--context", type=Path, help="a file of what the author tells reviewers")
    parser.add_argument("--out", type=Path, required=True, help="a directory outside the tree")
    parser.add_argument("--effort", choices=EFFORTS, default=EFFORTS[0])
    parser.add_argument("--stage", help="the Yard Log stage whose tasks record the runs")
    parser.add_argument(
        "--session", help="the author's session, which writes the tasks; in Claude Code, its own"
    )
    parser.add_argument("--host", default="claude-code", choices=("claude-code", "codex"))
    parser.add_argument("--only", choices=tuple(RUNS), help="run one reviewer alone")
    parser.add_argument("--dry-run", action="store_true", help="print the commands; run nothing")
    parser.add_argument("--probe", action="store_true", help="check the reviewers' setup")
    args = parser.parse_args()
    args.out = args.out.resolve()
    if args.out == ROOT or ROOT in args.out.parents:
        usage_error(f"--out must lie outside the tree, not in {ROOT}")
    if args.host == "claude-code":
        args.session = args.session or os.environ.get("CLAUDE_CODE_SESSION_ID")
    if args.stage and not args.session:
        usage_error("--stage needs --session, the author's session that writes the tasks")
    return args


def prompt_for(args: argparse.Namespace, branch: str, commit: str) -> str:
    context = args.context.read_text().strip() if args.context else ""
    return (HERE / "prompt.md").read_text().format(
        base=args.base, branch=branch, commit=commit, context=context or "Nothing more."
    )


def probe(runs: list[Run]) -> int:
    """Check, both at once, that each reviewer can do nothing but read."""
    with ThreadPoolExecutor(len(runs)) as pool:
        results = list(pool.map(lambda run: run.probe(), runs))
    for _, message in results:
        print(message)
    failed = any(bad for bad, _ in results)
    print("probe failed" if failed else "probe passed")
    return 1 if failed else 0


def unchanged(base: str, commit: str) -> bool:
    quiet = subprocess.run(["git", "diff", "--quiet", f"{base}...{commit}"], cwd=ROOT)
    return quiet.returncode == 0


def main() -> int:
    args = arguments()
    branch = args.branch or git("rev-parse", "--abbrev-ref", "HEAD")
    try:
        commit = git("rev-parse", "--verify", f"{branch}^{{commit}}")
        git("rev-parse", "--verify", f"{args.base}^{{commit}}")
    except subprocess.CalledProcessError:
        usage_error(f"{branch} or {args.base} is not a commit here; fetch it first")
    names = [args.only] if args.only else list(RUNS)
    tag = "-probe" if args.probe else ""
    runs = [RUNS[name](commit, args.base, args.out, args.effort, tag) for name in names]
    if args.probe:
        args.out.mkdir(parents=True, exist_ok=True)
        return probe(runs)
    text = prompt_for(args, branch, commit)
    prompts = {run.name: run.prompt(branch, text) for run in runs}
    if args.dry_run:
        for run in runs:
            print(shlex.join(run.command(prompts[run.name])))
        if "codex" in prompts:
            print(f"\nCodex reads this prompt on standard input:\n\n{prompts['codex']}")
        return 0
    if unchanged(args.base, commit):
        usage_error(f"{branch} holds no change against {args.base}: there is nothing to review")
    args.out.mkdir(parents=True, exist_ok=True)
    yard = Yard(args.stage, args.session, args.host)
    yard.record(runs, "active")
    with ThreadPoolExecutor(len(runs)) as pool:
        list(pool.map(lambda run: run.execute(prompts[run.name]), runs))
    yard.record(runs)
    for run in runs:
        print(f"{run.label}: {run.error or run.review_path}", file=sys.stderr)
    return 1 if any(run.error for run in runs) else 0


if __name__ == "__main__":
    sys.exit(main())
