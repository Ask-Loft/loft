# Yard

Yard is where you and your coding agents meet while they work. Each branch has a Yard Log: what
the agents planned, asked, decided and did on it, as stages and the blocks in them. The Yard page
shows every Yard Log on your machine, live, and is where you answer questions, approve changes
and plans, and watch the work go.

You don't write Yard Log yourself. The `yard` skill, which ships with the Loft plugin, tells
the agent to open it when work on a branch begins and keep it as it goes. The plugin records
what the agent does through the host's own tools.

## What the agent keeps

- **Stages.** One for each step of the work, with a goal that says what the step leaves done.
  Stages still to come are written as planned, so you can see what's ahead.
- **Questions, approvals and plans.** The agent sends the questions of one decision point
  together and waits for your answers. In a repository with a Loft specification, it sends each
  change to `spec/` for approval before committing it, then presents a plan of the build before
  writing code.
- **Decisions.** Each choice you make, with what follows from it.
- **Tasks.** The bounded tasks of the plan, each marked active as it starts and done as it ends,
  so the page can time them.
- **Notes.** What each stage produced, with tables and Mermaid diagrams where they help.
- **Loft's reports.** The specification change, the findings of `loft check`, the trace and the
  publish state, recorded as `loft` printed them rather than retold.

## How a task counts shell edits

An Assembly shows each task's Study, Changes and Checks. When a shell call could write
files, the page server asks git in the background for changed and untracked files. A file
last modified during the call counts as a change, even if it was already dirty. A script
that edits and then tests in one request counts as Changes. A checker alone, including
`cargo fmt`, stays in Checks even if it writes files.

Yard compares files in the worktree of the agent's working stage. A call can also
interfere with work in the tree it ran from. When possible writers overlap, Yard uses
the comparison only if they belong to the same agent and request. If another agent
overlaps, the command also commits or rewrites the tree with git, or git cannot answer,
Yard can still count a direct write such as `sed -i`, `tee` or `> file` in the call's
own tree when that is the stage tree. A successful comparison leaves ignored files out.
Two consecutive git timeouts of two seconds pause comparisons for ten minutes in that tree.

These figures are estimates. Yard needs both ends of a call and measures whole seconds.
A read-only script can get credit for a checker's write in the same second of the same
request. Yard can also count a person's or an unseen process's simultaneous edit, including
another agent's when its start arrives after the result is recorded. Yard discards shell
calls the host reports as denied. An ordinary failure can still count because a command
can write before it fails.

A turn boundary can close an unfinished call without credit. Yard also drops it after
an hour or when 64 newer calls are open. Yard can miss a deletion, a write that preserves
the timestamp, a background write after the call, a file overwritten before git answers,
or a script that edits and commits in one call. The event log keeps the result so
reopening a task doesn't measure it against today's files.

## The page

One independent page server serves each Yard home. It listens at <http://127.0.0.1:7411/>
by default. It stays up during a long review, even after the last session exits. A worker
checks it every five seconds and can recover a crash. With no worker, use `loft yard page`
in the worktree to start it and print that branch's address.

- `loft yard start` starts or joins the server without a repository. Use `--port` to choose
  a free port for a new server. The command checks the listener before returning.
- `loft yard stop` closes live streams and pauses automatic starts. Run `loft yard start` to
  resume. A fresh main session in a tree using Loft also resumes starts, including an
  automated top-level run. A resume, plugin reload, new prompt or subagent does not.
  Older binaries can ignore the pause. They can also issue a competing stop while Loft
  cleans up its own request. If cleanup is interrupted, the older request can be lost.
  Update all launchers and retry the stop if the page stays up.
- `loft yard serve` runs in the foreground when it starts a server. Use `--background` to
  detach, `--join` to preserve the listening addresses, or `--replace` for a deliberate
  replacement. An upgrade requests a graceful shutdown. Loft never kills a process holding
  a port. A failed health check alone cannot authorize a post to that port.

Only loopback is enabled initially. To open the page from a phone, use a specific tailnet IP
in Claude Code's `yardListen` setting or run `loft yard serve --listen <address>`. Anyone
who can reach that address can read every served log and answer for you, even after all
sessions end. Wildcards such as `0.0.0.0`, `::` and their mapped forms are refused for
security reasons. Replace any saved wildcard by running `loft yard serve` without flags.

Each specific address is remembered across restarts. An empty setting preserves the last
selection. To return to loopback, clear the setting and run `loft yard serve` without flags.
Only the first Claude Code beat within 30 seconds can change the addresses. Other sessions
join the server already running. A specific address that appears later, for example when a
VPN connects, becomes available within seconds.

- **What waits on you** comes first, across every branch. Inside a branch's Yard Log it opens in
  a panel along the bottom, over a page that stays live, so you can read the log while you
  consider a plan or a question.
- **The list of sessions** lies beneath it, folded by repository. Each repository says how many of
  its sessions run and how many answers it waits for; open it to see them, the running ones first,
  each with its total time and an Assembly with its station. The browser tab is named after the one
  you have open.
- **A branch's Yard Log** is drawn as a timeline of its stages, from the work done through the
  stage in hand to the stages still planned. Every earlier version of a block is kept and can be
  opened.
- **What changed since your last visit** is marked: what the agents wrote and what was answered
  while you were away.
- **A Gantt chart** of the sessions shows when each stage and task ran, including several agents
  working in one stage at once.
- **Tokens** each stage took, by agent and by model, where the host reports them.

### Reading QA’s proof

QA applies the same rule to a Feature or Interface criterion. It needs a linked test without
an on-demand marker, no link finding except a possible `TR-008`, and at least one declared
check, with every check passing on its last run in this QA cycle. A literal found only in a
helper can produce that note. When all linked tests are marked on demand, the proof explains
why the criterion remains unproven. When only part of the list is marked, a note counts those
tests. Open the list to see which ones.

The recorded `trace` view marks a test when all its locations directly declare a skip or mark the
test as unfinished. Loft recognizes Rust’s `#[ignore]` with or without a reason, Python’s
`@unittest.skip` and `@pytest.mark.skip`, and Java’s JUnit `@Ignore` and `@Disabled`.
Python’s short forms `@skip` and `@mark.skip` and Java’s short annotation names match by
name alone. Loft does not resolve imports, so an unrelated decorator or annotation with
the same name can mark a test that runs by default as on demand. Check the marked tests
in the proof against their source.

In JavaScript and TypeScript, Loft marks a registration with only a name, such as
`it("rejects an expired link")` or `test.each(rows)("rejects %s")`, as unfinished. Comments
and a trailing comma make no difference. A spread, a second argument or a further call such
as `test("rejects an expired link")(fn)` rules out that match.

Loft also recognizes `.skip` and `.todo` modifiers and an options object before or after the
callback. A `skip` or `todo` option counts when it is `true` or a nonempty string with no
possible override. A runner can execute a `todo` test without failing the check if the test fails.

Loft does not infer a skip from a surrounding suite, a conditional marker or code inside the
test, including Go’s `t.Skip()`. Older views keep their verdict. Record a fresh view to include the markers.

QA knows each check’s exit code. Even `--run-ignored` or `--include-ignored` can be combined
with filters. To confirm which tests ran, read the runner’s results.

## Diagnose a missing page

Run `loft yard doctor` from the directory where you use Yard. It also works outside a
repository. Use `--format json` for the same checks in scripts. The command reads the
selected Yard home, checks the launcher and plugins, probes the server and looks for
worker locks and recent heartbeats. It starts no service and changes no trust settings.
Exit 1 indicates a confirmed fault. An idle worker, an intentional stop, unavailable
evidence or a disabled hook alone is normal.

- **Stopped** means someone paused automatic starts. Resolve any port conflict first,
  then run `loft yard start` to resume.
  A blocked launch may need that command in a terminal outside the agent host.
- **Unknown** means doctor lacks evidence. If the agent cannot reach loopback, retry
  in a terminal outside its sandbox. If doctor cannot read the registered version,
  check `server.json` in the selected Yard home. Doctor lists the last registered port
  separately from the port a new start would use. Pass `--port PORT` to check a different
  start port.
- **Occupied** means another listener is using the requested or registered port.
  For a new start, pick a free port with `loft yard start --port PORT`. If the listener
  differs from the registered server, check the selected home and port before retrying.
  If a legacy registration has no instance identifier, a version mismatch rules out
  the registered server. A matching version cannot prove its identity. Never terminate a
  process based on its port alone.
- **Unresponsive** means doctor could not verify the server on its registered port.
  Check the server process and recorded version before retrying.
- **Review** means Codex listed an enabled Loft hook that needs attention. In Codex,
  inspect the source and changes in `/hooks`, trust only the changes you intend and
  start a new session. Check each plugin source separately after updates. Leave any
  hook you deliberately disabled as it is.

