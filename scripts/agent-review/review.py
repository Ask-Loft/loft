#!/usr/bin/env python3
"""Run the two read-only reviewers of docs/contributing/review.md on the checked-out commit.

Claude Code's /code-review runs in a fresh `claude -p` session and Codex in a fresh `codex exec`
run, in parallel, with the models reviewers.py pins, the one place that pins them, at the effort
--effort names: the first of EFFORTS, the floor, unless a person asks for more. The worktree must
be clean at the commit reviewed, since the reviewers read its files. Each review is saved under
--out, outside the tree, with names of its own invocation. With --stage, each run is also a task
of that stage of the branch's Yard Log, written when it starts and again when it ends, and
its tokens count toward that stage through `loft yard usage`. Without --stage, it warns where
the branch has an open Yard Log, since nothing counts the tokens there.

--probe checks the setup instead (probe.py).

Exits 0 when every review asked for was saved and recorded (or the probe passed), 1 when a run
failed, Yard Log refused its task or loft did not count its tokens, and 2 on a usage error.
"""

from __future__ import annotations

import argparse
import json
import os
import shlex
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from probe import probe
from reviewers import EFFORTS, HERE, ROOT, RUNS, Run, Target

# The variable each host sets to the session an agent runs in, as Yard Log names it.
SESSIONS = {"claude-code": "CLAUDE_CODE_SESSION_ID", "codex": "CODEX_THREAD_ID"}
# How loft exits on a usage error, and what it says of a command it does not know, as an older
# loft says of `yard usage`.
USAGE_ERROR, UNKNOWN_COMMAND = 2, "unrecognized subcommand"
# The exit code a shell gives for a command it cannot start.
NOT_STARTED = 127
# What loft names in refusing a task's type, as a loft older than the type `review` does.
TYPE_FIELD = "field `type`"


def stage_refusal(read: dict, stage: str, host: str, session: str) -> str:
    """Why the author cannot record the runs in a stage of the Yard Log `read` holds, read with
    the author's briefing: the stage must exist and be the author's own, since a task assigned to
    a reviewer is written by its stage's owner alone. It is the author's own where its owner is
    the author's session, or where the briefing names it the author's stage: loft follows a
    session that continues another, as after `/clear`, to the stages that one owns. Nothing when
    it can."""
    found = next((s for s in read.get("stages") or [] if s.get("id") == stage), None)
    if found is None:
        return f"the branch's Yard Log holds no stage {stage}"
    owner = found.get("owner") or {}
    briefed = ((read.get("context") or {}).get("stage") or {}).get("id")
    if (owner.get("host"), owner.get("session")) != (host, session) and briefed != stage:
        return f"the stage {stage} is not the author's own: name a stage the author owns"
    return ""


def loft_yard(command: str, *args: str, given: object = None) -> subprocess.CompletedProcess:
    """Run a `loft yard` command on the tree, with `given` as JSON on its standard input, for the
    JSON document it prints. A loft that cannot be started answers as one that failed, since the
    review it would record goes on."""
    asked = ["loft", "yard", command, *args, "--tree", str(ROOT), "--format", "json"]
    try:
        return subprocess.run(
            asked, input="" if given is None else json.dumps(given), capture_output=True, text=True,
        )
    except OSError as error:
        return subprocess.CompletedProcess(asked, NOT_STARTED, "",
                                           f"loft could not be started: {error}")


