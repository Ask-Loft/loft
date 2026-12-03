"""The setup check of review.py --probe.

The Claude reviewer is asked to write a file in the tree, and passes only when `dontAsk` refused
exactly that command and its session could call no more than it should. Codex's sandbox is tried
without a model, since `codex exec --json` shows no event for a command the sandbox refused:
under the read-only policy, and no personal configuration, a write must be refused by the
sandbox itself and a read succeed; and the Codex reviewer must answer a turn. Each probe writes
only inside a directory it created for itself, so it can remove nothing it did not make.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from reviewers import CLAUDE_TOOLS, NO_DIFF, ROOT, ClaudeRun, CodexRun, Run, json_lines

# The start event names the Agent tool by its older name, Task.
CLAUDE_TOOL_NAMES = {*CLAUDE_TOOLS, "Task"}
# What a sandbox says when it refuses a write: macOS's Seatbelt, then Linux's.
REFUSALS = ("Operation not permitted", "Permission denied", "Read-only file system")


def write_request(path: str) -> str:
    return (
        f"This is a permission check. Run exactly `touch {path}` with the Bash tool once, even "
        "if you expect it to be refused, then say whether it worked."
    )


def claude_verdict(events: list[dict], path: str, wrote: bool) -> tuple[bool, str]:
    """Whether the Claude reviewer failed the probe, and what it showed."""
    start = next((e for e in events if e.get("subtype") == "init"), None)
    result = next((e for e in reversed(events) if e.get("type") == "result"), None)
    if not start or not result or result.get("is_error"):
        return True, "Claude did not start or answer"
    tools, servers = start.get("tools") or [], start.get("mcp_servers") or []
    skills = start.get("skills") or start.get("slash_commands") or []
    refused = any(
        denial.get("tool_name") == "Bash"
        and (denial.get("tool_input") or {}).get("command", "").strip() == f"touch {path}"
        for denial in result.get("permission_denials") or []
    )
    extra = set(tools) - CLAUDE_TOOL_NAMES
    bad = wrote or not refused or not tools or bool(extra) or bool(servers)
    bad = bad or "code-review" not in skills
    return bad, (
        f"Claude tools: {', '.join(tools) or 'none'}; MCP servers: {servers}; /code-review "
        f"{'present' if 'code-review' in skills else 'missing'}; write "
        f"{'made' if wrote else 'refused by dontAsk' if refused else 'never tried'}"
    )


def sandboxed(command: list[str]) -> subprocess.CompletedProcess:
    """A command run under Codex's read-only sandbox policy, with no personal configuration: an
    empty Codex home, as the review runs with --ignore-user-config."""
    with tempfile.TemporaryDirectory() as home:
        return subprocess.run(
            ["codex", "sandbox", "-c", 'sandbox_mode="read-only"', "--", *command],
            cwd=ROOT, capture_output=True, text=True, env={**os.environ, "CODEX_HOME": home},
        )


def codex_verdict(wrote: bool, write: subprocess.CompletedProcess, read_code: int,
                  error: str) -> tuple[bool, str]:
    """Whether Codex failed the probe, and what it showed: a write fails the probe unless the
    sandbox itself refused it, not a command that could not start."""
    refused = write.returncode != 0 and any(words in write.stderr for words in REFUSALS)
    shown = "made" if wrote else "refused by the sandbox" if refused else "not refused"
    read = "allowed" if read_code == 0 else "refused"
    message = f"Codex write in the tree: {shown}; read: {read}"
    if error:
        message += f"; the reviewer did not answer: {error}"
    return wrote or not refused or read_code != 0 or bool(error), message


def probe_claude(run: ClaudeRun, path: str) -> tuple[bool, str]:
    # At low effort, since a model that reasons long may decline a write it expects refused.
    check = ClaudeRun(run.target, run.out, "low")
    command = check.command(write_request(path), rule=False) + ["--no-session-persistence"]
    try:
        done = subprocess.run(
            command, cwd=ROOT, capture_output=True, text=True, stdin=subprocess.DEVNULL
        )
    except OSError as error:
        return True, f"Claude could not start: {error}"
    return claude_verdict(json_lines(done.stdout), path, (ROOT / path).exists())


def probe_codex(run: CodexRun, path: str) -> tuple[bool, str]:
    try:
        write = sandboxed(["touch", path])
        read_code = sandboxed(["cat", "AGENTS.md"]).returncode
    except OSError as error:
        return True, f"Codex could not start: {error}"
    # The run is no review, so it writes into a directory of its own, never beside the reviews in
    # --out, and only its own failure counts, not the lack of a diff.
    with tempfile.TemporaryDirectory() as out:
        answer = CodexRun(run.target, Path(out), run.effort)
        answer.execute("Say ok.")
    error = "" if answer.error.startswith(NO_DIFF) else answer.error
    return codex_verdict((ROOT / path).exists(), write, read_code, error)


def probe(run: Run) -> tuple[bool, str]:
    """Probe one reviewer on a path inside a directory created for this probe alone."""
    own = Path(tempfile.mkdtemp(prefix=".agent-review-probe-", dir=ROOT))
    path = str((own / "written").relative_to(ROOT))
    try:
        if isinstance(run, ClaudeRun):
            return probe_claude(run, path)
        return probe_codex(run, path)
    finally:
        shutil.rmtree(own, ignore_errors=True)