A skipped hook cannot report its own absence. Doctor asks an existing local Codex app
server for the hook inventory without opening a thread. You can point it at that server
with `--app-server-socket /absolute/path`. If it cannot get an answer within two seconds,
approval is unknown. Check `/hooks` directly. A missing worker alone cannot explain why a
hook did not run. Doctor checks the Yard home, known Loft plugin data directories and
the current `PLUGIN_DATA` directory. A terminal may lack a worker’s custom location.

Doctor checks Claude Code project settings and local [managed settings files](https://code.claude.com/docs/en/managed-settings).
Check the effective policy in Claude Code if your organization also manages settings
remotely. Verify a custom `loftCommand` separately. Doctor never runs that setting.

Doctor reports each MCP server named `loft` in Claude Code's configuration, in `.claude.json`,
a `.mcp.json` or the managed `managed-mcp.json`, as a fault, enabled or not: the Loft mod's
Yard tools take that name, so such a server hides them. Rename it, for example to
`loft-server`. With `--session ID`, doctor says whether that Claude Code session sees the
tools: seen once the session called one, registered where the mod registered them and the
session called none, and unknown where the Yard home keeps nothing of it. Claude Code may hold
registered tools back until a tool search names them, and doctor gives a search that loads them.

With `--session ID`, doctor also reports the session's events that aren't recorded, as the page
server last heard of them: how many, how many of them were model requests, since when and why.
They are a fault while the session runs, and lost once it has stopped. A plugin that reaches no
page server can only tell of them in the session itself.

After recovery, run `loft yard page` again in the original worktree and use the address
it prints. A pending question keeps its original submission. Reconnect to it instead of
sending a duplicate. The page can work even while automatic notifications are unavailable.

## Answering

Answer in whichever place is in front of you. In Claude Code, the questions the agent asks with
`AskUserQuestion` and the plans it presents with `ExitPlanMode` show both in Claude Code's own
dialog and on the page; whichever you answer first counts, and the other closes. A plan approved
on the page ends plan mode, and the agent goes on in auto mode. A rejection with a reason sends
the reason back to the agent.

In Codex, questions and plans go to the page, and approving there records your decision. Where
decision notifications reach the session, the agent may end its turn once it has asked, and
your answer on the page wakes it to go on; otherwise it waits for your answer. Codex's own modes
and permissions still govern what the agent may run.

## Hosts

### Claude Code

Install the plugin from a terminal:

```sh
claude plugin marketplace add Ask-Loft/loft
claude plugin install loft@ask-loft
```

Inside a session, `/plugin marketplace add Ask-Loft/loft`, then `/plugin install loft@ask-loft`,
does the same. Have `loft` on the path. The plugin and `loft` should be the same version: `loft init` and
`loft skill install` end with a report that says whether the `loft` the hooks find is, and how to
move an installed plugin to that version. The plugin's settings:

| Setting | Default | What it is |
| --- | --- | --- |
| `loftCommand` | `loft` | The command that runs `loft`, such as `npx --no-install loft` or `pnpm exec loft` |
| `yardPort` | `7411` | The port of the page server, shared by every session on the machine |
| `yardListen` | empty | The IP addresses of the machine the page server listens on beside `127.0.0.1`, separated by commas, `0.0.0.0` for every network; empty, the page server keeps listening where it listens, on this machine alone unless it was opened wider before; `loft yard serve` closes it to other devices |
| `baseBranch` | `develop` | The base branch Yard Log records where git names none |

The plugin can stay enabled for you in every project: Yard Client acts only in a repository that
uses Loft, and leaves every other session as it would be without the plugin, with no context, no
tools, no page server and no file written. A repository uses Loft where the session's directory,
or a directory above it up to the top of its worktree, holds `spec/loftspec.yaml`,
`loft.lock.json` or a Yard Log of any branch under `.yard/`. Where none of them is there yet, as
in a repository that keeps only Yard Log, ignores `.yard/` and has a fresh worktree, or a
monorepo whose `spec/` lies in a package, turn Yard Client on with `git config loft.yard true`,
which every worktree of the repository shares; `git config --global loft.yard true` turns it on
in every repository. `loft yard protocol` says whether the directory it runs in uses Loft, and
names the file that shows it, such as a `.yard/` an earlier plugin left behind. The Codex plugin
follows the same rule.

To keep Yard Client for the work you choose, set `git config loft.yard request` in a repository.
Each session then runs without it until you type `/loft:assembly` or `/loft:yard`, or ask for an
Assembly in your own words; in Codex, name `$loft:yard` in a prompt; in either Grok Build client or
in GitHub Copilot, send a prompt whose first line is exactly `Use Yard`. From then on Yard Client serves
that session as its host's section below says. In Claude Code it has its briefing, its tools and its page,
and so has the session that continues it after `/clear`. A session that kept Yard Log before, and any
session on a branch whose Assembly is under way, need not ask. `git config --unset loft.yard` goes back
to the rule above.

A session's work can lie in another worktree. Where a session already keeps its working stage in a
worktree that uses Loft, as after a resume, Yard Client acts for it wherever it started: the
Claude Code mod asks `loft yard protocol --session` for it, as the command hooks decide. While
Yard Client is off, each session start, after `/clear` or a resume, checks again. A new session
started in a folder that holds several repositories, and is none of them, gets no Yard tools, so
it cannot reach a worktree through `tree`: start it in one of the repositories, or set
`git config --global loft.yard true`.

The plugin works the same on every machine. Where an organization manages Claude Code, or the
session is signed in with a Team or Enterprise account, Claude Code's built-in guard skips a
user's hooks on several events. So the plugin gives each session its Yard context, follows plan
mode and compactions, and takes the page's decision of a plan through command hooks that run
`loft yard claude hook`, which work under the guard.

Those hooks judge edits, commits and turn ends through the same translator as Codex, by the same
rules at each guard level. Where `loft yard protocol` reports protocol 5 or later and
`claudeObservations: 1` (in `loft-yard-protocol/6`), the mod sends what it observes to
`loft yard claude hook --observations` in the background, in batches of observation format 1.
Where the report also sets `claudeToolDenials` to true, a denied call ends with `denied`
and `failed` both true. An earlier mod or CLI still reports the failed end alone.
A tool call carries its tool's name, its call id and one field of its input: the `file_path` or
`notebook_path` an edit or a read names, the `path` a `Grep` or `Glob` searches with a `Glob`'s
`pattern`, or a `Bash` call's `command`. A request carries its model, the tools it asked for and
its token counts, with Claude Code's version and the provider you sign in through, and a turn's end the
turn's token counts, which its requests already count in the totals. Where the mod had to drop some,
the next says how many, and how many of them were requests. No observation holds a prompt, an answer, a result, a `Grep` pattern or any other
field of an input. `loft` makes the session's events of them, and reports a batch done only once
the page server has recorded or skipped every event; the mod sends a batch it did not take again.
`loft` refuses a batch whole where an observation of it is invalid, naming each such observation
in its errors' sites as `/observations/<place>`: the mod drops those, counts them, and sends the
rest. It names an observation the same way where the page server can't read its event or already
holds another event under its id; any other event the server rejects names none, and is sent again. A `loft` that reports no observation format, or another one, gets the mod's own events, as
before. Once a session has worked where Loft is used, `loft` goes on hearing of it wherever it
moves, until it ends.

Where the mod's tries to post its events have failed for a minute, a notice in the session says
once how many events aren't recorded and why. The Yard page then shows the same above the
branch's Yard Log, until every event is recorded: the tokens and the activity there leave those
events out. The mod goes on trying, but what it still keeps when the session's process ends is
lost. A session that goes on in a new process counts what the last one lost as dropped.

A closed Yard Log keeps no event, whenever the event was made. So a tool call that closes one waits
until the mod has posted what it keeps: `yard_close`, `yard_assembly` where it records the merge of
the Assembly's own pull request or ships a main Assembly, and the same commands of `loft yard` in the
shell. It waits for at most 5 seconds and then runs all the same. A notice in the session then says
how many events the closed Yard Log leaves out, and why.

`loft yard protocol` also lists, in `assemblyActions` (from `loft-yard-protocol/6`), each action
`loft yard assembly` runs. The mod's `yard_assembly` offers only those, or, for a `loft` that lists
none, the actions of protocols 6 and 7: `start`, `back`, `pause`, `resume` and `pr`. A call naming
another is refused, naming `action`, and runs nothing. Where a `loft yard` command refuses a call's
usage, exiting 2, the tool error gives what `loft` printed on standard error.

The guards need none of the mod's events to have arrived: the hooks keep each edit under `spec/`
they hear, so the next call is judged by it at once, and they judge a call even where they cannot
save what they keep.

After `/clear` or a resume, the new session continues the one that ended: it keeps that
session's stages, tasks and open questions, and starts from what it last read.

`/yard-pane` opens a pane beside the session, the Yard page's companion. It shows the branch's
Yard Log: the stage in hand with its active tasks, and what waits on you, oldest first, which
you can answer in the pane as in Claude Code's own dialog. An answer given first elsewhere
counts, and the pane shows the block as answered there. Where the pane has no text field, it
offers each question's options and the two decisions alone. In Claude Code Desktop, the command
also opens the Yard page at the session's branch in Desktop's browser pane. Elsewhere the pane
links the page, and the command answers with its address.

### Codex

Install the Codex plugin (`codex plugin marketplace add Ask-Loft/loft`, then
`codex plugin add loft@ask-loft`, or choose it in `/plugins`), then review and trust its hooks in
`/hooks`. Installing the skill alone doesn't activate them. Keep hooks enabled
(`features.hooks = true`). Codex may ask for another review after a hook definition changes.
The plugin and `loft` should be the same version: the setup report that `loft init` and
`loft skill install` end with says whether the `loft` Codex's hooks find on the path is.

The plugin's hooks run `loft yard codex hook`, and a background `loft yard codex watch` that
Codex owns. It sends a heartbeat every five seconds, recovers a crashed server and
keeps at most 1,000 queued events. A watch lasts at most 24 hours, and later activity starts
another. Codex gives the plugin no setting, so a page server the watch starts listens where the
last one listened, on `127.0.0.1` alone where none did; to open the page on another device, start
one with `loft yard serve --listen` before Codex does, and the watch keeps to it, until a Claude
Code session whose `yardListen` names other addresses starts; run `loft yard serve` once without
`--listen` to close it again. This works in local Codex sessions only, not with cloud
orchestration.

The watch looks for an existing Codex app server at
`$CODEX_HOME/app-server-control/app-server-control.sock` (under `~/.codex` by default).
It starts no Codex process and changes no setting.

- **Token usage.** Yard uses the first source that reports valid request counts for each
  caller and turn. In T3, the socket can subscribe to a conversation without seeing its
  current turn. The `PostModelRequest` hook can still supply counts for that turn. Each
  completed request needs a `request_id` and valid counters. A repeated ID counts once.
  Older versions without IDs need the socket for counts. If the socket starts reporting
  after a connection failure, Yard marks the missed interval as a gap. A guard that keeps
  a turn open also keeps its source and request IDs. Yard never imports earlier totals.
  After a plugin update, inspect the changed commands in Codex `/hooks`, approve only the ones
  you trust and start a fresh session. The hook cannot wake a waiting agent.
- **Decision notifications.** Once every question, approval and plan of a submission is
  answered on the page, the watch tells the session's loaded thread, so the agent may end its
  turn after asking and go on when you decide. The session's context tells the agent whether
  notifications reach it; where they don't, it waits for the answer instead. Interrupting the
  agent or ending the session stops them until your next prompt.

Codex offers a plugin no command of its own, so the skill `$loft:yard-page` stands in for
`/yard-pane`: the agent runs `loft yard page` and gives you the Yard page's address at the
session's branch. A deliberate stop leaves the page unavailable until you resume it.

`loft yard codex watch --app-server-socket ABSOLUTE_PATH` observes another local socket. The
plugin's hooks use the default; to use another, change the `watch` commands in the installed
plugin's `hooks/hooks.json` and review the hooks again in `/hooks`.

The Codex adapter differs from Claude Code's:

- Codex's own dialogs are not synchronized with the page.
- A successful `update_plan` mirrors its steps as tasks of the agent's working stage.
- Yard leaves out activity whose agent is ambiguous.
- No transcript is parsed.

### Grok Build

Grok Build has two local clients, the Agents Window and the Terminal UI, and each has a plugin of its
own. Install either or both: neither needs the other. Each brings the `loft-spec` and `yard` skills,
and its hooks run the `loft` you have installed. The Terminal UI runs the hooks in its plugin. The
Agents Window can list a plugin's hooks without running them, so its hooks go into your own hooks
file, with a command you run yourself. `loft init` and `loft skill install` leave Grok Build alone:
Loft neither installs them nor answers a trust question for you. Cloud agents aren't supported.

#### Install

Have `loft` on the search path the client gives its hooks. An application opened from the Dock can
have a shorter one than your terminal. Then get the plugins from a checkout of this repository, beside
you as `loft/`, at the version `loft --version` prints.

- **Agents Window, skills.** Copy the plugin into the client's folder for local plugins, then restart
  the client or run **Developer: Reload Window**:

  ```sh
  mkdir -p ~/.cursor/plugins/local
  cp -R loft/plugins/grok-build/loft ~/.cursor/plugins/local/loft-grok-build
  ```

  The client passes over a link to a folder elsewhere, so make it a copy. If an earlier copy is there,
  remove it first, or `cp` puts the new one inside it. On an Enterprise plan an administrator must
  allow local plugin imports.
- **Agents Window, hooks.** Read `loft/plugins/grok-build/user-hooks.json`, which holds the seven hooks,
  then add them to `~/.cursor/hooks.json` with Python 3:

  ```sh
  python3 loft/plugins/grok-build/user-hooks.py install
  ```

  The client runs what that file holds without a further question, in every project, so running the
  command is your consent. The command writes its own entries and leaves every other byte of the file
  as it is. A second run changes nothing.
- **Terminal UI.** Install the plugin; `--trust` is your consent to its hooks, and without it nothing
  is installed:

  ```sh
  grok plugin install ./loft/plugins/grok-build-tui/loft --trust
  ```

  The client also asks whether you trust the folder, and runs none of your plugins' hooks until you
  do. A headless run, `grok -p`, runs them without asking.

#### Keep one set of hooks for each client

**Agents Window.** The setup command installs nothing and exits 1 if it finds another of Loft's hooks for
this client. It names each one, to see to before you run it again:

- one in `~/.cursor/hooks.json` that runs Loft by another command, or for some calls only;
- one in an earlier copy of the plugin, from before its first release, which the editor's sidebar could
  run too: replace the copy;
- one in Claude Code's `~/.claude/settings.json`, which this client reads as well, by its command and its
  `args`;
- a file it can't read that may be Loft's: a plugin with `loft` in its folder's name, or a file that
  mentions the hook. Any other plugin or settings file it can't read is named and doesn't stop it.

It can't see a hook in a project's own `.cursor/hooks.json`, nor a script of yours that runs `loft`
under another name, and it doesn't look at the Terminal UI's settings.

It leaves `~/.cursor/hooks.json` as it was, and says why, in these cases. Correct what it names, or add
the entries of `user-hooks.json` by hand:

- The Agents Window would drop the file. One event it doesn't know, or one hook with a wrong field, costs
  you every hook in it. The command goes by the rules of version 3.35.11, so a later client may take more.
  It reads a `matcher` as a Python regular expression, not a JavaScript one, so it also refuses a few that
  the client takes, such as one with a named group.
- The file holds a comment, or in a string `//`, or `/*` with a `*/` after it. The client takes these for
  comments even in a string: write a URL there as `https:\/\/`.
- It isn't JSON, names a key twice, is a link, or can't be written.
- It changed while the command ran, or another run of the command is at work.

Nothing locks out other programs. The command looks at the file once more just before it replaces it, and
a change saved in the instant between is lost, so don't save the file from an editor while the command runs.

The client also loads the plugins you installed for Claude Code. As it runs no plugin's hooks, Loft's
plugin for Claude Code adds no second hook to a conversation in the Agents Window, and you needn't turn
those imports off. The editor's own sidebar does take a plugin's hooks. If you use Loft there, or don't
want Claude Code's `yard` skill listed beside this client's, turn off **Include Third-Party Plugins,
Skills, and Other Configs** in Settings → Agents → Third-Party Imports. The switch covers every other
tool's plugins, skills and hooks, not Loft's alone.

**Terminal UI.** This client runs the hooks of both plugins and knows of the Agents Window's file:

- Add Claude Code's plugin, by its name `loft`, to the disabled ones in `~/.grok/config.toml`.
  `grok plugin disable loft` can't, since Grok Build didn't install it. The installation left a
  `[plugins]` section in that file, so edit that section and keep what it holds. If it has no
  `disabled` list, add one line to it:

  ```toml
  disabled = ["loft"]
  ```

  If it has one, add `"loft"` after the names already there:

  ```toml
  disabled = ["another-plugin", "loft"]
  ```

  Don't add a second `[plugins]` section or a second `disabled` list. TOML allows neither, and Grok
  Build then can't read any of the file.
- It lists the hooks of `~/.cursor/hooks.json` as ones it won't run. If you turned them on with
  `cursor_hook_entries` or `GROK_CURSOR_HOOK_ENTRIES`, they run beside the plugin's, as a caller of the
  Agents Window, and the setup command doesn't check for that. Turn them off again, or leave the file out
  of this client in `~/.grok/config.toml`. If it has no `[compat.cursor]` section, add this one:

  ```toml
  [compat.cursor]
  hooks = false
  ```

  If it has one, set `hooks` in it to `false` and keep what else it holds. Don't add a second section or a
  second `hooks`, or Grok Build can't read the file. In the Terminal UI this turns off every hook of that
  file and of a project's `.cursor/hooks.json`, not only Loft's. The Agents Window still runs them.

If you set up a hook by hand before, remove it. This names the files that run Loft's hook, in your home
and in the project you're in. After an install for the Agents Window, `~/.cursor/hooks.json` is one:

```sh
grep -rls --include='*.json' --include='*.toml' 'loft yard' ~/.cursor/hooks.json \
  ~/.cursor/plugins/local ~/.claude/settings.json ~/.grok/config.toml ~/.grok/hooks \
  .cursor/hooks.json .grok/hooks
```

#### Check that it works

- **Agents Window.** The plugin is listed in Customize with its two skills. Start a new conversation in a
  project that uses Loft and ask the agent for its Yard caller: it answers from a line that starts
  `Yard caller: --host grok-build`. A conversation that began before the hooks were installed has none.
  If the agent cannot report its caller, see [below](#when-the-agents-windows-agent-has-no-caller).
- **Terminal UI.** `grok inspect` lists `loft-grok-build-tui` as enabled and, under its hooks, no plugin
  but that one for Loft. The session shows on the Yard page once you send a prompt.

`loft yard doctor` doesn't check either plugin yet.

#### When the Agents Window's agent has no caller

An agent without its `Yard caller` line leaves Yard alone. If it tries an ID that no start recorded,
such as a stage's key, `loft yard` refuses it. Only a start gives the agent its caller. Find
`sessionStart` in the client's Execution Log first, then open a new conversation:

1. **`sessionStart` isn't there.** The client sent no start. The editor's sidebar can leave it out and
   still send prompts, tool calls and the turn's end, which don't say whose the conversation is.
   Check that `~/.cursor/hooks.json` holds Loft's hooks.
2. **It failed, or its output has no caller.** Make sure that the client can find `loft` on its search
   path, that the project uses Loft and that the conversation has one workspace root.
3. **Its output has the caller.** Loft returned the briefing. The log can't tell you whether the model
   received it. The guards judge the agent's calls either way, unless the output says that they are
   unavailable: then the start couldn't be saved, and `loft yard` can refuse the caller too.

Once the hooks are ready, open a new local conversation in the **Agents Window** and ask for the
caller again. A start can still reach the old conversation late, but don't count on it.

The log can also show failures of hooks that aren't Loft's for this client. The client imports Claude
Code's hooks from `~/.claude/settings.json`, and the editor's sidebar those of a Claude Code plugin
too, and they were written for another host. Look at where a failed hook comes from: only the entries
of `~/.cursor/hooks.json` that run `loft yard hook --provider grok-build` give the caller. A failure of
an imported hook is a matter of its own, so leave the other hooks on.

#### Turn off, update and remove

- **Agents Window.** Take the hooks out of `~/.cursor/hooks.json`, and put them back with `install`. Each
  hook the install added goes, with anything you set on it, and every other byte of the file stays. An
  event whose last hook goes keeps its list, empty, since the command can't tell whether you had one
  there. A hook that runs Loft another way is named and left:

  ```sh
  python3 loft/plugins/grok-build/user-hooks.py remove
  ```

  The skills are apart from the hooks. Remove the plugin's folder and reload the window:

  ```sh
  rm -r ~/.cursor/plugins/local/loft-grok-build
  ```

- **Terminal UI.** Turn the plugin off, with `grok plugin enable` to turn it on again, or uninstall it:

  ```sh
  grok plugin disable loft-grok-build-tui
  grok plugin uninstall loft-grok-build-tui --confirm
  ```

  Its name can stay in the `enabled` list of `~/.grok/config.toml`, where it does nothing. Take `loft`
  off the `disabled` list if you want Claude Code's plugin there again.

Neither touches the other client's plugin, Claude Code's, your other settings or any Yard Log. Start a
new session afterwards: whether one already open lets go of its hooks wasn't tried.

To update, remove the plugin and install it again from the new version: in the Terminal UI,
`grok plugin update` leaves the installed copy as it was. For the Agents Window, run `remove` from the
old checkout and `install` from the new one.

After you update from a version that didn't check callers, open a new conversation in the Agents
Window: one already open has no caller until it starts again. The events it hasn't posted yet are kept.

#### What the hooks do

Each client's hooks run `loft yard hook --provider grok-build` for the events below and no others. It reads one
hook object from standard input, or from the file `--input` names, and prints the client's own reply;
`--format json` gives the same reply as `hookOutput`.

| | Agents Window | Terminal UI |
| --- | --- | --- |
| Session | `sessionStart`, `sessionEnd` | `SessionStart`, `SessionEnd` |
| Turn | `beforeSubmitPrompt`, `stop` | `UserPromptSubmit`, `Stop`, `StopFailure`, `StopCancelled` |
| Tool call | `preToolUse`, `postToolUse`, `postToolUseFailure` | `PreToolUse`, `PostToolUse`, `PostToolUseFailure` |

- **Agents Window.** `sessionStart` gives the agent of a new conversation its Yard context, with
  the arguments that name it to `loft yard`: `--host grok-build` and the conversation's id. The
  conversation needs exactly one workspace root. A background agent gets no context, and neither
  does a hook that leaves out `is_background_agent`. Where Loft is used but Yard Log can't be read,
  the agent is told that Yard is unavailable, with its arguments. If the hook can't save where the
  conversation works, the agent is told that Yard's guards are unavailable: nothing later says whose
  the conversation is, so its calls are neither judged nor recorded, and `loft yard` can refuse its
  caller. Once `~/.yard/` can be written again, start a new conversation. A conversation that starts
  again as a background agent's, or without saying whose it is, loses its guards and its caller until
  a start says it's the main agent's. The start of a subagent of the conversation, which names the
  subagent and no other conversation, changes neither. If the hook
  can't record that, it exits 1, and later calls can still be judged as the main agent's. A damaged
  state file is repaired as the conversation starts, and the events in it that can still be read are
  kept.

  Every `loft yard` command that names a `grok-build` caller checks that the hook recorded such a start
  in the same Yard home, before it reads or changes anything. The record holds over the conversation's
  turns and in every worktree, even once the workspace it started in is gone. It ends with the
  conversation, or when the same conversation starts again without being the main agent's. Without it
  the command exits 1. A running `loft yard wait` checks the caller on each poll and before recording
  a heartbeat. If the check fails, the wait releases its lease without sending a heartbeat.
  The id counts exactly as the client gave it: another spelling is no caller, even where
  the file system takes both for one name. `loft yard continue --from` takes only a conversation whose
  start and end were both recorded, and a caller recorded as continuing any other is refused. The
  check catches a mistaken id. It doesn't prove who runs the command, so an id that a start did record
  is taken from anyone.

  The conversation's end closes its turn and returns its active tasks to open, in the workspace its
  start recorded, whatever workspace the end names. An end that names a subagent, says that it is a
  background agent's or doesn't tell whose it is settles nothing. A conversation that lost its caller
  before it ended, such as by starting again in a window with two workspaces, is settled by its end all
  the same, if its start as the main agent's was recorded. If the client never sends an end, the
  caller stays valid: Loft sets no time limit.
- **Terminal UI.** It ignores what a session start hook prints, so the hook checks the session and
  answers `{}`. The agent reads Yard Log itself, from its shell, as `--host grok-build-tui`. It
  first asks whether the working tree uses Loft:

  ```sh
  loft yard protocol --host grok-build-tui --session="${GROK_SESSION_ID:?}" --format json
  ```

  Only if that succeeds, `workingTree.usesLoft` in its result is `true` and `workingTree.onRequest` is
  absent does it read:

  ```sh
  loft yard read --host grok-build-tui --session="${GROK_SESSION_ID:?}" \
    --context --mark-read --format json
  ```

  Otherwise the agent leaves Yard alone, since a read can write files in a repository that does
  not use Loft, and where `onRequest` is `true` you have yet to ask for Yard. The briefing is `context.text` in the read's result.

  Grok Build sets `GROK_SESSION_ID` in the shell of each session, and the `:?` stops a command
  before `loft` runs where the variable is missing or empty. Keep that check in every `loft yard`
  command the agent runs: without its own id an agent has no Yard caller, and must not borrow one
  from another session, the directory or the latest start.

**On request.** Where `loft.yard` is `request`, both clients wait until you send a prompt whose first line
is exactly `Use Yard`, with nothing before or after it on that line. Until then the hooks give no
briefing, read nothing, judge nothing, start no page server and tell it nothing. The rest of the prompt
can be your task. It asks for that session alone, and Loft keeps the session's id and the time, never the
prompt. The words further down a prompt, a tool call or loading the skill ask for nothing. A session that
wrote Yard Log, and any session on a branch whose Assembly is under way, need not ask.

In the Agents Window a start that finds Yard waiting still records where the conversation works, and
gives the agent its `Yard caller` line with how you ask. After you ask, the agent reads Yard Log as that
caller. The client can send a new conversation's first prompt before its start or after it. Where it comes
first and asks, the start brings the briefing. The prompt alone gives no caller: a conversation that had no
start still needs a new one. In the Terminal UI the hook says nothing, and the agent learns from `loft yard protocol`
that Yard waits.

**Guards.** The guards judge each client's shell commands and edits as they judge any other agent's.
A refused call is denied with the reason: `permission: deny` in the Agents Window, `decision: deny` in
the Terminal UI. A breach that `loft.guards` only warns of or records lets the call go on and shows on
the page; the agent isn't told. Two refusals hold at every level. While an Assembly is paused, each tool
call of an agent that works in it is denied, but for a command that only reads Yard Log or resumes the
Assembly. A `loft yard` command that would act for another agent of the same session, or mark Yard Log
read for it, is denied too. Neither client's stop is held open, so the rules on how a turn ends
don't apply, nor do those of a plan mode, which neither client reports.

A refusal holds only where the client runs the hook and acts on its reply:

- If the hook crashes, runs out of time or exits 1, both clients let the call go on by default. The
  Terminal UI gives a permission hook 5 seconds by default. Set `failClosed` on the tool call hook, in
  `~/.cursor/hooks.json` or in the Terminal UI's installed copy of the plugin, to block the call instead.
  Until `loft` runs again it then blocks every tool call, in every project.
- The Agents Window blocks a call whose reply is malformed. That's why the hook always answers its
  `preToolUse` with `allow` or `deny`. An `allow` skips none of the client's own approvals.
- The Terminal UI lets a call go on when the reply is broken JSON, such as one cut short; `failClosed`
  blocks it. It takes a reply that starts with plain text for a success, even with `failClosed` and
  even if a denial follows the text. If you run the hook from a script of your own, make sure the
  script prints nothing else to standard output.
- A guard judges only what the client passes on whole. The Terminal UI cuts long tool inputs short
  and says so. A shell command cut short, a `git commit` too, isn't judged before it runs, since
  what's missing could change what it commits. If it then commits `spec/` together with other files,
  the commit is recorded once made, in the worktree the command ran in. A commit made by a script is
  treated the same way.
- Saving or posting activity can fail without lifting a refusal: the hook waits at most two seconds
  for both. An event it can't save by then is lost, and one it can't post waits for the next hook.

**Declared checks.** A run of a check that the agent's stage declares starts with its permitted shell
call, and ends with the exit code the client reports of that call. Without a code, or with two that
differ, the run has no end: it shows as running until the session stops or the Assembly is paused, then as
interrupted, and never as passed. The Agents Window 3.35.11 reports a command that fails without its exit
code, so a failed check has no end there. The Terminal UI reports the code either way. A command moved to
the background is finished for the client before it ends, so its run has no end either.

The end goes to the Yard Log that holds the start, even if another branch is checked out by then. If that
Yard Log can't take it yet, a later hook of the session tries again, until the session ends.

**What was tried.**

| | Agents Window 3.35.11 | Terminal UI 2.0.25 |
| --- | --- | --- |
| Tests of the real client, on macOS | The hook executor of its agent host runs each hook of `~/.cursor/hooks.json` once and no plugin's, returns the briefing with its caller, branch and revision, lets a status check go on, answers a mixed commit with a denial, and runs nothing once the hooks are removed. Its loader takes the plugin's skills, passes over a link, and leaves Claude Code's plugin out once the setting is off. Both are read from the installed application, which isn't started | The client installs, trusts, turns off and removes the plugin, runs each hook once, beside the Agents Window's file too, keeps a denied command from running, and runs `StopFailure` where a model's answer fails |
| Tried by hand, on macOS | Three new conversations in a live window, with Claude Code's Loft plugin installed and third-party imports on | A hook that times out, prints broken JSON or prints plain text |

In the live window each conversation had a session of its own. Two reported their caller and the revision
they had read, and one of those, asked for it, the branch. Yet one of the three reported no caller, though
the client's Execution Log showed that the hook had given it. The client let `git status` run and refused a
`git commit` of `spec/` with other files, which left `HEAD` and the index as they were. Both calls
were recorded as the session's activity.

Not verified: the hooks in the editor's sidebar; delivery of `PostToolUseFailure` by a live Terminal UI;
and either client on Windows and Linux. Other versions of either client may differ.

**Activity.** The page shows the session's turns and tool calls. Grok Build's own question dialogs, plans
and to-do lists aren't mirrored. Events that the page server hasn't confirmed wait for the session's next
hook. One that it can never take is dropped, and the next event says how many were. The hook keeps no
prompt, answer, tool input or result, and opens no transcript.

The Agents Window can send a conversation's first prompt before its start or after it. Until the start
nothing says whose the conversation is, so a prompt that comes before it is neither kept nor taken for the main
agent's: the page then shows the first turn's calls and its end, but no start. Every other turn has both.

**Tokens.** Each client says what a whole turn of the main agent took, and only once it ends. The page counts
that once, toward the stage and the task that are active for the agent at that moment: fresh input, cache
reads, cache writes and output. A task the agent finished earlier in the turn has none of the turn's tokens.

A page server that was down hears of the turn only later. It then finds that stage and task by the times in Yard
Log, which are exact to the second: a change made in the very second the turn ended counts as made before it.
Yard Log can't tell what was active then if Yard Log was opened or a merge was settled in between, and the turn
counts toward what is active as the page server hears of it. If the agent works in another Yard Log by then, the
turn counts in that one.

| | Agents Window | Terminal UI |
| --- | --- | --- |
| Where the counts come from | The `stop` hook itself | `agent-host/sessions/SESSION/usage.json` in Grok's home, which is `GROK_HOME` or else `~/.grok` |
| Models | One for the turn, the one the hook names | Each model with its own share |
| Number of requests | Not given | Given for each model |

Neither client tells of a single request, so the page never shows when each was made, and where the number is
unknown it says so. In an Assembly a turn is one step of its task: a turn that edited a file is shown as
changes, whatever else it did. Its time at work includes any `loft yard wait` in it. What the agent consulted
is counted, but not how much context that brought in.

Loft reads the Terminal UI's file as a turn ends, takes the one turn the hook names and changes nothing in the
file. It never opens the transcript beside it. The page shows a count as unavailable, or a turn has none at
all, where:

- Yard Client didn't serve the turn from its prompt on. That is so for a turn under way as you installed the
  hooks or asked for Yard, and for the first turn of a conversation in the Agents Window where its prompt
  comes before its start.
- The turn failed or was interrupted before the model's first answer, or it ended without the client's hook.
  A turn that you interrupt counts only where the client gives its counts under the turn's own id. In a test the
  Terminal UI 2.0.25 kept an interrupted turn as `unfinished:` instead, which doesn't count.
- The counts came after the turn's end. Loft never adds them later, nor those of a turn before.
- The client leaves a count out. Without both cache counts nothing says how much of the input was fresh, so
  that is left out too.
- A count is no whole number of tokens, or contradicts another. Of a Terminal UI turn nothing is taken then.
- The Terminal UI gives less for its models than for the whole turn. The turn's own counts are taken then, under
  an unknown model.
- The file is missing, larger than 4 MiB, reached through a link below Grok's home, or not laid out as in the
  version above.
- The client names no model, only `auto` for example. The tokens then count under an unknown model.

A subagent's tokens are never counted by themselves. None of this changes what a guard answers, and the
rest of the activity is the same without it.

Only the main agent's hooks count. The Agents Window says whether a conversation is a background
agent's only as it starts, so a conversation that started before the hooks were installed, or before the
tree used Loft, isn't guarded; start a new one. A subagent's calls are neither recorded nor judged. A
tool that runs outside the workspace is still the session's activity, and its paths are read from the
directory it runs in. A subagent that starts under the main agent's session leaves the main agent
guarded where it works.

A Terminal UI session belongs to the tree where it last started or took a prompt. If that tree doesn't
use Loft, the session is neither guarded nor recorded, whether one of its tools runs in a nested tree
that does or the session is in a separate repository nested in one. A session that was open before the
plugin was installed counts from its next prompt. If what the hook keeps of a session can't be read, its
calls are judged only in a tree where that session has written Yard Log itself.

**Tasks.** When a session ends or you interrupt its turn, the active tasks assigned to its main agent
return to open and stay assigned to it. A turn that finishes or fails leaves them active. In the
Agents Window an interrupted turn is a `stop` with the status `aborted`; the Terminal UI has an event
of its own for it, the last in the table above. An interruption that names no turn may be a late one
of an earlier turn, so it leaves a turn that has a name, and its tasks, as they are.

If the workspace or the directory a session works in is gone when a turn or the session ends, such as a
worktree that was removed or renamed, the hook settles the session where its start or last prompt was.
It closes the open turn once, posts what waits and, as the session ends or you interrupt, returns its tasks
to open in each worktree it wrote Yard Log in that's still there. The paths must still be absolute. In the
Terminal UI the directory must have been in the workspace. In the Agents Window a turn's end must name one
root, the very one where the conversation started; one that names another changes nothing.

A hook whose session, event, directory or tool call is invalid, that says two different things or that
gives a field twice, in its tool input too, exits 1 and changes nothing.

**Questions and plans.** The agent sends them to the page with `loft yard write --send` and collects the
answer with `loft yard wait --heartbeat`, run again after each `pending` result. No process keeps
running for a session between its hooks, so Yard hears of it only when it starts, when a hook posts
activity and when such a wait ends `pending`. Another main agent can take up a question once its
session hasn't been heard for 60 seconds and no wait holds it. Without `--heartbeat`, a wait doesn't
count as a sign of life. Nor does one whose heartbeat can't be saved, as where another command holds
the lock of `~/.yard/` for more than 5 seconds: it still ends `pending`, so run it again at once.

A session start joins the page server or starts one. After `loft yard stop` it leaves the server
stopped; run `loft yard start`.

Each host's sessions are kept apart, so Claude Code, Codex, both Grok Build clients and GitHub Copilot
can share a branch without sharing an agent's state, even where two sessions have the same id.

### GitHub Copilot

The `loft` plugin for GitHub Copilot brings the `loft-spec` and `yard` skills and Yard's hooks to local
sessions of the standalone Copilot CLI and of the Copilot harness in Visual Studio Code. Both run the same
runtime and share the Yard host `github-copilot`. The plugin doesn't serve Visual Studio Code's deprecated
Local harness, or remote and cloud sessions. Loft neither installs the plugin nor answers a trust question
for you, but a project you trust [can turn it on](#keep-one-set-of-copilot-hooks). It has also run in the
GitHub Copilot app for macOS, in [one kind of session](#try-the-github-copilot-app).

#### Install the Copilot plugin

Have `loft` on the search path the client gives its hooks, or in `~/.cargo/bin`, where `cargo install` puts
it (`$CARGO_HOME/bin` where that is set). An application opened from the Dock can have a shorter search path
than your terminal. On macOS and Linux the hooks need a POSIX `sh`: without one they fail, and Copilot blocks
every tool call. Then get a checkout of this repository, beside you as `loft/`, at the version
`loft --version` prints, and install the plugin with the Copilot CLI:

```sh
copilot plugin marketplace add "$PWD/loft"
copilot plugin install loft@ask-loft
```

- Copilot loads the plugin from that checkout, so keep the folder where it is. What changes in it takes
  effect in your next session.
- The Copilot harness in Visual Studio Code reads the same home, `~/.copilot`, so this installs the plugin
  for both.
- On Windows every hook of the plugin does nothing: it reads what Copilot gives it and succeeds, without
  running `loft`. Copilot keeps to its own permissions there, nothing is guarded or recorded, and the agent gets
  no briefing. The package still holds the two skills, but whether Copilot finds them there wasn't tried.
- Installing it is your consent to its hooks. On macOS and Linux they run `loft` in every project you work in.
  In a project that doesn't use Loft they guard and record nothing, but they still [check what Copilot gives
  them](#what-the-copilot-hooks-do), and a tool call whose hook fails that check is blocked. First read
  `hooks.json` and `run-loft.sh` in `loft/plugins/github-copilot/loft/com.github.copilot/hooks/`: the first holds
  all seven hooks, and the second is the script each of them runs `loft` through.
- Copilot asks whether you trust a folder before it takes the hooks and plugin settings the project itself
  holds. A headless run, `copilot -p`, takes them only with `--trust-folder`. So trusting such a project can
  turn the plugin on without your installing it.

Don't install the plugin's folder by its path: GitHub deprecated that, and Copilot would keep it under another
name beside this one.

#### Keep one set of Copilot hooks

Copilot runs the hooks of every place it reads, so a second registration gives the agent its context twice.
Each turn and tool call is still kept once.

**A hook of your own.** If you registered the hook by hand before, remove it. This names each file that
holds the command this guide gave for that, in your home and in the project you're in:

```sh
grep -rls --include='*.json' 'loft yard hook --provider github-copilot' ~/.copilot/hooks \
  ~/.copilot/settings.json .github/hooks .github/copilot .claude
```

It finds that command only as it is written here, not one with other spaces, a path before `loft` or a script
around it. If the agent still gets its briefing twice, look through the hooks in those files yourself.

**A project set up for Claude Code.** Copilot also reads a project's `.claude/settings.json`: its hooks, its
marketplaces and the plugins it turns on. Loft's marketplace offers each client its own plugin, and both
plugins are named `loft@ask-loft`. So in a folder you trust that file alone can bring Loft's plugin, with
nothing installed in your home, and where you installed it from the same checkout too, its hooks still run
once.

The project's entry for the marketplace counts before your own, and `loft init` pins it there to a release on
GitHub. Without access to GitHub both clients then ran no Loft plugin at all, though it was installed. What
they do with GitHub in reach wasn't tried, nor was a release from before this plugin, whose marketplace holds
Claude Code's alone. To be sure of what runs, say so for yourself in the project's
`.github/copilot/settings.local.json`, which counts before both. It changes nothing for anyone else, and
leaves the project's pin as Claude Code reads it. If you have that file already, add these entries to what it
holds. Keep it out of your commits.

- To run the plugin from your checkout in that project, install it as above, then give the checkout's
  absolute path:

  ```json
  {
    "extraKnownMarketplaces": {
      "ask-loft": { "source": { "source": "directory", "path": "/absolute/path/to/loft" } }
    },
    "enabledPlugins": { "loft@ask-loft": true }
  }
  ```

- To leave Loft's plugin out of that project:

  ```json
  { "enabledPlugins": { "loft@ask-loft": false } }
  ```

Trust the folder, and start a new session for either.

**Other hooks.** Other hooks in `.claude/settings.json` are yours or your project's. Copilot runs them beside
the plugin's, Claude Code goes on running them, and Loft changes none. Don't set `disableAllHooks` to silence
one: it turns off Yard's as well.

**A project's own skill.** Copilot takes a project's own skill before a plugin's of the same name, so in a
project that holds `loft-spec`, as `loft init` writes it, the agent reads that copy.

#### Check that Copilot runs the plugin

1. `copilot plugin list` names `loft@ask-loft` and doesn't call it disabled. That shows only that Copilot
   found the plugin, not that its hooks run.
2. Start a new session in a trusted project whose branch has a Yard Log, and ask the agent for its Yard
   caller. It answers from a line that starts `Yard caller: --host github-copilot`, so the hook ran and its
   briefing reached the agent. Where `loft.yard` is `request`, the agent has no caller yet: it was told that
   Yard Client waits, and says so. Send `Use Yard` as a prompt of its own, then ask for the caller.
3. The session shows on the Yard page once you send a prompt.

`loft yard doctor` doesn't check this plugin yet. If the agent has no caller, go through these in order:

1. Make sure that the client can find `loft`, that the plugin is on, that you trust the folder and that the
   project uses Loft. If the agent says that the plugin found no `loft` that serves Copilot, install or
   update `loft`, or put it where the hooks look, ahead of any other program named `loft`.
2. Send a prompt whose first line is exactly `Use Yard`.
3. Resume the session, or start a new one. A session that began before the install has none of its hooks.

#### Try the GitHub Copilot app

The plugin was tried by hand in the GitHub Copilot app 1.8.0 for macOS, with Copilot CLI 1.0.126-4. A new session
on **This computer**, in the **Current checkout** of a trusted project whose local settings turn the plugin on,
got both skills, and one briefing with its own caller, branch and revision. The page showed its turn, its tool
calls and, in a later try, its tokens.

A general chat outside the repository and a session in a new worktree had neither: the project's local settings
lie in the checkout alone, and so does a Yard Log that git ignores. Nothing else in the app was tried, such as its
menus for plugins, and other builds of the app may differ. GitHub Desktop is another application.

To use it in a local folder you trust:

1. Have `loft` where an application opened from the Dock finds it, as for the install above, and a checkout of
   this repository at the version `loft --version` prints. Read the plugin's hooks there first.
2. Put the first of the [settings for one project](#keep-one-set-of-copilot-hooks) in its
   `.github/copilot/settings.local.json`, with your checkout's absolute path.
3. In the app, connect the folder with **Open local folder**, choose **This computer** and **Current checkout**,
   and start a new session. Whether to trust the folder, if the app asks, is yours to decide.
4. In a branch that has a Yard Log, ask the agent for its Yard caller, as in the second step of the check
   above. Until it gives you one, take it that Yard doesn't run there, and that nothing is guarded or recorded.

Start a new session after each change to these settings. To leave the plugin out of the project, use the second
of them.

#### Turn off, update and remove the Copilot plugin

Turn the plugin off, in both clients. `copilot plugin enable loft` turns it on again:

```sh
copilot plugin disable loft
```

Remove it, and then its marketplace:

```sh
copilot plugin uninstall loft
copilot plugin marketplace remove ask-loft
```

Run both: `uninstall` alone only turns the plugin off, since Copilot loads it from your checkout, and
`copilot plugin list` shows it as disabled until its marketplace is removed. Your checkout stays, and
so does a line in `~/.copilot/settings.json` that has `loft@ask-loft` off. Any `computer-use` and
`browser-use` on that list are the client's own.

Neither turning it off nor removing it touches Claude Code's plugin, your other hooks or any Yard Log.
Start a new session afterwards: a session already open wasn't tried. Where a project's own settings turn
the plugin on, Copilot goes by those, and refuses `disable` there: use the `settings.local.json` above.

To update, bring the checkout and `loft` to the new version together and start a new session.

#### What the Copilot hooks do

- **Start.** A session that starts, or that you resume, gets the briefing of the branch checked out where
  it works, as `additionalContext`, with the arguments that name it to `loft yard`:
  `--host github-copilot` and the session's id. A resumed session starts from what it last read, in any
  directory of the branch. The start joins the page server or starts one, and leaves one you stopped with
  `loft yard stop` as it is. If the briefing can't be had, the agent is told only that Yard is
  unavailable.
- **Without a `loft` that fits.** Where the plugin finds no `loft` it can run, one too old to know Copilot, or
  another program named `loft`, the start tells the agent that Yard is unavailable and what you can do, in every
  project, since nothing is there to say which ones use Loft. Every other hook leaves every call to Copilot's
  own permissions, so nothing is guarded or recorded. The plugin takes the first `loft` on the search path, else
  the one in cargo's bin, and never one it would find by a relative path. Each hook first runs it as
  `loft --version`, without what Copilot sent, and goes on only if the reply is Loft's. If it isn't, the plugin
  looks for no other. A `loft` that knows Copilot and fails is another matter: see the guards.
- **On request.** Where `loft.yard` is `request`, the start says that Yard waits, how you ask, and that the
  agent works without Yard until then. Your request is recorded for that session alone: its id and the time,
  never the prompt. The session that follows a `/clear` is a new one and has to ask for itself. Copilot can
  run the start's hook and your first prompt's at almost the same time. If the agent gets both texts, you
  have asked, and the briefing is what counts.
- **`Use Yard`.** A prompt whose first line is exactly `Use Yard` gives the agent its briefing if the session
  has yet to read the branch's Yard Log, whatever `loft.yard` says. So it also helps where no start was
  heard, as in a session older than the hook, after you switch branches, and once what made Yard unavailable
  is repaired. A branch with no Yard Log yet keeps no record of a read, so there each such prompt gives the
  briefing. Once the log is read, that prompt is answered with `{}`, as every other prompt always is. If a
  briefing was read but never reached the agent, resume the session.
- **The agent's shell.** Every `loft yard` command the agent runs has to name `--host github-copilot` with
  its session, as the briefing gives them. Without `--host` a command acts for a session of Claude Code's,
  and Loft doesn't notice the mistake. Copilot sets `COPILOT_AGENT_SESSION_ID` in the shell. A command that
  names a `github-copilot` caller other than that session exits 1 before it reads or changes anything.
  Outside such a shell the caller is taken as it is named. The check catches a mistaken id; it doesn't prove
  who runs the command.
- **What is refused.** A hook with no valid `hook_event_name` or `session_id`, with a second name for
  either that disagrees, with a start of an unknown `source`, with a prompt that isn't text, or with a
  `cwd` that isn't an existing absolute directory exits 1 and changes nothing. So does one whose `cwd` lies
  outside the `COPILOT_PROJECT_DIR` Copilot sets, one whose tool call is given two different names, ids,
  inputs or results, and one that isn't JSON `loft` can read, such as a tool input nested more than 128 deep
  or text with half a surrogate pair. These checks come before Loft looks whether the project uses it, so they
  apply in every project.
- **What gets `{}`.** A session in a project that doesn't use Loft, once its hook passes those checks. A
  subagent's tool call, once its event and session are valid: its directory and its input aren't checked. Any
  other hook of a subagent, once it passes every check. An event Yard doesn't serve.

**Guards.** The guards judge the command of a `Bash` call and the file of an `Edit` or a `Write`, as they judge
any other agent's, in the branch and the directory the session works in as it makes the call. No start needs
to have been heard. A refused call is answered with `permissionDecision: deny` and the reason in
`permissionDecisionReason`, which Copilot gives the agent. Every other call is answered with `{}`, so Copilot asks
for its own permissions as ever; a breach that `loft.guards` only warns of or records shows on the page, and
the agent isn't told. Two refusals hold at every level. While an Assembly is paused, each tool call of an agent
that works in it is denied, but for a command that only reads Yard Log or resumes the Assembly. A `loft yard`
command that would act for another agent of the same session, or mark Yard Log read for it, is denied too.
Stops aren't held open, so the rules on how a turn ends don't apply, nor do those of a plan mode.

- Only the main agent is guarded. A subagent's tool calls go through unjudged, even while an Assembly is
  paused, and so does any call whose hook holds a field that names a subagent, empty or not. If a pause has
  to stop all work, stop the subagents in Copilot too.
- A `PreToolUse` hook that exits with an error blocks the call, and Copilot gives the agent no reason. A `loft`
  that is missing, can't run or is too old isn't such an error, nor is another program named `loft`. One that
  knows Copilot and fails is. If every call is blocked, the usual cause is that the session's directory is gone,
  such as a worktree that was removed. This happens in a project that doesn't use Loft too. A subagent's calls
  aren't blocked for a missing directory. Put the directory back, or start a session in one that exists. If
  neither helps, turn the plugin off, which also turns the guards off. If only one call is blocked, `loft` can't
  read its input: have the agent do it another way.
- A refusal holds only where Copilot runs the hook to its end. If the hook runs out of time, Copilot goes on to
  its own permission checks. The plugin sets no time of its own, so each hook has the 30 seconds Copilot
  gives it. Loft waits at most two seconds to save and post activity, and a failure of either lifts no
  refusal. To judge a call it reads Yard Log, which waits while another command writes there.
- Another hook can refuse a call that Loft lets through. A call that Loft refused stays refused if Copilot
  tells of it again in the same turn, whatever changed meanwhile.
- A call whose command or path is missing isn't judged by what it might have been. If a shell command the
  guards couldn't read then commits `spec/` together with other files, the commit is recorded once the
  call's result comes. If your next prompt comes first, the commit isn't recorded: Loft can't tell which turn
  made it.
- Loft reads the names the tested versions send: `Bash` with `command`, and `Edit` and `Write` with `path`.
  If another version calls a tool or a field something else, such as `file_path`, the edit isn't judged, and
  nothing says so. Nor is an edit by any other tool, such as one an MCP server adds. A paused Assembly holds
  every tool of the main agent, whatever its name.

**Activity.** The page shows the main agent's turns and tool calls. A prompt starts a turn and `Stop` ends it.
Copilot runs no hook for a turn you interrupt, so the next prompt or the session's end closes it. The end of the
session returns its active tasks to open.

If Copilot tells of a prompt again, no turn starts or ends, even once that turn has stopped, and the calls and
tokens of the turn at work stay its own. Loft tells a new prompt by its time, which has to be later than the
latest prompt's. So if your machine's clock is set back, prompts start no turn until it's past that time. A
prompt with no valid time always starts one, since nothing tells it from a new one.

If the session's directory is gone when it ends, the hook exits 1 and changes nothing: the turn stays open and
its tasks stay active. Copilot names no other directory, and Loft doesn't guess one. To close them, put the
directory back, or resume the session in another directory of its branch, and end it there. Or have another
agent take the tasks over.

A tool that fails is shown as failed. A shell command that fails isn't, because Copilot reports it as a
success. Copilot's own question dialogs, plans and to-do lists aren't mirrored. Events that the page server
hasn't confirmed wait for the session's next hook. The hook keeps no prompt, answer, tool input or result, and
opens no transcript.

**Tokens.** No Copilot hook gives a token count. The tested Copilot CLI, by itself or as the app's SDK starts
it, keeps the counts of each model request in a database, `session-store.db` in Copilot's home, which is
`COPILOT_HOME` or else `~/.copilot`. Each hook of a turn looks there for the requests the main agent has made
in it, and the page counts each once, by stage and by model: fresh input, cache reads, cache writes and
output, which includes reasoning. Loft reads the ids, times, durations, models and counts of those requests,
without your prompts, the answers or anything else in that file, and changes nothing in it. It leaves out the
requests of subagents, of earlier turns and from before Yard Client served the session, as far as it can tell.
The tested runtime of Visual Studio Code keeps no such file, so the page shows no tokens for its sessions, and
never a zero in their place.
A count the model's provider didn't give is left out as well. Another version may keep its counts in another
way, and then has none on the page. The guards and the rest of the activity work the same without them.

Some tokens can be missing, or counted in the next turn, and the page doesn't say so:

- If you interrupt a turn before Copilot's first answer, that answer's counts may still arrive in the next turn.
  Loft can't always tell whose they are, so the page may show no tokens for the turn after it, or for more than
  one after several such interruptions.
- Loft keeps nothing of a session before it serves it. If you interrupt a turn that way just before the prompt
  that asks for Yard, Loft leaves its late counts out only if Copilot recorded how long the request took and that
  shows it began before your prompt. Otherwise they may count toward the first served turn, in place of its own.
- A hook reads the database for at most a tenth of a second and never waits for it to be free. If it runs out of
  time or finds the database locked, it counts nothing, and the turn's next hook tries again.
- A hook takes up to 900 requests, and the turn's next hook takes the rest. The turn's last hook has none after
  it, so what it couldn't read, or found beyond 900, is never counted.
- At most 1,000 events wait for a page server that doesn't run. Beyond that the oldest are dropped, requests
  included.

**Declared checks.** A run of a check that the agent's stage declares starts with its permitted `Bash` call, unless
Loft can't save the session's state: the end of such a run could never be told. It ends
only if the result of that very call holds an exit code in a field of its own. No tested version gives one:
they say it in the text for the model alone, which Loft never reads as evidence. So a run shows as running until
the session stops or the Assembly is paused, then as interrupted, and never as passed or failed. A result that comes
once the next prompt has begun a turn isn't counted, since Copilot can give its id to another call. A check that a
gate needs passed has to be run by an agent of another host.

**Questions and plans.** The agent sends them to the page with `loft yard write --send` and collects the
answer with `loft yard wait --heartbeat`, run again after each `pending` result. No process keeps running for a
session between its hooks. Another main agent can take up a question once its session hasn't been heard
for 60 seconds and no wait holds it, as with Grok Build.

**What was checked.** On macOS, contracts run the committed plugin in Copilot CLI 1.0.129 and in the Copilot
runtime 2.0.12-unstable.49385676310.g5d55d6d that Visual Studio Code 1.151.1 bundles. The runtime is driven
through the SDK beside it, not through the window. In a trusted folder, with a model on the loopback
interface and no account, each contract looks for one thing: that both skills are
listed for the model, that the start's hook ran once and succeeded, that the model was given one briefing of
its own session, that a refused commit wasn't made, that a plugin turned off or removed leaves neither skill
nor hook, that a project set up for Claude Code adds no second set, that a project's shared settings bring the
plugin by themselves, that your local settings leave it out or take it from your checkout beside the pin
`loft` writes, that the agent is told of a missing or old `loft` and goes on, that it is told where Yard
Client waits, and that the CLI's model requests are each counted once, where Visual Studio Code's runtime has
no counts to give.

Another contract runs Copilot CLI 1.0.126-4 as a separate process, started by the SDK in the macOS GitHub
Copilot app 1.8.0, which declares that version. It takes the plugin from the project's `settings.local.json`
and looks for the same things, but for the `copilot plugin` commands, an old `loft` and shared settings alone.
An install made with that same CLI added no second set. It also looks for an edit and a new file that were let
through and one that was refused, for one briefing once `Use Yard` was sent, for the turn and the calls that
Yard keeps with none of their words, and for a question answered on the page while the agent waited in its
shell. These sessions ran without the app's window.
[Changing a plugin](contributing/plugins.md#github-copilot) says how to run both. One kind of session was tried
by hand [in the app itself](#try-the-github-copilot-app).

A denial of an edit and of a new file, a hook that ran out of time and a command that failed were seen in
Copilot CLI 1.0.129 and in Visual Studio Code's runtime before there was a plugin. `PostToolUseFailure` wasn't
seen: its fields are those of the runtime's own types. GitHub documents `additionalContext` for a start alone,
and says that what a command prints for a prompt is dropped. The tested versions gave it to the model, and one
that doesn't leaves the agent of a session that asked without its briefing until the session starts again.

Not tried: the Visual Studio Code window, with its list of plugins and its trust question; its deprecated Local
harness; remote and cloud sessions; other kinds of session in the GitHub Copilot app; other versions; Linux; the
hooks on Windows; a folder you don't trust; and a marketplace or a pinned release fetched from GitHub.

#### The JSON form

With `--format json`, `loft yard hook` prints its reply as `hookOutput` in a `loft-yard-hook/2` document,
for Grok Build too. Version 2 adds Copilot's two replies to those of version 1, `additionalContext` and
`permissionDecision` with `permissionDecisionReason`. The others are unchanged, and no reply mixes the two
hosts' fields. A reader that checks for `loft-yard-hook/1` must accept version 2. What the hook prints without `--format json` is the native
reply, as before.

## Several agents on one stage

A task can be assigned to another agent while staying in its stage: a main agent delegates its
tasks to subagents, which work in its stage without owning it. The stage's owner or the task's
current assignee can reassign or release it, and a worker can claim an unassigned task for
itself. The agent binds its native task to the Yard task: with `metadata.yardTask` in Claude
Code, and with a `[yard:TASK-ID]` prefix on a Codex plan step.

An agent's end never marks its work done. Its active tasks return to open, still assigned, for
the stage's owner to review. The page shows each task's assignee apart from the stage's owner,
and each attempt at it as a bar of its own, without counting overlapping time twice.

## Children that T3 Code starts

In T3 Code, an agent can hand work to a child with the tool `delegate_task`, in the same host or in
another. The child runs in a session of its own, and Yard treats it as a subagent of the agent that
launched it: while it has no stage of its own, its tokens, its turns and its tasks go to its
launcher's stage. Neither the child nor its launcher has to do anything for that, and a child in plan
mode is no different. A child that opens a stage, or takes up a task, counts there.

The page lists the child under its launcher by the role it was given, or as `delegate`, and names the
launcher on its mark. It says `launcher not known` where Yard didn't hear the launch, as for an
agent whose host runs no Yard adapter, a child on another machine or a thread that an agent opened by
itself.

Codex doesn't always say which of its agents made a call while subagents run. Yard then takes the main
agent for the launcher, so a child that a Codex subagent started can stand under its main agent.

To link the two, Yard keeps a digest of the task on your machine as the launcher makes the call, never
its words, and matches it with the first prompt of the child. It forgets a launch that no child took up
after 24 hours.

Yard keeps no prompts of a session that waits, where `loft.yard` is `request`, or of one in a
repository that doesn't use Loft, so it can't tell such a session's first prompt from a later one. A
later prompt that repeats the exact task of a launch no child has taken up yet, such as `/review`, is
taken for the child's.

A child in a repository that doesn't use Loft is linked only where its launcher made the call in the
same git worktree, or in the same directory. Yard doesn't link one that runs there in Grok Build's
Agents Window, which doesn't say in a prompt which agent it is for.

## Where Yard Log lives

Yard Log is YAML under `.yard/<branch>/`, committed with the work, so a reviewer can read how the
branch was done. A repository that keeps its plans off git ignores `.yard/`. The agent closes
the branch's Yard Log before the merge. `loft merge-driver --install` makes git merge two copies
of a Yard Log record by record.

What belongs to the machine rather than the branch lives in `~/.yard/`: the page server's
address, the trees it serves, each session's events, the revision each agent last read, the
sessions that continue others, the T3 Code children linked to their launchers and the control
token. `LOFT_YARD_HOME`, set to an absolute
directory, keeps them there instead, so a `loft` under development runs a page server and
session records of its own beside an installed one; a relative or empty value is ignored.
