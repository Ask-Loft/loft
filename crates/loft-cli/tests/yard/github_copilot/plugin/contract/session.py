"""One session of a real local Copilot client with the committed plugin; every model answer is a
loopback fixture.

It reads its plan as JSON on standard input and prints what it saw as JSON: each request the model was
sent, each run of `loft` by a hook, the plugins the client lists and the versions it ran. It judges none
of that: the tests do. The client's home is the test's own, no account is signed in, and on macOS the
client runs in a sandbox that reaches the loopback interface alone and none of the person's settings.
"""

import json
import os
from pathlib import Path
import plistlib
import pwd
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parents[6]
TIMEOUT = 60
# How long the runs of the hooks are waited for, and how long none may come before they are taken.
PATIENCE = 10
QUIET = 1.5
# What a marketplace takes from a checkout: Copilot's listing and Claude Code's, each with its plugin.
OFFERED = (".github/plugin", ".claude-plugin", "plugins/github-copilot/loft", "plugins/claude/loft")
# The person's own folders and files, from their home, that a client or git would read.
PERSONAL = (".copilot", ".claude", ".agents", ".yard", ".gitconfig", ".config/gh", ".config/git")


class Model(BaseHTTPRequestHandler):
    """A model that makes each of `calls`, a tool's name with its input, one after the other, and then is
    done. Each of its answers says the tokens its request took as `usage` gives them, where it does."""

    calls = ()
    usage = None
    requests = []

    def log_message(self, *_args):
        pass

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        tools = {tool["function"]["name"] for tool in request.get("tools", [])}
        message = {"role": "assistant", "content": "done"}
        finish = "stop"
        # What the client asks beside the conversation, such as for a title, offers no shell.
        if "bash" in tools:
            Model.requests.append(request["messages"])
            done = sum(each["role"] == "tool" for each in request["messages"])
            if done < len(Model.calls):
                name, given = Model.calls[done]
                if name == "bash":
                    given = {"command": filled(given["command"], request["messages"]),
                             "description": "Follow the script"}
                call = {"name": name, "arguments": json.dumps(given)}
                message = {"role": "assistant", "content": None, "tool_calls": [
                    {"id": f"call_{done}", "type": "function", "function": call}]}
                finish = "tool_calls"
        stream = request.get("stream", False)
        answer = chunks(message, finish) if stream else whole(message, finish)
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream" if stream else "application/json")
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)


def filled(command, messages):
    """`command` as an agent gives it that was told `messages`: its session is the one the briefing
    names, and its submission the one its own write gave."""
    contents = [message["content"] or "" for message in messages]
    parts = [[{"text": each}] if isinstance(each, str) else each for each in contents]
    told = "\n".join(part.get("text", "") for each in parts for part in each)
    for place, said in (("{SESSION}", r"Yard caller: .* --session=([\w-]+)\."),
                        ("{KEY}", r'"submission":"([\w-]+)"')):
        if place in command:
            command = command.replace(place, re.search(said, told).group(1))
    return command


def completion(kind, choice):
    usage = {"usage": Model.usage} if Model.usage else {}
    return json.dumps({"id": "fixture", "object": kind, "created": 1, "model": "fixture",
                       "choices": [{"index": 0, **choice}], **usage})


def chunks(message, finish):
    """`message` as a stream gives it: each of its calls names its place."""
    calls = [{"index": at, **call} for at, call in enumerate(message.get("tool_calls", []))]
    delta = {**message, "tool_calls": calls} if calls else message
    chunk = completion("chat.completion.chunk", {"delta": delta, "finish_reason": finish})
    return f"data: {chunk}\n\ndata: [DONE]\n\n".encode()


def whole(message, finish):
    return completion("chat.completion", {"message": message, "finish_reason": finish}).encode()


def recorder(path, loft, records):
    """A `loft` that runs `loft` and keeps what each hook was given and answered."""
    path.write_text(f"""#!/bin/sh
case "$1 $2" in "yard hook" | "yard claude") ;; *) exec "{loft}" "$@" ;; esac
kept=$(mktemp -d "{records}/XXXXXX") && cat > "$kept/input"
"{loft}" "$@" < "$kept/input" > "$kept/output" 2> "$kept/error"
status=$?
echo "$*" > "$kept/command"
cat "$kept/output"
echo $status > "$kept/ended" && mv "$kept/ended" "$kept/status"
exit $status
""")
    path.chmod(0o755)


