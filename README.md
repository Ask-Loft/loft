# Loft

**Turn agent speed into team speed.**

Loft is multiplayer agentic development, open source. Product, architecture, engineering and QA
build each change together with their agents, in sync on one spec in your repository.

- **Open source**, Apache-2.0, with no server to set up.
- **Works with Claude Code and Codex**, through a plugin for each. Local plugins for
  [Grok Build](docs/yard.md#grok-build) and [GitHub Copilot](docs/yard.md#github-copilot) come in the
  repository.
- **Your spec and your record stay in your repository**, versioned with your code.

```sh
claude plugin marketplace add Ask-Loft/loft
claude plugin install loft@ask-loft
```

Then give your agent one request: [Get started](#get-started) has it, and Codex's commands.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Ask-Loft/loft/main/docs/images/yard-overview-dark.png">
  <img alt="The Yard page: a branch in the middle of its build, with its stages, the tasks done and the one in progress, and in the sidebar the question and the approval that wait on you" src="https://raw.githubusercontent.com/Ask-Loft/loft/main/docs/images/yard-overview-light.png">
</picture>

## Everyone works alone with an agent

Agents made each developer fast. Each agent fills the gaps its own way, and the team first meets
at the pull request. That is where the speed goes.

Loft keeps three things in sync across every person and every agent, and each one ends a
bottleneck:

| | Ends | What the team shares |
| --- | --- | --- |
| **One agreement** | The rework loop | A structured spec of features, requirements, acceptance criteria and decisions, in `spec/`. The team approves each change to it, and by default the plugin refuses the agent's code edits until it is approved. Every agent builds from it. |
| **One record** | The late surprise | Each branch's Yard Log, committed with the work in `.yard/`, keeps every question, answer, plan and approval. Pull a teammate's branch and your agent already knows what was decided and why. |
| **One proof** | The review queue | Each acceptance criterion links to the tests that prove it, in `loft.trace.yaml`. Review starts from what was agreed and what proved it, then reads the diff. |

### Three ways to build with agents

Sharing a chat is not the same as working in sync. Loft syncs the team in the spec, before the
code is written.

| | Solo agents | Shared sessions | Loft |
| --- | --- | --- | --- |
| **Where the team syncs** | At the pull request, after the code | In a chat session | In the spec, before the code |
| **Who is in the loop** | Engineers | Engineers | Product, architecture, engineering, QA |
| **What agents build from** | Each prompt | The context of the session | One approved spec |
| **When decisions happen** | During review | During the session | At a gate, before the code |
| **What review reads** | The diff | The diff | Proof for each criterion |
| **Where it lives** | In chat history | In the product of one vendor | In your repository |

## Get started

Your agent sets Loft up and starts the first change with you: it asks what the code does not tell
it, and sends each change for your approval before it is committed.

### 1. Add Loft to your coding agent

The plugin brings the skills that write a spec and keep each branch's record, and the Yard, the
page where you answer your agent and approve its work. In your terminal:

**Claude Code**

```sh
claude plugin marketplace add Ask-Loft/loft
claude plugin install loft@ask-loft
```

**Codex**

```sh
codex plugin marketplace add Ask-Loft/loft
codex plugin add loft@ask-loft
```

Then, in Codex, trust its hooks in `/hooks`.

### 2. Give it one request

| You specify | Where to paste the request |
| --- | --- |
| **A product in a repository**: what its code builds. Your agent drafts the spec from the code, tests and documentation. | Into your agent, in that repository. |
| **A new idea**: something you want to build, before any code. | Into your agent, anywhere. The code can come later. |

For a product in a repository:

```text
Install the loft command line and set up Loft in this repository. Then write the spec of what it builds: ask me what the code does not tell you, and send each change to spec/ for my approval.
```

For a new idea:

```text
Install the loft command line and set up Loft in a new folder for an idea of mine, with git init there first. Then interview me about what I want to build, agree the order with me, and specify it before any code.
```

Setting up runs `loft init`, registers Loft's merge driver for the clone, and commits the skill
and settings, so everyone who works on the project gets them too. Then start a new agent session
in that repository, or in the new idea's folder: the plugin loads the Yard as a session starts
there, and every approval after that goes through it.

### 3. Publish it to hosted Loft (optional)

[Start free with GitHub](https://askloft.ai) and create an
organization. Its front page gives you the request that connects this spec to it and publishes
it. On the free plan, what you publish is public.

### By hand

Prefer to run each command yourself? From crates.io, with Rust 1.97 or newer:

```sh
cargo install --locked loft-cli
loft init                     # an empty spec here, and the agent skill beside it
loft merge-driver --install   # Loft's merge driver for spec/ and .yard/, in this clone
```

In a project that uses npm, the prebuilt binary runs through `npx`, and git needs that command to
start the merge driver:

```sh
npm install --save-dev @ask-loft/loft
npx --no-install loft init
npx --no-install loft merge-driver --install --command "npx --no-install loft"
```

Inside a Claude Code session, `/plugin marketplace add Ask-Loft/loft`, then
`/plugin install loft@ask-loft`, adds the plugin. The commands are in
[docs/commands.md](docs/commands.md).

Found a problem? [Open a GitHub issue](https://github.com/Ask-Loft/loft/issues) with the version
(`loft --version`) and a small example.

## Agree, build, prove

You talk; the agent writes. Each step starts with something you might say, and the agent waits
for a person at each gate.

### Agree: what to build, in the team's words

1. **Specify.** "Specify a booking system for small venues." For an existing codebase: "Write
   the spec of what this service does." The agent asks rather than guesses, proposes an outline
   before writing a single criterion, writes `spec/`, and runs `loft fmt` and `loft check` until
   both pass.
2. **Approve the spec change.** Each change to `spec/` comes to you for approval before it is
   committed, drawn on the Yard page. Approve it, or reject it with what to change. Until it is
   approved, the plugin refuses the agent's code edits, at its default level.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Ask-Loft/loft/main/docs/images/spec-change-dark.png">
     <img alt="A change to spec/ drawn on the Yard page: a new Feature with its Requirements and criteria marked new, one criterion marked changed, and beneath it the approval that waits on you" src="https://raw.githubusercontent.com/Ask-Loft/loft/main/docs/images/spec-change-light.png">
   </picture>

### Build: only what was approved

3. **Approve the plan.** The agent works out the build from the criteria you approved: which
   criteria each step meets and which tests will show it. You approve the plan before the build
   starts.
4. **Watch the build.** The agent works test-first, step by step. Its tasks, the questions it
   still has and, where your agent reports them, the tokens each step takes show up live on the
   Yard page.

### Prove: each criterion, by test

5. **Review from the proof.** The agent links each test to the criterion it proves, and
   `loft reconcile` checks every link, so a criterion that changes later marks its tests for
   review. Read what was agreed and what proved it, then the diff. "Render the spec" gives you
   `docs/spec.md` to read as a document.
6. **Publish.** "Merge and publish." On `main`, `loft publish` gives the new nodes their labels
   (`RQ-12`, `AC-40`) and writes the lock that makes this state the agreed spec. CI checks it
   with `loft verify`.

A person approves at every gate; building alone, you hold them all. Nothing is merged, pushed or
published until a person says so.

Why not edit the YAML yourself? A change rarely stays in one place: a reworded rule, a split
Requirement or a new decision touches criteria, edges and citations elsewhere. The agent follows
them, and `loft check` catches what it misses. A hand edit is held to the same checks, which
suits a typo, not a feature.

## On your own, then as a team

| | Open source | Hosted Loft |
| --- | --- | --- |
| **What it is** | This repository: free under Apache-2.0, with no server | Open to sign up, and free for public specs |
| **Who is in sync** | Your team, through git: each branch carries its spec change and its record. Building alone, you hold every gate | Product managers, architects, engineers and QA, each with their own agent, and roles hold the gates |
| **What it keeps** | The spec, the record and the proof, in your repository | Every team's specs, the record of who decided what, and each release held to its spec in production |
| **Across teams** | Interfaces within your own spec | Teams build on one another's Interfaces |

To connect a spec, say: "Connect this spec to our Loft server at <host>, organization
<organization-slug>." The agent runs `loft remote set` with the document's address on that
server, `https://<host>/loft/t/<organization-slug>/api/v2/documents/<documentKey>/remote`, taking
`<documentKey>` from `spec/loftspec.yaml`. The command signs you in, brings over what the
repository has already published, and records the remote in `spec/loftspec.yaml` for every
clone. From then on, "publish" works from any branch, the server gives the labels, and when
someone else has published first, `loft pull` brings your tree up to date. More in
[docs/publishing.md](docs/publishing.md#connected-documents).

## Coming from OpenSpec?

Keep the habit. OpenSpec serves one builder and one agent; Loft adds the team: gates before the
code, a record of each decision and proof for each criterion. Your OpenSpec specs import into Loft,
so the team keeps what it has written. The import writes a new `spec/`, so give your agent this
request in place of the setup request:

```text
Install the loft command line, import our OpenSpec specs into Loft, and adopt them.
```

The agent reads what the import found, gives each Feature its Components, rewrites the
criteria, links the tests, and keeps an OpenSpec copy up to date while the team switches.

| Command | What it does |
| --- | --- |
| `loft import openspec [<dir>]` | Converts the main specs of the OpenSpec project in `<dir>`, `openspec/` by default, into `spec/` |
| `loft render --openspec <dir>` | Writes the spec back out as OpenSpec main specs |

## It stays yours

Loft sits between your people and your agents. It adds files to your repository and nothing your
team cannot read.

| | |
| --- | --- |
| **Open source** | Loft's own code, the spec format, the plugins and the Yard, is Apache-2.0; what it vendors keeps its own license. |
| **In your repository** | The spec lives in `spec/` and the record in `.yard/`, versioned with your code. |
| **With your agents** | Claude Code and Codex, under your own accounts and their data terms. The spec belongs to neither. |
| **Telemetry you can switch off** | What `loft` sends, and how to switch it off, is [below](#telemetry-and-the-update-check). |

### Telemetry and the update check

`loft` sends one small event at the end of most commands: which command ran, how it ended and
how long it took, with random tokens and never your spec, code, paths or names. It also checks
GitHub for a newer release at most once a day. It tells you before the first event leaves your
machine. The Claude Code plugin runs `loft` with both off.

| To | Run or set |
| --- | --- |
| switch telemetry off | `loft telemetry off`, or `LOFT_TELEMETRY=off` |
| switch the update check off | `loft update-check off`, or `LOFT_UPDATE_CHECK=off` |

[docs/telemetry.md](docs/telemetry.md) shows an event, every field and how long events are kept.

## The Yard

The Yard is the review page, at <http://127.0.0.1:7411/>. It shows every branch's Yard Log on
your machine, live, and what waits on you comes first. In Claude Code, answer there or in Claude
Code's own dialog: whichever you answer first counts, and the other closes. In Codex, answer on the
page. Each branch's Yard Log is committed with its work, so a teammate who pulls the branch, and their agent, see how
it was planned, what was asked and what was decided. More in [docs/yard.md](docs/yard.md).

## More

| Page | What it covers |
| --- | --- |
| [Yard](docs/yard.md) | The page, answering, Claude Code and Codex, several agents on one stage |
| [Commands](docs/commands.md) | The `loft` commands, the agent skill, exit codes and JSON output |
| [Publishing and merging](docs/publishing.md) | Labels and the lock, connecting to a Loft server, the merge driver, two publishes that meet |
| [Tracing](docs/tracing.md) | Linking tests to criteria with `loft.trace.yaml` and `loft reconcile` |
| [Telemetry](docs/telemetry.md) | What `loft` sends, the update check, and how to switch both off |
| [The Format](spec/) | The Loft Specification Format's own spec, written in the Format |
| [Contributing](CONTRIBUTING.md) | Building, testing and the Software Plant; [AGENTS.md](AGENTS.md) is the full guide |

Changes are in [CHANGELOG.md](CHANGELOG.md), and security reports go by [SECURITY.md](SECURITY.md).

## The repository

- `crates/loftspec` and `crates/loftspec-store`: the Format (document model, identity, canonical
  bytes, hashing, merging, publishing) and its stores.
- `crates/yardlog` and `crates/yardlog-store`: Yard Log's model and its store.
- `crates/loft-common` and `crates/loft-ports`: what both share, without and with I/O.
- `crates/loft-cli`: the `loft` binary, the agent skills' sources and the Yard page.
- `crates/software-plant`: simulators of the systems Loft depends on, for tests only.
- `plugins/`: the Claude Code, Codex, Grok Build and GitHub Copilot plugins.

## License

Apache-2.0: [LICENSE](LICENSE) and [NOTICE](NOTICE).
