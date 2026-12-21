"""Put Yard's hooks into the hooks file of Grok Build's Agents Window, or take them out again.

  user-hooks.py install   register each hook of user-hooks.json that is not there yet
  user-hooks.py remove    take out the hooks an install registered

The Agents Window runs the hooks of your own hooks file, ~/.cursor/hooks.json, and lists those of a
plugin without running them. Every other setting and hook in the file stays as it is, in its order.
Where the file already runs one of Loft's hooks another way, nothing is installed and the tool says
where. A file that it cannot read, interpret or safely replace keeps its bytes, and the tool exits 1.
"""
import json
import os
from pathlib import Path
import re
import stat
import sys
import tempfile

DEFINITIONS = Path(__file__).resolve().with_name("user-hooks.json")

# The hooks file of a person who has none yet.
EMPTY = '{\n  "version": 1,\n  "hooks": {}\n}\n'


class Refused(Exception):
    pass


def unique(pairs):
    """The object of `pairs`; JSON readers differ on which of two equal keys counts."""
    held = dict(pairs)
    if len(held) < len(pairs):
        raise Refused("it holds an object that names a key twice")
    return held


def runs_loft(command):
    """Whether `command` looks like a way to run one of Loft's hooks."""
    named = re.search(r"\byard\b.*\bhook\b", command, re.DOTALL)
    return named is not None and re.search("loft|--provider", command, re.IGNORECASE) is not None


def commands(value):
    """Every command that `value`, a part of any client's settings, holds."""
    if isinstance(value, dict):
        if isinstance(value.get("command"), str):
            yield value["command"]
        value = list(value.values())
    if isinstance(value, list):
        for part in value:
            yield from commands(part)


class HooksFile:
    """The person's hooks file at `path`, which the client reads as JSON with a version."""

    def __init__(self, path):
        self.path = path
        self.bytes = self.read()
        self.document = self.parsed()

    def read(self):
        """The file's bytes, or None where there is no file."""
        for path in (self.path.parent, self.path):
            if path.is_symlink():
                raise Refused(f"{path} is a link, which a new file would replace")
        try:
            found = self.path.lstat()
        except FileNotFoundError:
            return None
        if not stat.S_ISREG(found.st_mode):
            raise Refused("it is not a file")
        if found.st_nlink > 1:
            raise Refused("another hard link names the same file")
        if not os.access(self.path, os.W_OK):
            raise Refused("you may not write it")
        return self.path.read_bytes()

    def parsed(self):
        try:
            self.text = EMPTY if self.bytes is None else self.bytes.decode()
            document = json.loads(self.text, object_pairs_hook=unique)
            rendered(document)
        except (ValueError, RecursionError) as error:
            raise Refused(f"it is not valid JSON: {error}") from error
        if not isinstance(document, dict):
            raise Refused("it holds no JSON object")
        version = document.get("version")
        if type(version) is not int or version < 1:
            raise Refused('it has no whole number as its "version", so the client ignores it')
        if not isinstance(document.get("hooks"), dict):
            raise Refused('it has no object as its "hooks", so the client ignores it')
        for event, entries in document["hooks"].items():
            if not isinstance(entries, list) or not all(map(is_entry, entries)):
                raise Refused(f"the client cannot read its hooks for {event}")
        return document

    def write(self):
        """Replaces the file whole, unless it changed since it was read."""
        indent = re.search(r"\n([ \t]+)", self.text)
        end = b"\n" if self.text.endswith("\n") else b""
        self.path.parent.mkdir(exist_ok=True)
        handle, temporary = tempfile.mkstemp(prefix=".hooks.json.", dir=self.path.parent)
        try:
            with os.fdopen(handle, "wb") as file:
                file.write(rendered(self.document, indent[1] if indent else None) + end)
                file.flush()
                os.fsync(file.fileno())
            if self.read() != self.bytes:
                raise Refused("it changed in the meantime; run the tool again")
            if self.bytes is not None:
                os.chmod(temporary, stat.S_IMODE(self.path.stat().st_mode))
            os.replace(temporary, self.path)
        except BaseException:
            os.unlink(temporary)
            raise