def recorded(records):
    """Each run of a hook, taken once all of them ended, a session's end among them, and `QUIET` seconds
    brought no other. The end's hook can begin after the client is gone, so a session without one, as with
    the plugin off, is given `PATIENCE` seconds to show it."""
    until = time.monotonic() + PATIENCE
    known, since = set(), time.monotonic()
    while True:
        runs, now = set(records.iterdir()), time.monotonic()
        if runs != known:
            known, since = runs, now
        running = [run for run in runs if not (run / "status").exists()]
        seen = [] if running else [record(run) for run in runs]
        due = all(run["hook"]["hook_event_name"] != "SessionEnd" for run in seen)
        if now > until or not (running or due or now - since < QUIET):
            assert not running, "a hook still runs"
            return seen
        time.sleep(0.1)


def record(run):
    """What the recorder kept of the hook that ended in `run`."""
    return {"command": (run / "command").read_text().strip(),
            "status": int((run / "status").read_text()),
            "error": (run / "error").read_text(),
            "hook": json.loads((run / "input").read_text()),
            "reply": json.loads((run / "output").read_text() or "null")}


def sandboxed(program, held):
    """`program` in a sandbox on macOS: no network but the loopback interface, and nothing of what
    the person keeps in `held`."""
    if sys.platform != "darwin":
        return [program]
    denied = " ".join(f'(subpath "{path}")' for path in held)
    profile = "\n".join([
        "(version 1)", "(allow default)",
        "(deny network-outbound)",
        '(allow network-outbound (remote ip "localhost:*"))',
        f'(allow network-outbound (remote unix-socket (subpath "{Path.home().resolve()}")))',
        f"(deny file-read-data {denied})",
    ])
    return ["/usr/bin/sandbox-exec", "-p", profile, program]


class Code:
    """Visual Studio Code, whose SDK runs the runtime bundled beside it."""

    runtime = ""

    def __init__(self, path, _cli):
        self.resources = path / "Contents/Resources/app"
        [self.sdk] = (self.resources / "node_modules.asar.unpacked/@microsoft").glob("copilot-sdk-*")

    def versions(self):
        return {name: json.loads((folder / file).read_text())["version"] for name, folder, file in
                (("application", self.resources, "product.json"),
                 ("runtime", self.sdk, "package.json"))}


class Desktop:
    """The SDK in the GitHub Copilot app, which starts the CLI it is given and declares the version it is
    made for. The app itself has no part in it."""

    def __init__(self, path, cli):
        self.contents, self.runtime = path / "Contents", cli
        self.sdk = self.contents / "Resources"

    def versions(self):
        about = plistlib.loads((self.contents / "Info.plist").read_bytes())
        declared = (self.sdk / "copilot-sdk/cliVersion.d.ts").read_text()
        [runtime] = re.findall(r'^export declare const COPILOT_CLI_VERSION = "([^"]+)";$', declared, re.M)
        return {"application": about["CFBundleShortVersionString"], "runtime": runtime}


APPLICATIONS = {"code": Code, "desktop": Desktop}