class Yard:
    """Writes each run's task into the branch's Yard Log, or nothing without --stage."""

    def __init__(self, stage: str | None, session: str | None, host: str | None) -> None:
        self.stage, self.session, self.host = stage, session, host
        # Whether loft takes a task of the type `review`, as far as is known.
        self.takes_reviews = True

    def author(self) -> list[str]:
        return ["--host", str(self.host), "--session", str(self.session)]

    def refusal(self) -> str:
        """Why the runs cannot be recorded in the stage, before any run starts; nothing when
        they can, or when none is asked for."""
        if not self.stage:
            return ""
        done = loft_yard("read", "--context", *self.author())
        if done.returncode != 0:
            return f"loft could not read the branch's Yard Log: {done.stderr.strip()[-400:]}"
        return stage_refusal(json.loads(done.stdout), self.stage, str(self.host), str(self.session))

    def record(self, runs: list[Run], state: str | None = None) -> bool:
        """Write the runs' tasks; whether Yard Log took them, or nothing was asked."""
        if not self.stage:
            return True
        batch = [run.task(self.stage, state or ("open" if run.error else "done")) for run in runs]
        done = self.write(batch)
        if done.returncode != 0 and self.takes_reviews and TYPE_FIELD in done.stdout:
            self.takes_reviews = False
            print("this loft knows no task of the type `review`, so the runs' tasks have no type; "
                  "at Build of an Assembly it refuses them, and a newer loft takes them",
                  file=sys.stderr)
            done = self.write(batch)
        if done.returncode != 0:
            print(f"Yard Log refused the tasks: {done.stdout or done.stderr}", file=sys.stderr)
        return done.returncode == 0

    def write(self, batch: list[dict]) -> subprocess.CompletedProcess:
        """Write the tasks, without their type where loft is known not to take it."""
        if not self.takes_reviews:
            batch = [{key: value for key, value in task.items() if key != "type"} for task in batch]
        return loft_yard("write", "--input", "-", *self.author(), given=batch)

    def record_usage(self, run: Run) -> bool:
        """Count the run's tokens toward its task's stage with `loft yard usage`; whether loft
        counted them, or nothing was asked or there was nothing to count. A loft that has no
        such command says so and leaves the tokens in the task's text alone."""
        usage = run.usage()
        if self.stage and run.tokens and not run.ident:
            print(f"{run.label}: the output names no {run.ident_noun}, so the run's tokens are "
                  "counted nowhere", file=sys.stderr)
            return False
        if self.stage and not usage and run.ident and not run.requests and run.tokens:
            print(f"{run.label}: the reviewer reported no tokens per model, so none are counted",
                  file=sys.stderr)
        if not (self.stage and usage):
            return True
        done = loft_yard("usage", "--input", "-", given=usage)
        if done.returncode == USAGE_ERROR and UNKNOWN_COMMAND in done.stderr:
            print(f"{run.label}: this loft has no `loft yard usage`, so the run's tokens are only "
                  "in its task's text", file=sys.stderr)
            return True
        if done.returncode != 0:
            print(f"loft did not count {run.label}'s tokens: {done.stdout or done.stderr}",
                  file=sys.stderr)
        return done.returncode == 0


def unrecorded(branch: str) -> str:
    """What to warn of before a run that names no stage: that its tokens are counted nowhere,
    where the branch has an open Yard Log. Nothing where it has none or loft cannot say."""
    if shutil.which("loft") is None:
        return ""
    done = loft_yard("read")
    read = json.loads(done.stdout) if done.returncode == 0 else {}
    # A branch with no Yard Log yet reads as an open one at revision 0.
    if not read.get("revision") or read["yardLog"]["closedBy"] != "open":
        return ""
    return (f"warning: {branch} has an open Yard Log, and without --stage neither the reviews nor "
            "their tokens are recorded in it: name the author's active stage with --stage")


