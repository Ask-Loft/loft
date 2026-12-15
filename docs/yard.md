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

## The page

The plugin keeps one page server running for the machine, at <http://127.0.0.1:7411/>. Every
session on the machine shares it, whatever its repository or worktree. A `loft yard` command run in a worktree adds that worktree to the page too, so a
session that runs `loft` without the plugin's mod, such as one an agent host starts in a worktree
of its own, is on the page. If the page says that it does not serve a worktree, run
`loft yard serve --join --tree <worktree>` on the machine to add it.

By default the page server listens on `127.0.0.1` alone, so only this machine opens the page. To
open it from another device, such as a phone in your tailnet, name the addresses it listens on as
well in the plugin's `yardListen` setting, such as your tailnet address, and open `http://<that
address>:7411/` there; the setting takes effect when the next session starts. Anyone who reaches a
named address can read every Yard Log the page serves and answer for you, an answer the agent takes
as your word, so name a tailnet address rather than `0.0.0.0`, which opens the page on every
network, a coffee shop's included. Run by hand, `loft yard serve --listen <address>` does the same,
`--listen` given once for each address; it replaces a running page server of its version that
listens on other addresses, and so does each Claude Code session whose `yardListen` is not empty
when it starts, so keep `yardListen` and a page server you start by hand to the same addresses. A
page server of a newer `loft` is never replaced, and a Claude Code session replaces one only within
its first 30 seconds. A session whose `yardListen` is empty, such as a reviewer started with
`claude -p --setting-sources project`, joins the running page server and never narrows it. Where no
page server runs, the one the plugin or the Codex watch starts again listens where the last one
listened, so a session started before you narrowed `yardListen` never opens the page wider again;
those addresses hold across restarts until a session whose `yardListen` is not empty starts or you
run `loft yard serve` with other ones, so emptying `yardListen` closes nothing by itself: run `loft
yard serve` once without `--listen` to close the page to other devices. Name `0.0.0.0` for every
address: `::` and `::ffff:0.0.0.0` are refused, since on Windows `::` would leave `127.0.0.1`
unreached. `yardListen` needs a `loft` of the yard protocol 4 or later; with an older one the
plugin says so once and the page opens on this machine alone. An address the machine does not have
yet, such as a tailnet address before the VPN is up, is taken within seconds of appearing.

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
Assembly in your own words; in Codex, name `$loft:yard` in a prompt. From then on that session has
its briefing, its tools and its page, and so has the one that continues it after `/clear`. A
session that kept Yard Log before, and any session on a branch whose Assembly is under way, need
not ask. `git config --unset loft.yard` goes back to the rule above.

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
Codex owns. It sends a heartbeat every five seconds, restarts the page server if it stops and
keeps at most 1,000 queued events. A watch lasts at most 24 hours, and later activity starts
another. Codex gives the plugin no setting, so a page server the watch starts listens where the
last one listened, on `127.0.0.1` alone where none did; to open the page on another device, start
one with `loft yard serve --listen` before Codex does, and the watch keeps to it, until a Claude
Code session whose `yardListen` names other addresses starts; run `loft yard serve` once without
`--listen` to close it again. This works in local Codex sessions only, not with cloud
orchestration.

Two things need a Codex app server already running on the machine, which the watch reaches over
its Unix-domain socket, `$CODEX_HOME/app-server-control/app-server-control.sock` (`~/.codex`
where `CODEX_HOME` is not set); the watch starts no Codex process and changes no setting:

- **Token usage.** The watch observes the tokens of each request of an identified turn: fresh
  input, cached input and output. Without the app server, or across a gap in observing it,
  usage stays unavailable or partial; reconnecting imports no earlier totals.
- **Decision notifications.** Once every question, approval and plan of a submission is
  answered on the page, the watch tells the session's loaded thread, so the agent may end its
  turn after asking and go on when you decide. The session's context tells the agent whether
  notifications reach it; where they don't, it waits for the answer instead. Interrupting the
  agent or ending the session stops them until your next prompt.

Codex offers a plugin no command of its own, so the skill `$loft:yard-page` stands in for
`/yard-pane`: the agent runs `loft yard page` and gives you the Yard page's address at the
session's branch. Where the page server is not running, or runs but does not serve the
worktree yet, it says so instead, and the agent starts nothing.

`loft yard codex watch --app-server-socket ABSOLUTE_PATH` observes another local socket. The
plugin's hooks use the default; to use another, change the `watch` commands in the installed
plugin's `hooks/hooks.json` and review the hooks again in `/hooks`.

The Codex adapter differs from Claude Code's:

- Codex's own dialogs are not synchronized with the page.
- A successful `update_plan` mirrors its steps as tasks of the agent's working stage.
- Native hooks carry no token counters, so usage comes only from the app server, and tool
  activity whose subagent is ambiguous is left out.
- No transcript is parsed.

Each host's sessions are kept apart, so Claude Code and Codex can share a branch without sharing
an agent's state.

## Several agents on one stage

A task can be assigned to another agent while staying in its stage: a main agent delegates its
tasks to subagents, which work in its stage without owning it. The stage's owner or the task's
current assignee can reassign or release it, and a worker can claim an unassigned task for
itself. The agent binds its native task to the Yard task: with `metadata.yardTask` in Claude
Code, and with a `[yard:TASK-ID]` prefix on a Codex plan step.

An agent's end never marks its work done. Its active tasks return to open, still assigned, for
the stage's owner to review. The page shows each task's assignee apart from the stage's owner,
and each attempt at it as a bar of its own, without counting overlapping time twice.

## Where Yard Log lives

Yard Log is YAML under `.yard/<branch>/`, committed with the work, so a reviewer can read how the
branch was done. A repository that keeps its plans off git ignores `.yard/`. The agent closes
the branch's Yard Log before the merge. `loft merge-driver --install` makes git merge two copies
of a Yard Log record by record.

What belongs to the machine rather than the branch lives in `~/.yard/`: the page server's
address, the trees it serves, each session's events, the revision each agent last read, the
sessions that continue others and the control token. `LOFT_YARD_HOME`, set to an absolute
directory, keeps them there instead, so a `loft` under development runs a page server and
session records of its own beside an installed one; a relative or empty value is ignored.