class Client:
    """The Copilot CLI, which installs the plugin, or an application whose SDK runs a session in the same
    home."""

    def __init__(self, plan, env, work):
        person = Path(pwd.getpwuid(os.getuid()).pw_dir).resolve()
        self.held = [person / name for name in PERSONAL]
        self.env, self.work = env, work
        self.cli = sandboxed(plan["binary"], self.held)
        self.prompt, self.calls = plan["prompt"], plan["calls"]
        self.application = None
        if named := plan.get("application"):
            self.application = APPLICATIONS[named["kind"]](Path(named["path"]), plan["binary"])
        self.started = []

    def run(self, command, **more):
        """What `command` printed, once it ended well."""
        env = dict(self.env, **more)
        process = subprocess.Popen(command, cwd=self.work, env=env, text=True,
                                   stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                   stderr=subprocess.PIPE, start_new_session=True)
        self.started.append(process)
        printed, error = process.communicate(timeout=TIMEOUT)
        assert process.returncode == 0, (command[-6:], process.returncode, printed, error)
        return printed

    def close(self):
        """Ends whatever the runs left: a hook of a session's end can outlive the client."""
        for process in self.started:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
            process.wait()

    def plugin(self, *args):
        return self.run([*self.cli, "plugin", *args])

    def versions(self):
        found = {"cli": self.run([*self.cli, "--version"])}
        return {**found, **self.application.versions()} if self.application else found

    def session(self, address):
        """A new session of the client under test, run to its end in the project it trusts."""
        if self.application:
            node = shutil.which("node")
            assert node, "the contract of an application needs Node.js on the path"
            self.run([*sandboxed(node, self.held), str(HERE / "runtime.mjs")],
                     CONTRACT_SDK=str(self.application.sdk),
                     CONTRACT_RUNTIME=self.application.runtime, CONTRACT_MODEL=address,
                     CONTRACT_PROMPT=self.prompt, CONTRACT_CALLS=json.dumps(self.calls))
            return
        self.run([*self.cli, "--disable-client-telemetry", "--no-auto-update", "--trust-folder",
                  "--allow-all-tools", "-p", self.prompt],
                 COPILOT_MODEL="fixture", COPILOT_PROVIDER_TYPE="openai",
                 COPILOT_PROVIDER_WIRE_API="completions", COPILOT_PROVIDER_BASE_URL=address)


def environment(home, bin_dir):
    """What the client is given, and nothing else: no token and no setting of the person's."""
    git = Path(shutil.which("git")).parent
    env = {key: value for key, value in os.environ.items() if key.startswith("GIT_")}
    for role in ("AUTHOR", "COMMITTER"):
        env.update({f"GIT_{role}_NAME": "Reader", f"GIT_{role}_EMAIL": "reader@example.com"})
    temporary = home / "tmp"
    temporary.mkdir()
    env.update(HOME=str(home), CFFIXED_USER_HOME=str(home), COPILOT_HOME=str(home / ".copilot"),
               COPILOT_CACHE_HOME=str(home / "cache"), TMPDIR=str(temporary),
               PATH=f"{bin_dir}:{git}:/usr/bin:/bin:/usr/sbin:/sbin", LANG="en_US.UTF-8",
               COPILOT_DISABLE_TELEMETRY="1", LOFT_TELEMETRY="off", LOFT_UPDATE_CHECK="off")
    return env


def observed(plan, client):
    """What the session `plan` asks for shows, beside a checkout to take the plugin from."""
    versions = client.versions()
    # A session that fails says first which clients it ran.
    print(versions, file=sys.stderr)
    for part in OFFERED:
        shutil.copytree(WORKSPACE / part, Path(plan["checkout"]) / part)
    if plan["installed"]:
        client.plugin("marketplace", "add", plan["checkout"])
        client.plugin("install", "loft@ask-loft")
    listed = []
    for command in plan["then"]:
        client.plugin(*command.split())
        listed.append(json.loads(client.plugin("list", "--json")))
    for name, settings in plan["settings"].items():
        file = client.work / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(json.dumps(settings))
    Model.calls, Model.usage = client.calls, plan["usage"]
    server = ThreadingHTTPServer(("127.0.0.1", 0), Model)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    client.session(f"http://127.0.0.1:{server.server_port}/v1")
    server.shutdown()
    return {"versions": versions, "listed": listed, "requests": Model.requests}


def main():
    plan = json.load(sys.stdin)
    work, home = Path(plan["work"]).resolve(), Path(plan["home"]).resolve()
    bin_dir, records = home / "bin", home / "records"
    for made in (bin_dir, records):
        made.mkdir(parents=True)
    # Run by its path: beside it in the build's folder lies the simulated git.
    if plan["loft"]:
        recorder(bin_dir / "loft", plan["loft"], records)
    env = environment(home, bin_dir)
    assert bool(plan["loft"]) == bool(shutil.which("loft", path=env["PATH"])), "another loft is there"
    client = Client(plan, env, work)
    try:
        seen = observed(plan, client)
        json.dump(dict(seen, hooks=recorded(records) if plan["loft"] else []), sys.stdout)
    finally:
        client.close()


if __name__ == "__main__":
    main()
