"""Put Yard's hooks into the hooks file of Grok Build's Agents Window, or take them out again.

  user-hooks.py install   register each hook of user-hooks.json that is not there yet
  user-hooks.py remove    take out the hooks an install registered

The Agents Window runs the hooks of your own hooks file, ~/.cursor/hooks.json, and lists those of a
plugin without running them. Only Loft's entries are written or cut out: every other byte of the file
stays, and so does the empty list of an event whose last hook goes. Where this client already runs one
of Loft's hooks another way, nothing is installed and the tool says where. A file that the tool cannot
safely replace, or that the client would drop, keeps its bytes, and the tool exits 1.
"""
import json
import os
from pathlib import Path
import re
import stat
import sys
import tempfile

try:
    import fcntl
except ImportError:
    fcntl = None  # On Windows, which has no user ids either, nothing keeps two runs apart.

DEFINITIONS = Path(__file__).resolve().with_name("user-hooks.json")

# The hooks file of a person who has none yet.
EMPTY = '{\n  "version": 1,\n  "hooks": {}\n}\n'

# Every event of the client, version 3.35.11, which drops a file that names another.
EVENTS = frozenset("""
    beforeShellExecution beforeMCPExecution afterShellExecution afterMCPExecution beforeReadFile
    afterFileEdit beforeTabFileRead afterTabFileEdit stop beforeSubmitPrompt afterAgentResponse
    afterAgentThought sessionStart sessionEnd preCompact subagentStart subagentStop preToolUse
    postToolUse postToolUseFailure workspaceOpen
""".split())

CHANGED = "it changed in the meantime; run the tool again"


class Refused(Exception):
    pass


# What the client takes.

def unique(pairs):
    """The object of `pairs`; JSON readers differ on which of two equal keys counts."""
    held = dict(pairs)
    if len(held) < len(pairs):
        raise Refused("it holds an object that names a key twice")
    return held


def no_constant(name):
    raise ValueError(f"{name} is no JSON")


def is_whole(value):
    """Whether `value` is a whole number of 1 or more, and not one the client reads as infinite."""
    return is_number(value) and 1 <= value <= sys.float_info.max and value == int(value)


def is_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def is_said(value):
    return isinstance(value, str) and value.strip() != ""


def is_matcher(value):
    """Whether the client can match by `value`, a JavaScript regular expression that is read here as
    a Python one: the two differ in rare forms alone, such as a named group."""
    if value == "*":
        return True
    try:
        return isinstance(value, str) and bool(re.compile(value))
    except (re.error, RecursionError):
        return False


def unreadable(entry):
    """The field for which the client cannot read `entry`, a hook, or None."""
    if not isinstance(entry, dict):
        return "command"
    kind = entry.get("type", "command")
    if kind == "command":
        right = {"command": isinstance(entry.get("command"), str)}
    elif kind == "prompt":
        right = {"prompt": is_said(entry.get("prompt")), "model": is_said(entry.get("model", "any"))}
    else:
        return "type"
    timeout, limit = entry.get("timeout", 1), entry.get("loop_limit")
    right.update({
        "matcher": is_matcher(entry.get("matcher", "")),
        "timeout": is_number(timeout) and timeout > 0,
        "loop_limit": limit is None or is_whole(limit),
        "failClosed": isinstance(entry.get("failClosed", False), bool),
    })
    return next((field for field, is_right in right.items() if not is_right), None)


def understood(text):
    """The hooks of the hooks file `text` by their events, if the client reads it as the tool does."""
    try:
        document = json.loads(text, object_pairs_hook=unique, parse_constant=no_constant)
    except (ValueError, RecursionError) as error:
        raise Refused(f"it is not plain JSON: {error}") from error
    # Plain JSON holds these in its strings alone, where the client takes them for comments too.
    if re.search(r"//|/\*.*?\*/", text, re.DOTALL):
        raise Refused('the client takes "//", and "/*" up to "*/", for a comment, in a string too; '
                      'write "\\/" for "/" there')
    if not isinstance(document, dict):
        raise Refused("it holds no JSON object")
    if not is_whole(document.get("version")):
        raise Refused('it has no whole number as its "version", so the client drops it')
    hooks = document.get("hooks")
    if not isinstance(hooks, dict):
        raise Refused('it has no object as its "hooks", so the client drops it')
    for event, entries in hooks.items():
        if event not in EVENTS:
            raise Refused(f"the client knows no event {event}, and drops the file for it")
        if not isinstance(entries, list):
            raise Refused(f"it has no list of hooks for {event}, so the client drops it")
        field = next(filter(None, map(unreadable, entries)), None)
        if field:
            raise Refused(f'as far as the tool can tell, the client drops the file for the "{field}" '
                          f"of a hook for {event}")
    return hooks


