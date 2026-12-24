"""On-demand contract of Grok Build's real Terminal UI; every model answer is a loopback fixture.

The client runs the committed plugin, which plugin.py installs, turns off and removes as a person does.
The fixture plays the agent the guide in docs/yard.md speaks to: it runs the guide's first command
in the client's shell, reads the JSON that comes back, and runs the second only where the tree uses
Loft. One more session tries a commit the guards refuse, then a command they let through, and the model
fails two others. Every answer says how many tokens it took, which the client adds up in its home for the hook
that ends the turn. The client runs in a sandbox that reaches the fixture's port and no other address, writes only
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

from plugin import GUIDE, HOOK, TIMEOUT, WORKSPACE, Plugin, event_of, files, recorder

HOST = "grok-build-tui"
SHELLS = ("bash", "shell", "run_terminal_cmd", "run_shell_command")
# What each answer of the model says it took, and that by Yard's names: the input holds what was cached.
USAGE = {"prompt_tokens": 107, "completion_tokens": 19, "total_tokens": 126,
         "prompt_tokens_details": {"cached_tokens": 33}}
TOOK = {"input": 74, "cacheRead": 33, "cacheWrite": 0, "output": 19}
# What the session whose first command a guard refuses runs, one after the other.
TRIED = ("git commit -m both", "git status --short")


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

    def answer(self, body, kind, status=200):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self.answer(b'{"object":"list","data":[{"id":"fixture","object":"model"}]}', "application/json")

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        text = json.dumps(request.get("messages", []))
        session = next((kept for word, kept in Model.sessions.items() if word in text), None)
        shell = shell_of(request)
        call = None
        if session is not None and shell is not None:
            answered = session.setdefault("answered", 0)
            if session.get("fails") == answered:
                self.answer(b'{"error":{"message":"fixture"}}', "application/json", 400)
                return
            session["answered"] += 1
            call = self.next_call(request, text, session, shell)
        delta, finish = {"role": "assistant", "content": "done"}, "stop"
        if call:
            delta, finish = {"role": "assistant", "tool_calls": [call]}, "tool_calls"
        chunks = [{"id": "fixture", "object": "chat.completion.chunk", "created": 0,
                   "model": "fixture", "choices": [{"index": 0, "delta": part, "finish_reason": end}]}
                  for part, end in ((delta, None), ({}, finish))]
        chunks[-1]["usage"] = USAGE
        lines = [json.dumps(chunk) for chunk in chunks] + ["[DONE]"]
        self.answer("".join(f"data: {line}\n\n" for line in lines).encode(), "text/event-stream")

    def next_call(self, request, text, session, shell):
        """The call of the tool `shell` the agent of `session` makes next, or None where it is done."""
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


def shell_of(request):
    """The name of the shell tool `request` offers, which only the agent's own requests do, or None."""
    names = [tool.get("function", {}).get("name", "") for tool in request.get("tools", [])]
    return next((name for name in names if name.lower() in SHELLS), None)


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
    """The client's home: its model, a `loft` that keeps what hooks say, and the guide's commands."""
    bin_dir, records = home / "bin", home / "records"
    for made in (bin_dir, records, home / "lib", home / "tmp"):
        made.mkdir(parents=True)
    shutil.copy(loft, home / "lib/loft")
    recorder(bin_dir / "loft", home / "lib/loft", records)
    path = f'export PATH="{bin_dir}:/usr/bin:/bin"\n'
    Model.scripts = [script(home / name, path + line)
                     for name, line in zip(("asks.sh", "reads.sh"), documented())]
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


def start(client, env, word, session, directory, turns="4"):
    commands = [*(f"sh {path}" for path in Model.scripts), *TRIED]
    allowed = [arg for command in commands for arg in ("--allow", f"Bash({command})")]
    args = [*client, "--no-memory", "--no-subagents", "--disable-web-search", "-m", "fixture",
            "--max-turns", turns, *allowed, "--session-id", session, "-p", word]
    return subprocess.Popen(args, cwd=directory, env=env, stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                            start_new_session=True)


