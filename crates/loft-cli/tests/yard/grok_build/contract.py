"""On-demand contract of Grok Build's real Terminal UI; every model answer is a loopback fixture.

The fixture plays the agent the guide in docs/yard.md speaks to: it runs the guide's first command
in the client's shell, reads the JSON that comes back, and runs the second only where the tree uses
Loft. One more session tries a commit the guards refuse, then a command they let through. The client
runs in a sandbox that reaches the fixture's port and no other address, writes only
in the test's own directories and reads nothing of the person's home but the client itself.
"""

import json
import os
from pathlib import Path
import pwd
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

GUIDE = Path(__file__).resolve().parents[5] / "docs/yard.md"
HOST = "grok-build-tui"
SHELLS = ("bash", "shell", "run_terminal_cmd", "run_shell_command")
TIMEOUT = 60
# What the session whose first command a guard refuses runs, one after the other.
TRIED = ("git commit -m both", "git status --short")
EVENTS = ("SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PostToolUseFailure",
          "Stop", "SessionEnd")


def documented():
    """The guide's two commands: what asks whether the tree uses Loft, and the read."""
    blocks = re.findall(r"```sh\n(.*?)```", GUIDE.read_text(), re.DOTALL)
    asks, reads = [block for block in blocks if "GROK_SESSION_ID" in block]
    assert "loft yard protocol " in asks and "loft yard read " in reads, (asks, reads)
    return asks, reads


def result_of(message):
    """The JSON document of `loft` that a tool's result holds, or None."""
    text = message["content"]
    if not isinstance(text, str):
        text = "".join(part.get("text", "") for part in text)
    try:
        decoded = json.loads(text)
        text = decoded if isinstance(decoded, str) else text
    except ValueError:
        pass
    for start in (match.start() for match in re.finditer(r"\{", text)):
        try:
            document, _ = json.JSONDecoder().raw_decode(text[start:])
        except ValueError:
            continue
        if isinstance(document, dict) and "schema" in document:
            return document
    return None


class Model(BaseHTTPRequestHandler):
    """The agent's model: each session is told apart by the word its prompt holds."""

    scripts = ()
    sessions = {}

    def log_message(self, *_args):
        pass

    def answer(self, body, kind):
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self.answer(b'{"object":"list","data":[{"id":"fixture","object":"model"}]}', "application/json")

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        call = self.next_call(request)
        delta, finish = {"role": "assistant", "content": "done"}, "stop"
        if call:
            delta, finish = {"role": "assistant", "tool_calls": [call]}, "tool_calls"
        chunks = [{"id": "fixture", "object": "chat.completion.chunk", "created": 0,
                   "model": "fixture", "choices": [{"index": 0, "delta": part, "finish_reason": end}]}
                  for part, end in ((delta, None), ({}, finish))]
        lines = [json.dumps(chunk) for chunk in chunks] + ["[DONE]"]
        self.answer("".join(f"data: {line}\n\n" for line in lines).encode(), "text/event-stream")

    def next_call(self, request):
        """The shell call the agent makes next, or None where it is done."""
        names = [tool.get("function", {}).get("name", "") for tool in request.get("tools", [])]
        shell = next((name for name in names if name.lower() in SHELLS), None)
        text = json.dumps(request.get("messages", []))
        session = next((kept for word, kept in Model.sessions.items() if word in text), None)
        if shell is None or session is None:
            return None
        results = [m for m in request["messages"] if m.get("role") == "tool"]
        if "tried" in session:
            session["tried"] = [json.dumps(result["content"]) for result in results]
            return shell_call(shell, len(results), TRIED[len(results)]) if len(results) < 2 else None
        if not results:
            session["told"] = "Yard Log of" in text or "Yard caller" in text
        session["results"] = [result_of(result) for result in results]
        asked = session["results"][:1]
        uses = [d["workingTree"]["usesLoft"] for d in asked if d and d["outcome"] == "reported"]
        if len(results) > 1 or (results and uses != [True]):
            return None
        return shell_call(shell, len(results), f"sh {Model.scripts[len(results)]}")


def shell_call(shell, number, command):
    """The model's call of the tool `shell`, its `number`th."""
    arguments = json.dumps({"command": command, "description": "Follow the Yard guide"})
    return {"index": 0, "type": "function", "id": f"call_{number}",
            "function": {"name": shell, "arguments": arguments}}


def sandbox(home, work, grok_home, grok, port):
    """The profile the client runs under; the last rule that matches decides."""
    person = Path(pwd.getpwuid(os.getuid()).pw_dir).resolve()
    ours = " ".join(f'(subpath "{path}")' for path in (home, work, grok_home))
    return "\n".join([
        "(version 1)", "(allow default)",
        "(deny network-outbound)",
        f'(allow network-outbound (remote ip "localhost:{port}"))',
        f'(allow network-outbound (remote unix-socket (subpath "{grok_home}")))',
        f'(deny file-read-data (subpath "{person}"))',
        f'(allow file-read* {ours} (literal "{grok}"))',
        "(deny file-write*)",
        f'(allow file-write* {ours} (literal "/dev/null") (literal "/dev/tty"))',
    ])


