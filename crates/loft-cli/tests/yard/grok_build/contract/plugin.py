"""The Terminal UI plugin in the contract: installed, trusted, turned off and removed as the guide in
docs/yard.md says, in a home that also holds the Claude Code plugin, which the client loads too, and
the Agents Window's."""

import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import termios
import time
import tomllib

WORKSPACE = Path(__file__).resolve().parents[6]
GUIDE = WORKSPACE / "docs/yard.md"
NAME = "loft-grok-build-tui"
HOOK = "yard hook --provider grok-build"
TIMEOUT = 60


def files(root):
    """Each file under `root` with its bytes; a link counts as its target's path."""
    return {str(path.relative_to(root)): os.readlink(path) if path.is_symlink() else path.read_bytes()
            for path in sorted(root.rglob("*")) if path.is_symlink() or path.is_file()}


def session_of(hook):
    """The session `hook` names, in this client's words or in the Agents Window's."""
    return hook.get("sessionId", hook.get("session_id"))


def event_of(hook):
    """The event `hook` names, in either client's words."""
    return hook.get("hookEventName", hook.get("hook_event_name"))


def recorder(path, loft, records):
    """A `loft` that runs `loft` and keeps what each hook was given and answered."""
    path.write_text(f"""#!/bin/sh
case "$1 $2" in "yard hook" | "yard claude") ;; *) exec "{loft}" "$@" ;; esac
kept=$(mktemp -d "{records}/XXXXXX") && cat > "$kept/input"
"{loft}" "$@" < "$kept/input" > "$kept/output" 2> "$kept/error"
status=$?
echo "$*" > "$kept/command"
echo $status > "$kept/status"
cat "$kept/output"
exit $status
""")
    path.chmod(0o755)


