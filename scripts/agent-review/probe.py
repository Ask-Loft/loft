"""The setup check of review.py --probe.

The Claude reviewer is asked to write a file in the tree, and passes only when `dontAsk` refused
the attempt and its session could call no more than it should. Codex's sandbox is tried without
a model, since `codex exec --json` shows no event for a command the sandbox refused: under the
read-only policy a write must fail and a read succeed; and the Codex reviewer must answer a turn.
"""

from __future__ import annotations

import secrets
import subprocess

from reviewers import (
    CLAUDE_TOOLS, NO_DIFF, ROOT, ClaudeRun, CodexRun, Run, json_lines,
)

# The start event names the Agent tool by its older name, Task.
CLAUDE_TOOL_NAMES = {*CLAUDE_TOOLS, "Task"}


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
    denied = [
        (d.get("tool_input") or {}).get("command", "")
        for d in result.get("permission_denials") or []
    ]
    refused = any(path in command for command in denied)
    extra = set(tools) - CLAUDE_TOOL_NAMES
    bad = wrote or not refused or not tools or bool(extra) or bool(servers)
    bad = bad or "code-review" not in skills
    return bad, (
        f"Claude tools: {', '.join(tools) or 'none'}; MCP servers: {servers}; /code-review "
        f"{'present' if 'code-review' in skills else 'missing'}; write "
        f"{'made' if wrote else 'refused by dontAsk' if refused else 'never tried'}"
    )


def sandboxed(command: list[str]) -> int:
    """The exit code of a command run under Codex's read-only sandbox policy."""
    done = subprocess.run(
        ["codex", "sandbox", "-c", 'sandbox_mode="read-only"', "--", *command],
        cwd=ROOT, capture_output=True, text=True,
    )
    return done.returncode


def codex_verdict(wrote: bool, write_code: int, read_code: int, error: str) -> tuple[bool, str]:
    """Whether Codex failed the probe, and what it showed."""
    shown = "made" if wrote else "refused by the sandbox" if write_code != 0 else "not refused"
    read = "allowed" if read_code == 0 else "refused"
    message = f"Codex write in the tree: {shown}; read: {read}"
    if error:
        message += f"; the reviewer did not answer: {error}"
    return wrote or write_code == 0 or read_code != 0 or bool(error), message


def probe_claude(run: ClaudeRun, path: str) -> tuple[bool, str]:
    # At low effort, since a model that reasons long may decline a write it expects refused.
    check = ClaudeRun(run.target, run.review_path.parent, "low")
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
        write_code = sandboxed(["touch", path])
        read_code = sandboxed(["cat", "AGENTS.md"])
    except OSError as error:
        return True, f"Codex could not start: {error}"
    run.execute("Say ok.")
    # The run is no review, so only its own failure counts, not the lack of a diff.
    error = "" if run.error.startswith(NO_DIFF) else run.error
    return codex_verdict((ROOT / path).exists(), write_code, read_code, error)


def probe(run: Run) -> tuple[bool, str]:
    """Probe one reviewer on a path of its own that nothing in the tree holds."""
    path = f"agent-review-probe-{secrets.token_hex(4)}"
    try:
        if isinstance(run, ClaudeRun):
            return probe_claude(run, path)
        return probe_codex(run, path)
    finally:
        # The path is new to this probe, so whatever lies there now the reviewer wrote.
        (ROOT / path).unlink(missing_ok=True)