def script(path, text):
    path.write_text(text)
    return path


def prepare(loft, home, grok_home, port):
    """The client's home: its model, its hooks, and the guide's commands as scripts."""
    bin_dir, records = home / "bin", home / "records"
    for made in (grok_home / "hooks", bin_dir, records, home / "tmp"):
        made.mkdir(parents=True)
    shutil.copy(loft, bin_dir / "loft")
    path = f'export PATH="{bin_dir}:/usr/bin:/bin"\n'
    Model.scripts = [script(home / name, path + line)
                     for name, line in zip(("asks.sh", "reads.sh"), documented())]
    # The hook command as a person installs it, with what it was given and answered kept.
    hook = script(home / "hook.sh", path + f"""
kept=$(mktemp -d "{records}/XXXXXX") && cat > "$kept/input"
loft yard hook --provider grok-build < "$kept/input" > "$kept/output" 2> "$kept/error"
echo $? > "$kept/status"
cat "$kept/output"
""")
    run_hook = [{"hooks": [{"type": "command", "command": f"/bin/sh {hook}"}]}]
    script(grok_home / "hooks/yard.json", json.dumps({"hooks": dict.fromkeys(EVENTS, run_hook)}))
    script(grok_home / "config.toml", f'[model.fixture]\nmodel = "fixture"\n'
           f'base_url = "http://127.0.0.1:{port}/v1"\nenv_key = "FIXTURE_KEY"\n')
    env = {key: value for key, value in os.environ.items() if key.startswith("GIT_")}
    env.update(HOME=str(home), GROK_HOME=str(grok_home), XDG_CONFIG_HOME=str(home / ".config"),
               TMPDIR=str(home / "tmp"), PATH=f"{bin_dir}:/usr/bin:/bin:/usr/sbin:/sbin",
               TERM="xterm-256color", LANG="en_US.UTF-8", FIXTURE_KEY="none",
               LOFT_TELEMETRY="off", LOFT_UPDATE_CHECK="off")
    return env


def finish(process):
    """What `process` printed, once it and everything it started has ended."""
    try:
        return process.communicate(timeout=TIMEOUT)
    finally:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()


def start(client, env, word, session, directory):
    commands = [*(f"sh {path}" for path in Model.scripts), *TRIED]
    allowed = [arg for command in commands for arg in ("--allow", f"Bash({command})")]
    args = [*client, "--no-memory", "--no-subagents", "--disable-web-search", "-m", "fixture",
            "--max-turns", "4", *allowed, "--session-id", session, "-p", word]
    return subprocess.Popen(args, cwd=directory, env=env, stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                            start_new_session=True)


def ran(records, session, event):
    """What the client gave its hook for `event` of `session` and was answered, in no order."""
    kept = [(json.loads((each / "input").read_text()),
             [(each / name).read_text().strip() for name in ("status", "output", "error")])
            for each in records.iterdir()]
    return [(hook, said) for hook, said in kept
            if hook.get("sessionId") == session and hook["hookEventName"] == event]


def check_hook(records, session, directory):
    """That the client ran the start hook once for `session`, on the object the tests hold it to."""
    kept = ran(records, session, "session_start")
    assert len(kept) == 1, (session, kept)
    [(hook, said)] = kept
    expected = {"hookEventName": "session_start", "hook_event_name": "SessionStart",
                "sessionId": session, "session_id": session, "source": "new",
                "cwd": str(directory), "workspaceRoot": str(directory)}
    assert {name: hook.get(name) for name in expected} == expected, hook
    # Its other fields, which the provider passes over: none is one only the Agents Window sends.
    assert hook.keys() - expected.keys() == {"timestamp", "permissionMode", "permission_mode"}, hook
    assert said == ["0", "{}", ""], said


def check_denial(records, home, work, session):
    """That the guards' refusal kept the commit from running and reached the agent with its reason."""
    before = {hook["toolUseId"]: (hook, said) for hook, said in ran(records, session, "pre_tool_use")}
    (denied, refusal), (_, passed) = [before[call] for call in sorted(before)]
    for alias, field in (("tool_name", "toolName"), ("tool_input", "toolInput"),
                         ("tool_use_id", "toolUseId")):
        assert denied[alias] == denied[field], denied
    assert denied["toolName"] == "run_terminal_command", denied
    assert denied["toolInput"]["command"] == TRIED[0], denied
    status, reply, error = refusal
    reply = json.loads(reply)
    assert (status, error, reply["decision"], len(reply)) == ("0", "", "deny", 2), refusal
    assert "spec-and-code-in-one-commit" in reply["reason"], reply
    assert passed == ["0", "{}", ""], passed
    told, went_on = Model.sessions["deniedfixture"]["tried"]
    assert "spec-and-code-in-one-commit" in told and "spec-and-code" not in went_on, (told, went_on)
    # The client tells of no call it denied after it, and the commit was never made.
    after = [hook["toolUseId"] for event in ("post_tool_use", "post_tool_use_failure")
             for hook, _ in ran(records, session, event)]
    assert after == sorted(before)[1:], after
    assert git(work, "rev-list", "--count", "HEAD") == Model.sessions["deniedfixture"]["commits"]
    state = json.loads((home / ".yard" / HOST / session / "state.json").read_text())
    told = [(event["kind"], event.get("call"), event.get("failed")) for event in state["events"]]
    first, second = sorted(before)
    assert told == [
        ("turn.start", None, None),
        ("tool.start", first, None), ("guard", None, None), ("tool.end", first, True),
        ("tool.start", second, None), ("tool.end", second, False),
        # What the staged file under spec/ comes to once a call has run.
        ("spec.state", None, None), ("turn.end", None, None)], told