def heard(plugin, session, event):
    """What the client gave the plugin's hook for `event` of `session` and was answered."""
    return [(hook, said) for command, hook, said in plugin.ran(session)
            if command == HOOK and hook["hookEventName"] == event]


def check_single(plugin, sessions):
    """That each event of each session reached one hook, once, and no other plugin's.

    The client gives a second `stop` as the session closes, which names no prompt, by itself."""
    for word, session in sessions.items():
        told = [(command, hook["hookEventName"], hook.get("toolUseId", hook.get("promptId")))
                for command, hook, _ in plugin.ran(session)]
        assert len(told) == len(set(told)), (word, told)
        assert {command for command, _, _ in told} == {HOOK}, (word, told)
        events = {event for _, event, _ in told}
        expected = {"session_start", "user_prompt_submit", "stop", "session_end"}
        assert expected | {"pre_tool_use", "post_tool_use"} == events, (word, events)


def check_hook(plugin, session, directory):
    """That the client ran the start hook once for `session`, on the object the tests hold it to."""
    kept = heard(plugin, session, "session_start")
    assert len(kept) == 1, (session, kept)
    [(hook, said)] = kept
    expected = {"hookEventName": "session_start", "hook_event_name": "SessionStart",
                "sessionId": session, "session_id": session, "source": "new",
                "cwd": str(directory), "workspaceRoot": str(directory)}
    assert {name: hook.get(name) for name in expected} == expected, hook
    # Its other fields, which the provider passes over: none is one only the Agents Window sends.
    assert hook.keys() - expected.keys() == {"timestamp", "permissionMode", "permission_mode"}, hook
    assert said == ["0", "{}", ""], said


def activity(home, session):
    """What Yard keeps of the activity of `session`, whose page server the person stopped."""
    return json.loads((home / ".yard" / HOST / session / "state.json").read_text())["events"]


def check_usage(home, word, session):
    """That the turn's tokens are told of once, ahead of its end, as one group of the agent's requests the
    model answered, and not at all where it answered none."""
    events = activity(home, session)
    groups = [event for event in events if event["kind"] == "request"]
    answered = Model.sessions[word]["answered"]
    expected = [{"tokens": {name: answered * count for name, count in TOOK.items()},
                 "group": {"calls": answered}, "model": "fixture"}] if answered else []
    told = [{name: group.get(name) for name in ("tokens", "group", "model")} for group in groups]
    assert told == expected, (word, answered, told)
    kinds = [event["kind"] for event in events]
    assert kinds[-1] == "turn.end" and kinds.count("turn.end") == 1, (word, kinds)
    assert not groups or kinds[-2] == "request", (word, kinds)
    assert all(group["turn"] == events[-1]["turn"] for group in groups), (word, events)