# Edits of the text, which `understood` has read, that leave the rest of it alone.

def blank(text, at):
    """Where the white space of `text` from `at` ends."""
    return re.compile(r"[ \t\r\n]*").match(text, at).end()


def parts(text, start):
    """The values of the object or list of `text` that opens at `start`, each as its key, None in a
    list, and where it starts and ends."""
    decode, found = json.JSONDecoder().raw_decode, []
    at = blank(text, start + 1)
    while text[at] not in "]}":
        key = None
        if text[start] == "{":
            key, at = decode(text, at)
            at = blank(text, blank(text, at) + 1)
        end = decode(text, at)[1]
        found.append((key, at, end))
        at = blank(text, end)
        if text[at] == ",":
            at = blank(text, at + 1)
    return found


def value_of(text, start, name):
    """Where the value of `name` starts in the object of `text` that opens at `start`, or None."""
    return next((first for key, first, _ in parts(text, start) if key == name), None)


def with_value(text, start, value, depth, name=""):
    """`text` with `value` last in the object or list that opens at `start`, whose values lie `depth`
    deep, under `name` in an object; it is laid out as the file is."""
    indent = re.search(r"(\r?\n)([ \t]+)", text)
    newline, unit = indent.groups() if indent else ("", "")
    line = newline + unit * depth
    value = name + json.dumps(value, indent=unit or None).replace("\n", line)
    held = parts(text, start)
    if held:
        end = held[-1][2]
        return f"{text[:end]},{line or ' '}{value}{text[end:]}"
    end = blank(text, start + 1)
    return f"{text[:start + 1]}{line}{value}{newline}{unit * (depth - 1)}{text[end:]}"


def with_hook(text, event, entry):
    hooks = value_of(text, blank(text, 0), "hooks")
    entries = value_of(text, hooks, event)
    if entries is None:
        return with_value(text, hooks, [entry], 2, f"{json.dumps(event)}: ")
    return with_value(text, entries, entry, 3)


def without_hooks(text, event, places):
    """`text` without the hooks at `places` in the list of `event`, which stays, empty or not."""
    start = value_of(text, value_of(text, blank(text, 0), "hooks"), event)
    for place in sorted(places, reverse=True):
        held = parts(text, start)
        if place > 0:
            first, end = held[place - 1][2], held[place][2]  # with the comma before it
        elif len(held) > 1:
            first, end = held[0][1], held[1][1]  # with the comma after it
        else:
            first, end = start + 1, blank(text, held[0][2])
        text = text[:first] + text[end:]
    return text


# Loft's hooks, here and elsewhere.

def commands(value):
    """Every command that `value`, a part of any client's settings, runs, with its arguments."""
    if isinstance(value, dict):
        command, given = value.get("command"), value.get("args")
        if isinstance(command, str) and value.get("type", "command") == "command":
            yield " ".join([command, *map(str, given if isinstance(given, list) else [])])
        value = list(value.values())
    if isinstance(value, list):
        for part in value:
            yield from commands(part)


def runs_loft(command):
    """Whether `command` looks like a way to run one of Loft's hooks."""
    named = re.search(r"\byard\b.*\bhook\b", command, re.DOTALL)
    return named is not None and re.search("loft|--provider", command, re.IGNORECASE) is not None


def runs_this_hook(command):
    return runs_loft(command) and "grok-build" in command


def elsewhere(home):
    """What else gives the client this hook: a local plugin, as an earlier copy of Loft's, or Claude
    Code's settings; then the files that could not be read and do not look like Loft's."""
    local, found, unread = home / ".cursor/plugins/local", [], []
    plugins = sorted(local.iterdir()) if local.is_dir() else []
    # Each file, and whether it is one of a plugin that is Loft's by its name.
    files = [(plugin / "hooks/hooks.json", "loft" in plugin.name.lower()) for plugin in plugins]
    for path, is_ours in [*files, (home / ".claude/settings.json", False)]:
        text = ""
        try:
            text = path.read_bytes().decode()
            held = sorted(set(filter(runs_this_hook, commands(json.loads(text)))))
            found += [f"{path}: {command}" for command in held]
        except (FileNotFoundError, NotADirectoryError):
            continue
        except (OSError, ValueError, RecursionError) as error:
            if is_ours or runs_this_hook(text):
                found.append(f"{path}: it cannot be read, and may run Loft's hook: {error}")
            else:
                unread.append(f"{path}: not read, so a hook in it would go unseen: {error}")
    return found, unread