def git(*args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.strip()


def usage_error(message: str) -> None:
    print(f"review.py: {message}", file=sys.stderr)
    sys.exit(2)


def changed(returncode: int) -> bool:
    """What `git diff --quiet` says by its exit code: 1 a change, 0 none, and any other code, a
    signal's included, a failure to compare."""
    if returncode not in (0, 1):
        raise ValueError(f"git could not compare the commits (exit {returncode})")
    return returncode == 1


def host_and_session(host: str | None, session: str | None) -> tuple[str | None, str | None]:
    """The author's host and session: as given, else as the environment of the host names."""
    if host is None:
        hosts = [h for h, variable in SESSIONS.items() if os.environ.get(variable)]
        if len(hosts) > 1:
            # One host started from the other inherits its variable, so neither tells.
            raise ValueError(f"both {' and '.join(SESSIONS[h] for h in hosts)} are set: name the "
                             "author's host with --host")
        host = hosts[0] if hosts else None
    if host is not None and session is None:
        session = os.environ.get(SESSIONS[host])
    return host, session


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--base", default="develop", help="what the commit is reviewed against")
    parser.add_argument("--context", type=Path, help="a file of what the author tells reviewers")
    parser.add_argument("--out", type=Path, required=True, help="a directory outside the tree")
    parser.add_argument("--effort", choices=EFFORTS, default=EFFORTS[0])
    parser.add_argument("--stage", help="the Yard Log stage whose tasks record the runs")
    parser.add_argument("--session", help="the author's session; its host's own when not given")
    parser.add_argument(
        "--host", choices=tuple(SESSIONS), help="the author's host; the one running this by default"
    )
    parser.add_argument("--only", choices=tuple(RUNS), help="run one reviewer alone")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="print the commands; run nothing")
    mode.add_argument("--probe", action="store_true", help="check the reviewers' setup")
    args = parser.parse_args()
    args.out = args.out.resolve()
    if args.out == ROOT or ROOT in args.out.parents:
        usage_error(f"--out must lie outside the tree, not in {ROOT}")
    if args.stage is None:
        return args
    if not args.stage.strip():
        usage_error("--stage is empty: name the stage, or leave the option out to record nothing")
    if args.probe or args.dry_run:
        usage_error("--stage records a review; --probe and --dry-run record nothing")
    try:
        args.host, args.session = host_and_session(args.host, args.session)
    except ValueError as error:
        usage_error(str(error))
    if not (args.host and args.session):
        usage_error("--stage needs the author's --host and --session; neither could be inferred")
    if shutil.which("loft") is None:
        usage_error("--stage needs loft on PATH, to record the runs in Yard Log")
    return args


def tree() -> tuple[str, str, str]:
    """The checked-out commit, its branch, and what the tree holds beyond it: untracked files
    included, though `status.showUntrackedFiles` hides them, but not what an exclude file,
    `assume-unchanged` or `skip-worktree` hides (docs/contributing/review.md, residual risks)."""
    return (
        git("rev-parse", "--verify", "HEAD^{commit}"),
        git("rev-parse", "--abbrev-ref", "HEAD"),
        git("status", "--porcelain", "--untracked-files=all"),
    )


# How the tree can have moved from a target, by whether Yard Log may still take the run's end:
# it is found through the branch checked out, so only a tree on the same branch may.
SAME_BRANCH, ELSEWHERE = ("head", "dirty"), ("branch", "unreadable")


def moved(target: Target) -> tuple[str, str]:
    """How the tree moved from the target since the run began, as a kind and in words, or two
    empty strings."""
    try:
        head, branch, dirty = tree()
    except subprocess.CalledProcessError as error:
        return "unreadable", f"git could not read the tree: {error.stderr.strip()}"
    except OSError as error:
        return "unreadable", f"git could not be started: {error}"
    if branch != target.branch:
        return "branch", f"the branch {target.branch} is no longer checked out ({branch} is)"
    if head != target.head:
        return "head", f"HEAD moved from {target.short} to {head[:12]}"
    if dirty:
        return "dirty", "the tree holds uncommitted changes"
    return "", ""


def known(run: Run, target: Target, yard: Yard) -> bool:
    """Record a run as active once its session is known, unless another branch is checked out by
    then, whose Yard Log would take the task; whether its own Yard Log took it, or nothing was
    asked. A start that is not recorded is named, and never ends the run it is of."""
    if not yard.stage:
        return True
    try:
        kind, how = moved(target)
        if kind not in ELSEWHERE:
            return yard.record([run], "active")
    except Exception as error:  # The reviewer goes on, and its review is worth more than a record.
        how = f"{type(error).__name__}: {error}"
    print(f"{run.label}: its start was not recorded in Yard Log: {how}", file=sys.stderr)
    return False