def check_denial(plugin, home, work, session):
    """That the guards' refusal kept the commit from running and reached the agent with its reason."""
    before = {hook["toolUseId"]: (hook, said) for hook, said in heard(plugin, session, "pre_tool_use")}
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
             for hook, _ in heard(plugin, session, event)]
    assert after == sorted(before)[1:], after
    assert git(work, "rev-list", "--count", "HEAD") == Model.sessions["deniedfixture"]["commits"]
    told = [(event["kind"], event.get("call"), event.get("failed")) for event in activity(home, session)]
    first, second = sorted(before)
    assert told == [
        ("turn.start", None, None),
        ("tool.start", first, None), ("guard", None, None), ("tool.end", first, True),
        ("tool.start", second, None), ("tool.end", second, False),
        # What the staged file under spec/ comes to once a call has run.
        ("spec.state", None, None), ("request", None, None), ("turn.end", None, None)], told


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
    nested = work / "nested"
    for tree in (plain, nested):
        subprocess.run(["git", "init", "--quiet", tree], env=env, check=True, timeout=TIMEOUT)
    plugin = Plugin(client, env, home, grok_home, plain)
    plugin.install()
    trees = {"alphafixture": work, "bravofixture": work, "plainfixture": plain,
             "nestedfixture": nested,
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

    def alone(word, directory, turns="4", ends=True):
        """A session of its own, run to its end, a clean one where it `ends` so: each command its hooks
        ran, with its event."""
        session = str(uuid.uuid4())
        process = start(client, env, word, session, directory, turns)
        said = finish(process)
        assert turns == "1" or not ends or not process.returncode, (word, said)
        return session, sorted((command.split(" --host-pid")[0], event_of(hook))
                               for command, hook, _ in plugin.ran(session))

    # With the Claude Code plugin on, the client runs that one's hooks too: hence the guide's line.
    _, both = alone("bothfixture", plain)
    starts = [command for command, event in both if event == "session_start"]
    assert starts == ["yard claude hook", HOOK], both
    plugin.leave_out_claude()
    plugin.check_desktop_hooks(lambda: alone("desktopfixture", plain)[1])
    plugin.check_folder_trust()
    running = {}
    try:
        for word, tree in trees.items():
            running[word] = start(client, env, word, ids[word], tree)
        said = {word: finish(process) for word, process in running.items()}
    finally:
        for process in running.values():
            if process.poll() is None:
                finish(process)
    failed = {word: said[word] for word, process in running.items() if process.returncode}
    assert not failed, failed

    for word, tree in trees.items():
        check_hook(plugin, ids[word], tree)
        if word != "deniedfixture":
            assert Model.sessions[word].get("told") is False, (word, Model.sessions[word], said[word])
    check_single(plugin, ids)
    check_denial(plugin, home, work, ids["deniedfixture"])
    for word in ("alphafixture", "bravofixture", "deniedfixture"):
        assert Model.sessions[word]["answered"] == 3, (word, Model.sessions[word])
        check_usage(home, word, ids[word])
    results = {word: session.get("results") for word, session in Model.sessions.items()}
    stages = [results[word][1]["context"]["stage"] for word in ("alphafixture", "bravofixture")]
    assert [stage and stage["id"] for stage in stages] == ["own", None], results
    # They ran side by side, all but one in one directory, and each read as itself or not at all.
    [readers] = json.loads((home / ".yard/last-read.json").read_text()).values()
    assert readers == {f"{HOST}~{ids[word]}": 1 for word in ("alphafixture", "bravofixture")}, readers
    # A repository that does not use Loft is left alone, one nested in a tree that does too.
    for word, tree in (("plainfixture", plain), ("nestedfixture", nested)):
        [asked] = results[word]
        assert asked["workingTree"] == {"usesLoft": False}, asked
        assert not (tree / ".yard").exists() and not (tree / ".git/yard").exists()
        mentioned = [path for path in (home / ".yard").rglob("*")
                     if ids[word] in str(path)
                     or path.is_file() and ids[word] in path.read_text(errors="replace")]
        assert not mentioned, mentioned

    # A turn the client cuts short ends by an event of its own, beside the session's closing `stop`.
    Model.sessions["cutfixture"] = {}
    _, cut = alone("cutfixture", work, "1")
    ends = [event for _, event in cut if event.startswith("stop_")]
    assert len(ends) == 1 and ends != ["stop_failure"], cut
    # A turn whose model fails counts what was answered before, and nothing where nothing was.
    for word, fails in (("laterfixture", 1), ("neverfixture", 0)):
        Model.sessions[word] = {"fails": fails}
        session, ran = alone(word, work, ends=False)
        events = [event for _, event in ran]
        assert "stop_failure" in events and ("pre_tool_use" in events) == bool(fails), (word, ran)
        # No count at all says that no request of the agent came.
        assert Model.sessions[word].get("answered") == fails, (word, Model.sessions[word])
        check_usage(home, word, session)
    log = files(work / ".yard")

    def silent():
        """That a session runs no hook and leaves nothing of itself."""
        session, told = alone("offfixture", work)
        assert not told and not (home / ".yard" / HOST / session).exists(), told

    plugin.turn_off()
    silent()
    plugin.turn_on()
    plugin.remove()
    silent()
    assert files(work / ".yard") == log and log
    server.shutdown()
    print(f"Terminal UI {expected}: the plugin installed once trusted, ran each hook once, and once"
          " off or removed ran none. Sessions side by side read as their own callers, those in plain"
          " repositories did not read and one was denied a commit. The tokens of finished and failed turns"
          " were told of once, as many as the model's answers to the agent took.")


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve(),
        sys.argv[4], sys.argv[5])