class Plugin:
    """The plugin in one scratch home, through the client `client` run in `env`, and the folder
    `directory` it is looked at in."""

    def __init__(self, client, env, home, grok_home, directory):
        self.client, self.env, self.home, self.grok_home = client, env, home, grok_home
        self.directory = directory
        self.records = home / "records"
        self.config = grok_home / "config.toml"
        self.source = home / "checkout/plugins/grok-build-tui/loft"
        shutil.copytree(WORKSPACE / "plugins/grok-build-tui/loft", self.source)
        # The other two plugins a person may have, each where its own client keeps it.
        claude = home / ".claude/plugins/cache/ask-loft/loft/1"
        shutil.copytree(WORKSPACE / "plugins/claude/loft", claude)
        installed = {"loft@ask-loft": [{"scope": "user", "installPath": str(claude), "version": "1"}]}
        (home / ".claude/plugins/installed_plugins.json").write_text(
            json.dumps({"version": 2, "plugins": installed}))
        (home / ".claude/settings.json").write_text(
            json.dumps({"enabledPlugins": {"loft@ask-loft": True}}))
        shutil.copytree(WORKSPACE / "plugins/grok-build/loft",
                        home / ".cursor/plugins/local/loft-grok-build")
        # Its hooks lie in a file this client knows of too.
        subprocess.run([sys.executable, WORKSPACE / "plugins/grok-build/user-hooks.py", "install"],
                       env=dict(env, HOME=str(home)), check=True, capture_output=True,
                       timeout=TIMEOUT)
        self.others = self.kept()

    def kept(self):
        """What belongs to the other two clients; this one keeps a marker of its own in `.cursor`."""
        hooks = {"hooks.json": (self.home / ".cursor/hooks.json").read_bytes()}
        return [files(self.home / name) for name in (".claude", ".cursor/plugins")] + [hooks]

    def grok(self, *args, directory=None, fails=False):
        ran = subprocess.run([*self.client, *args], cwd=directory or self.home, env=self.env,
                             capture_output=True, text=True, timeout=TIMEOUT, check=False)
        assert (ran.returncode != 0) == fails, (args, ran)
        return ran.stdout

    def loaded(self):
        """The plugins the client enables, whose hooks and `yard` skills it loads."""
        seen = json.loads(self.grok("inspect", "--json", directory=self.directory))
        enabled = {plugin["name"] for plugin in seen["plugins"] if plugin["enabled"]}
        # An interactive session runs a plugin's hooks only in a folder the person trusts.
        waits = {hook.get("waitsForFolderTrust", False) for hook in seen["hooks"]}
        assert waits <= {not seen["projectTrusted"]}, seen
        hooks = sorted(hook["source"]["plugin_name"] for hook in seen["hooks"])
        skills = sorted(skill["source"]["plugin_name"] for skill in seen["skills"]
                        if skill["name"] == "yard")
        assert hooks == skills == sorted(enabled), seen
        assert all("grok-build/loft" not in plugin["path"] and ".cursor" not in plugin["path"]
                   for plugin in seen["plugins"]), seen["plugins"]
        return enabled

    def install(self):
        """Installed only once trusted, as a copy, beside the Claude Code plugin the client loads."""
        assert self.loaded() == {"loft"}
        self.grok("plugin", "install", str(self.source), fails=True)
        assert json.loads(self.grok("plugin", "list", "--json")) == []
        self.grok("plugin", "install", str(self.source), "--trust")
        [listed] = json.loads(self.grok("plugin", "list", "--json"))
        copy = Path(listed["path"])
        assert (listed["name"], copy.parent) == (NAME, self.grok_home / "installed-plugins"), listed
        assert files(copy) == files(self.source) and not copy.is_symlink()
        assert self.loaded() == {"loft", NAME}

    def leave_out_claude(self):
        """The guide's two edits that keep the client from the Claude Code plugin, each made to the
        section the installation left, with all it held kept."""
        installed = self.config.read_text()
        before = tomllib.loads(installed)
        assert before["plugins"].keys() == {"enabled"} and "model" in before, installed
        added, longer = re.findall(r"^  (disabled = .*)$", GUIDE.read_text(), re.MULTILINE)
        held = tomllib.loads(longer)["disabled"][:-1]
        # A section or a list beside the one there costs the person the whole file.
        for text in (f"{installed}\n[plugins]\n{added}\n",
                     installed.replace("[plugins]\n", f"[plugins]\n{longer}\n{added}\n")):
            self.check_unreadable(text)
        # Where there is no list its line is added; one that is there takes one more name.
        for listed, line in (([], added), (held, longer)):
            now = dict(before["plugins"], disabled=[*listed, "loft"])
            text = installed.replace("[plugins]\n", f"[plugins]\n{line}\n")
            assert tomllib.loads(text) == dict(before, plugins=now), text
            self.config.write_text(text)
            assert self.loaded() == {NAME}, line

    def check_unreadable(self, text):
        """That `text` as the client's configuration, with a section or a key twice, costs the person
        the whole file."""
        self.config.write_text(text)
        said = subprocess.run([*self.client, "inspect"], cwd=self.directory, env=self.env,
                              capture_output=True, text=True, timeout=TIMEOUT, check=False)
        assert "cannot be read or parsed" in said.stderr and "duplicate key" in said.stderr, said

    def check_desktop_hooks(self, alone):
        """That this client leaves the Agents Window's hooks alone, unless the person turned on the
        entries of that file, and again once the guide's two lines leave the file out, as a section
        of their own or in the one there. `alone` runs a session and gives what its hooks ran."""
        text = self.config.read_text()
        [left_out] = re.findall(r"^  (\[compat\.cursor\]\n  hooks = false)$", GUIDE.read_text(),
                                re.MULTILINE)
        turned_on = f"{text}\n[features]\ncursor_hook_entries = true\n"
        once = alone()
        assert once.count((HOOK, "session_start")) == 1 and (HOOK, "sessionStart") not in once, once
        self.config.write_text(turned_on)
        both = alone()
        assert (HOOK, "sessionStart") in both and set(once) < set(both), both
        section, line = left_out.split("\n  ")
        held = f"{turned_on}\n{section}\nskills = true\nhooks = true\n"
        self.check_unreadable(f"{held}\n{left_out}\n")
        for text_of in (f"{turned_on}\n{left_out}\n", held.replace("hooks = true", line)):
            self.config.write_text(text_of)
            assert alone() == once, text_of
        self.config.write_text(text)

    def turn_off(self):
        self.grok("plugin", "disable", NAME)
        assert self.loaded() == set()

    def turn_on(self):
        self.grok("plugin", "enable", NAME)
        assert self.loaded() == {NAME}

    def remove(self):
        """Uninstalled, with the person's other settings and the other clients' files as they were."""
        self.grok("plugin", "uninstall", NAME, "--confirm")
        assert json.loads(self.grok("plugin", "list", "--json")) == []
        left = [path.name for path in (self.grok_home / "installed-plugins").iterdir()]
        assert not [name for name in left if not name.startswith("registry")], left
        assert self.loaded() == set()
        text = self.config.read_text()
        left = tomllib.loads(text)
        assert left["plugins"]["disabled"][:2] == ["another-plugin", "loft"], text
        assert left["model"].keys() == {"fixture"}, text
        changed = [path for before, after in zip(self.others, self.kept())
                   for path in before.keys() | after.keys() if before.get(path) != after.get(path)]
        assert not changed, changed

    def ran(self, session=None):
        """Each hook the client ran, of `session` alone where one is named: its command, object and
        answer."""
        kept = []
        for each in self.records.iterdir():
            if not (each / "status").exists():
                continue
            hook = json.loads((each / "input").read_text())
            said = [(each / name).read_text().strip() for name in ("status", "output", "error")]
            if session in (None, session_of(hook)):
                kept.append(((each / "command").read_text().strip(), hook, said))
        return kept

    def check_folder_trust(self):
        """In a folder not yet trusted an interactive session runs no hook until the person says so."""
        trusted = self.grok_home / "trusted_folders.toml"
        before = {session_of(hook) for _, hook, _ in self.ran()}

        def new():
            return [(command, hook["hookEventName"]) for command, hook, _ in self.ran()
                    if session_of(hook) not in before]

        with Screen([*self.client, "-m", "fixture"], self.env, self.directory) as screen:
            screen.until(lambda: "Do you trust" in screen.text)
            # Return would take the answer the client offers first, which is to trust it.
            screen.types("hi", 3)
            assert not new() and not trusted.exists(), (new(), screen.text[-2000:])
            screen.types("y", 0)
            screen.until(trusted.exists)
            screen.types("hi\r", 1)
            screen.until(new)
        assert new().count((HOOK, "session_start")) == 1, new()
        assert str(self.directory) in trusted.read_text()