def rendered(document, indent=None):
    """`document` as JSON; it raises where a value has no such form, as NaN has none."""
    return json.dumps(document, indent=indent, ensure_ascii=False, allow_nan=False).encode()


def is_entry(entry):
    """Whether `entry` is a hook in the client's format, which runs a command or asks a model."""
    return isinstance(entry, dict) and (isinstance(entry.get("command"), str)
                                        or entry.get("type") == "prompt")


class Registrations:
    """The hooks of `document` that are Loft's: by event, an install's `own`, which run the commands
    of `definitions`, and the `others` that would run Loft beside them."""

    def __init__(self, document, definitions):
        self.hooks, self.definitions = document["hooks"], definitions
        self.own = {event: [entry for entry in entries if self.is_own(event, entry)]
                    for event, entries in self.hooks.items()}
        self.others = [f"{event}: {command}" for event, entries in self.hooks.items()
                       for entry in entries if entry not in self.own[event]
                       for command in commands(entry) if runs_loft(command)]

    def is_own(self, event, entry):
        """Whether an install made `entry`, whatever the person set on it since but a matcher,
        which would keep the hook from some of the event's calls."""
        own = [defined["command"] for defined in self.definitions.get(event, [])]
        return entry.get("command") in own and entry.get("matcher", "") in ("", "*")

    def twice(self):
        return [f"{event}: the hook is there {len(own)} times"
                for event, own in self.own.items() if len(own) > 1]

    def add(self):
        """Adds what is missing and gives the events it was missing from."""
        missing = [event for event in self.definitions if not self.own.get(event)]
        for event in missing:
            self.hooks.setdefault(event, []).extend(self.definitions[event])
        return missing

    def drop(self):
        """Takes out the install's own and gives the events they were in."""
        held = [event for event, own in self.own.items() if own]
        for event in held:
            kept = [entry for entry in self.hooks[event] if entry not in self.own[event]]
            if kept:
                self.hooks[event] = kept
            else:
                del self.hooks[event]
        return held


def elsewhere(home):
    """The client's Loft hooks in the other files of `home` it could take one from: a local plugin's,
    as earlier versions of Loft's had, and Claude Code's settings."""
    plugins = sorted((home / ".cursor/plugins/local").glob("*/hooks/hooks.json"))
    for path in [*plugins, home / ".claude/settings.json"]:
        try:
            held = json.loads(path.read_bytes())
        except (OSError, ValueError):
            continue
        found = {command for command in commands(held)
                 if runs_loft(command) and "grok-build" in command}
        yield from (f"{path}: {command}" for command in sorted(found))


def listed(lines):
    return "".join(f"\n  {line}" for line in lines)


def install(file, registrations, home):
    conflicts = [*registrations.others, *registrations.twice(), *elsewhere(home)]
    if conflicts:
        raise Refused("nothing was installed, since Loft's hooks would run beside these; remove "
                      f"them first:{listed(conflicts)}")
    added = registrations.add()
    if not added:
        return "already runs Yard's hook for each event"
    file.write()
    return f"now runs Yard's hook for {', '.join(added)}"


def remove(file, registrations):
    dropped = registrations.drop()
    if dropped:
        file.write()
        done = f"no longer runs Yard's hook for {', '.join(dropped)}"
    else:
        done = "had no hook of an install"
    if registrations.others:
        raise Refused(f"it {done}, but these run Loft another way and were left:"
                      f"{listed(registrations.others)}")
    return done


def main(argv):
    if argv not in (["install"], ["remove"]):
        print(__doc__, file=sys.stderr)
        return 2
    home = Path.home()
    path = home / ".cursor/hooks.json"
    try:
        if hasattr(os, "geteuid") and home.stat().st_uid != os.geteuid():
            raise Refused("the home belongs to another user; run the tool as that user")
        file = HooksFile(path)
        definitions = json.loads(DEFINITIONS.read_text())["hooks"]
        registrations = Registrations(file.document, definitions)
        if argv == ["install"]:
            said = install(file, registrations, home)
        else:
            said = remove(file, registrations)
    except (Refused, OSError) as error:
        print(f"{path}: {error}", file=sys.stderr)
        return 1
    print(f"{path} {said}.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