class HooksFile:
    """The person's hooks file at `path`, and in it the hooks of `definitions`."""

    def __init__(self, path, definitions):
        self.path, self.definitions = path, definitions
        self.bytes = self.read()
        try:
            self.text = EMPTY if self.bytes is None else self.bytes.decode()
        except ValueError as error:
            raise Refused(f"it is not plain JSON: {error}") from error
        hooks = understood(self.text)
        # The places of an install's own hooks in the list of each event.
        self.own = {event: [place for place, entry in enumerate(entries) if self.is_own(event, entry)]
                    for event, entries in hooks.items()}
        self.others = [f"{event}: {command}" for event, entries in hooks.items()
                       for place, entry in enumerate(entries) if place not in self.own[event]
                       for command in commands(entry) if runs_loft(command)]

    def is_own(self, event, entry):
        """Whether an install made `entry`, whatever the person set on it since but a matcher, which
        would keep the hook from some of the event's calls. The client ignores `args` in this file."""
        own = [defined["command"] for defined in self.definitions.get(event, [])]
        return (entry.get("type", "command") == "command" and entry["command"] in own
                and entry.get("matcher", "") in ("", "*"))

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

    def write(self, text):
        """Puts a file of `text` in the place of the one that was read, unless that changed. Only a
        change made between the last read and the replacement, one call later, can be lost."""
        understood(text)
        self.path.parent.mkdir(exist_ok=True)
        handle, temporary = tempfile.mkstemp(prefix=".hooks.json.", dir=self.path.parent)
        try:
            with os.fdopen(handle, "wb") as file:
                file.write(text.encode())
                file.flush()
                os.fsync(file.fileno())
            if self.bytes is None:
                # Unlike a replacement, a link fails where a file has come to be.
                os.link(temporary, self.path)
                return
            os.chmod(temporary, stat.S_IMODE(self.path.stat().st_mode))
            if self.read() != self.bytes:
                raise Refused(CHANGED)
            os.replace(temporary, self.path)
        except (FileExistsError, FileNotFoundError) as error:
            raise Refused(CHANGED) from error
        finally:
            Path(temporary).unlink(missing_ok=True)


def listed(lines):
    return "".join(f"\n  {line}" for line in lines)


def install(file, home):
    found, unread = elsewhere(home)
    for line in unread:
        print(line, file=sys.stderr)
    twice = [f"{event}: the hook is there {len(own)} times"
             for event, own in file.own.items() if len(own) > 1]
    conflicts = [*file.others, *twice, *found]
    if conflicts:
        raise Refused("nothing was installed, since the client could run Loft's hooks twice; see to "
                      f"these first:{listed(conflicts)}")
    missing = [event for event in file.definitions if not file.own.get(event)]
    if not missing:
        return "already runs Yard's hook for each event"
    text = file.text
    for event in missing:
        for entry in file.definitions[event]:
            text = with_hook(text, event, entry)
    file.write(text)
    return f"now runs Yard's hook for {', '.join(missing)}"


def remove(file):
    held = {event: own for event, own in file.own.items() if own}
    done = "had no hook of an install"
    if held:
        text = file.text
        for event, own in held.items():
            text = without_hooks(text, event, own)
        file.write(text)
        done = f"no longer runs Yard's hook for {', '.join(held)}"
    if file.others:
        raise Refused(f"it {done}, but these run Loft another way and were left:{listed(file.others)}")
    return done


def keep_others_out(home):
    """Refuses `home` where it is another user's, and keeps every other run of the tool for it out
    until this process ends, by a lock on the folder itself, which leaves no file behind."""
    if not fcntl:
        return
    if home.stat().st_uid != os.geteuid():
        raise Refused("the home belongs to another user; run the tool as that user")
    try:
        fcntl.flock(os.open(home, os.O_RDONLY), fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError as error:
        raise Refused("another run of the tool is at work on it; run it again") from error


def main(argv):
    if argv not in (["install"], ["remove"]):
        print(__doc__, file=sys.stderr)
        return 2
    home = Path.home()
    path = home / ".cursor/hooks.json"
    try:
        keep_others_out(home)
        file = HooksFile(path, json.loads(DEFINITIONS.read_text())["hooks"])
        said = install(file, home) if argv == ["install"] else remove(file)
    except (Refused, OSError) as error:
        print(f"{path}: {error}", file=sys.stderr)
        return 1
    print(f"{path} {said}.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