def git(tree, *args):
    return subprocess.run(["git", *args], cwd=tree, check=True, capture_output=True, text=True,
                          timeout=TIMEOUT).stdout.strip()


def run(loft, work, home, grok, expected):
    # The client keeps sockets in its home, whose path macOS holds to 103 bytes.
    with tempfile.TemporaryDirectory(prefix="grok-", dir="/private/tmp") as grok_home:
        contract(loft, work, home, Path(grok_home), grok, expected)


def contract(loft, work, home, grok_home, grok, expected):
    found = shutil.which(grok)
    assert found, f"No Terminal UI at {grok}: name one in LOFT_GROK_CONTRACT_BINARY"
    grok = Path(found).resolve()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Model)
    env = prepare(loft, home, grok_home, server.server_port)
    client = ["/usr/bin/sandbox-exec", "-p", sandbox(home, work, grok_home, grok, server.server_port),
              str(grok)]
    version = subprocess.run([*client, "--version"], env=env, capture_output=True, text=True,
                             check=True, timeout=TIMEOUT).stdout
    assert expected in version.split(), f"Review the Terminal UI contract pin: {version}"
    plain = home / "plain"
    subprocess.run(["git", "init", "--quiet", plain], env=env, check=True, timeout=TIMEOUT)
    trees = {"alphafixture": work, "bravofixture": work, "plainfixture": plain,
             "deniedfixture": work}
    ids = {word: str(uuid.uuid4()) for word in trees}
    Model.sessions = {word: {} for word in trees}
    Model.sessions["deniedfixture"] = {"tried": [], "commits": git(work, "rev-list", "--count", "HEAD")}
    stage = json.dumps([{"id": "own", "kind": "stage", "title": "Own", "status": "active"}])
    subprocess.run([home / "bin/loft", "yard", "write", "--host", HOST, "--session",
                    ids["alphafixture"], "--base", "main", "--input", "-"], cwd=work, env=env,
                   input=stage, text=True, check=True, capture_output=True, timeout=TIMEOUT)
    # A stopped page server stays stopped, so that no session leaves one running.
    subprocess.run([home / "bin/loft", "yard", "stop"], cwd=work, env=env, check=True,
                   capture_output=True, timeout=TIMEOUT)
    for path in ("spec/contract.yaml", "src/contract.rs"):
        (work / path).parent.mkdir(exist_ok=True)
        script(work / path, "")
        git(work, "add", path)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    running = {}
    try:
        for word, tree in trees.items():
            running[word] = start(client, env, word, ids[word], tree)
        said = {word: finish(process) for word, process in running.items()}
    finally:
        for process in running.values():
            if process.poll() is None:
                finish(process)
        server.shutdown()
    failed = {word: said[word] for word, process in running.items() if process.returncode}
    assert not failed, failed

    for word, tree in trees.items():
        check_hook(home / "records", ids[word], tree)
        if word != "deniedfixture":
            assert Model.sessions[word].get("told") is False, (word, Model.sessions[word], said[word])
    check_denial(home / "records", home, work, ids["deniedfixture"])
    results = {word: session.get("results") for word, session in Model.sessions.items()}
    stages = [results[word][1]["context"]["stage"] for word in ("alphafixture", "bravofixture")]
    assert [stage and stage["id"] for stage in stages] == ["own", None], results
    # They ran side by side, all but one in one directory, and each read as itself or not at all.
    [readers] = json.loads((home / ".yard/last-read.json").read_text()).values()
    assert readers == {f"{HOST}~{ids[word]}": 1 for word in ("alphafixture", "bravofixture")}, readers
    [asked] = results["plainfixture"]
    assert asked["workingTree"] == {"usesLoft": False}, asked
    assert not (plain / ".yard").exists() and not (plain / ".git/yard").exists()
    mentioned = [path for path in (home / ".yard").rglob("*")
                 if path.is_file() and ids["plainfixture"] in path.read_text(errors="replace")]
    assert not mentioned, mentioned
    print(f"Terminal UI {expected}: four sessions started through the hook; two read as their own"
          " callers, the one in a plain repository did not read and one was denied a commit.")


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve(),
        sys.argv[4], sys.argv[5])