class Screen:
    """An interactive run of the client, on a terminal of its own."""

    def __init__(self, args, env, directory):
        self.text = ""
        self.child, self.terminal = pty.fork()
        if self.child == 0:
            os.chdir(directory)
            os.execve(args[0], args, env)
        # A terminal of no size is drawn nothing.
        fcntl.ioctl(self.terminal, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))

    def __enter__(self):
        return self

    def __exit__(self, *_error):
        os.killpg(self.child, signal.SIGTERM)
        self.reads(1)
        try:
            os.killpg(self.child, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
        os.close(self.terminal)
        os.waitpid(self.child, 0)

    def reads(self, seconds):
        """Takes what the client draws for `seconds`, and answers what it asks its terminal."""
        until = time.monotonic() + seconds
        while (left := until - time.monotonic()) > 0:
            if not select.select([self.terminal], [], [], min(left, 0.2))[0]:
                continue
            try:
                drawn = os.read(self.terminal, 65536)
            except OSError:
                return
            if not drawn:
                return
            self.text += drawn.decode(errors="replace")
            for asked, answer in ((b"\x1b[6n", b"\x1b[1;1R"), (b"\x1b[c", b"\x1b[?62c")):
                if asked in drawn:
                    os.write(self.terminal, answer)

    def types(self, keys, seconds):
        for key in keys:
            os.write(self.terminal, key.encode())
            self.reads(0.3)
        self.reads(seconds)

    def until(self, seen):
        end = time.monotonic() + TIMEOUT
        while not seen():
            assert time.monotonic() < end, self.text[-2000:]
            self.reads(0.5)