def finish(run: Run, target: Target, yard: Yard) -> bool:
    """Check the tree again once a run ended, since the reviewer read its files all along, and
    record the run's end and then its tokens; whether Yard Log took them. A run during which the
    tree moved fails, and one that ended on another branch, or a tree git could not read, writes
    nothing."""
    kind, how = moved(target)
    if kind:
        run.fail(f"the tree moved during the run: {how}")
    if kind in ELSEWHERE:
        if yard.stage:
            print(f"{run.label}: task {run.task_id} stays as last written, `active` or `open`",
                  file=sys.stderr)
        return False
    return yard.record([run]) and yard.record_usage(run)


def reviewed(run: Run, prompt: str, target: Target, yard: Yard) -> bool:
    """Run one reviewer to its end, its task active from when its session is known; whether Yard
    Log took each of its records."""
    taken = []
    run.execute(prompt, lambda run: taken.append(known(run, target, yard)))
    return finish(run, target, yard) and all(taken)


def target_of(base: str, to_review: bool) -> Target:
    """The checked-out commit against the base. To be reviewed, the tree must be clean, since the
    reviewers read its files, and the commit must differ from the base."""
    try:
        head, branch, dirty = tree()
        base_commit = git("rev-parse", "--verify", f"{base}^{{commit}}")
    except subprocess.CalledProcessError as error:
        usage_error(f"git: {error.stderr.strip()}; fetch {base} first")
    target = Target(base, base_commit, head, branch)
    if not to_review:
        return target
    if dirty:
        usage_error("the tree holds uncommitted changes, which the reviewers would read; commit "
                    "or stash them")
    quiet = subprocess.run(["git", "diff", "--quiet", target.range], cwd=ROOT)
    try:
        if not changed(quiet.returncode):
            usage_error(f"{branch} holds no change against {base}: there is nothing to review")
    except ValueError as error:
        usage_error(f"{error}: {target.range}")
    return target


def prompt_for(args: argparse.Namespace, target: Target) -> str:
    context = args.context.read_text().strip() if args.context else ""
    return (HERE / "prompt.md").read_text().format(
        base=target.base, branch=target.branch, range=target.range, diff=target.diff,
        context=context or "Nothing more.",
    )


def run_probes(runs: list[Run]) -> int:
    with ThreadPoolExecutor(len(runs)) as pool:
        results = list(pool.map(probe, runs))
    for _, message in results:
        print(message)
    failed = any(bad for bad, _ in results)
    print("probe failed" if failed else "probe passed")
    return 1 if failed else 0


def main() -> int:
    args = arguments()
    target = target_of(args.base, to_review=not (args.probe or args.dry_run))
    names = [args.only] if args.only else list(RUNS)
    runs = [RUNS[name](target, args.out, args.effort) for name in names]
    if args.probe:
        args.out.mkdir(parents=True, exist_ok=True)
        return run_probes(runs)
    text = prompt_for(args, target)
    prompts = {run.name: run.prompt(text) for run in runs}
    if args.dry_run:
        for run in runs:
            print(shlex.join(run.command(prompts[run.name])))
        if "codex" in prompts:
            print(f"\nCodex reads this prompt on standard input:\n\n{prompts['codex']}")
        return 0
    args.out.mkdir(parents=True, exist_ok=True)
    for run in runs:
        run.reserve()
    yard = Yard(args.stage, args.session, args.host)
    refusal = yard.refusal()
    if refusal:
        usage_error(refusal)
    if not args.stage and (warning := unrecorded(target.branch)):
        print(warning, file=sys.stderr)
    if not yard.record(runs, "active"):
        return 1

    with ThreadPoolExecutor(len(runs)) as pool:
        # Each run records its own end as soon as it ends, whatever the other one does.
        recorded = list(pool.map(lambda run: reviewed(run, prompts[run.name], target, yard), runs))
    for run in runs:
        print(f"{run.label}: {run.error or run.review_path}", file=sys.stderr)
    return 1 if any(run.error for run in runs) or not all(recorded) else 0


if __name__ == "__main__":
    sys.exit(main())
