---
name: assembly
description: Start an Assembly and take it along its line, from Intent through Specify, Build and QA to Ship, in a repository that uses Loft, one that holds `spec/loftspec.yaml`, `loft.lock.json` or a Yard Log under `.yard/`. Use when the person invokes this skill or asks for an Assembly in words such as "start an assembly", "new assembly", "make this an assembly" or "take this through the line", and while you work on an Assembly's branch. It does not apply in any other repository.
---

# Assemblies

An Assembly is one piece of work taken along a line of stations, from the first discussion of
it to its merge. It lives in its branch's Yard Log, which the `yard` skill governs as on any
branch; this skill says what the line asks of you at each station. The host adaptation below
names the operation that starts an Assembly.

## Start it at once

When the person asks for an Assembly, start it at once, before you study the work or ask about it:

1. Cut the Assembly's branch from the branch you are on with `git switch -c <branch>`, which
   keeps any uncommitted work in the working tree. Name the branch as the repository names its
   branches: follow the names of its recent branches, such as `feat/<topic>`.
2. Start the Assembly on that branch, with the name the person gave it or a short one of your
   own. The start opens the branch's Yard Log as the Assembly's, with one stage for each station
   and Intent active.
3. Give the person the Assembly's name, the short form of its key and the address of the page
   opened on it.

A branch that already has a Yard Log cannot hold an Assembly, and neither can a detached HEAD:
cut a branch of its own for it.

The start records the branch the Assembly is merged into, its base branch, as git tells it. Where
the start is refused for a base branch the repository lacks, start it again naming as its `base`
the branch you cut the Assembly's branch from.

## The line

The line `greenfield` has five stations, each a stage of Yard Log whose id is the station's:

| Station | What you do there | Its gate |
| --- | --- | --- |
| Intent (`order`) | Interview the person and write the intent. | Ends with `intent-agreed`. |
| Specify (`specify`) | Write the spec diff. | Ends with `spec-approved`. |
| Build (`build`) | Plan the work as tasks, then build it. | Opens with `plan-approved`. |
| QA (`qa`) | Run the checks and prove the work. | None. |
| Ship (`ship`) | Open the pull request and see it merged. | Opens with `ship-approved`. |

Write each stage you open under the station it belongs to: give it that station's id as its
`station`, and it goes after the stages of that station.

## Wait at each gate

Only the person passes a gate. Send what the gate judges as the `approval`, or for Build the
`plan`, whose `gate` names it, and wait for the person's answer before the work goes on. Wait for
each gate, even for a spec diff that changes nothing.

Wait for the person only at a gate. Where no gate stands before the next station, go on to it
without asking once the work of your station is done.

A rejection names the station to work in next. Go back to that station's stage, revise the work
there, and send it again.

The Assembly leaves its station only once nothing you sent waits on the person. A gate they pass,
or answers that send it back, move it once they have answered or decided every block you sent;
until then no stage of a later station is made active and no return is recorded. Where a block
you sent no longer matters, withdraw its submission: the Assembly then moves as the person's
answers ask. A gate that ends a station moves the stages by itself: once the Assembly moves on,
it marks that station's stage `done` and makes the next station's stage `active`, for the agent
that sent the gate's block. Write neither. A gate that opens a station leaves them as they are.

## Give each record what the line needs

`loft` refuses a record the line could not go on from: it names what is missing and changes
nothing. Write each with what it needs the first time:

| What you write | What it is refused without |
| --- | --- |
| The intent: an `approval` of `order` | The `gate` `intent-agreed`, its `markdown`, its `size`, and `aims` with at least one `aim`. Each aim and each thing in `leavesOut` gives its `because`. |
| The spec diff: an `approval` of `specify` | The `gate` `spec-approved`, `answers` with one entry for each point of the intent, a decision behind each node that meets no point, and before it in its stage a `spec-change` view of the tree's state root. Its `markdown` is refused. |
| The plan: the `plan` of `build` | The `gate` `plan-approved`, its `markdown`, and a task of `build` that is open and names what it `serves`, in the same batch or before it. |
| The ship request: an `approval` of `ship` | The `gate` `ship-approved`, its `markdown`, a check declared at QA, every check passing at its last run in this visit to QA, a `trace` view recorded in this visit, and no open issue. |
| A `task` of `build` | `serves`, the keys of the spec nodes it serves. A task of another station may leave it out. |
| A `task` you drop | `reason`, why it is dropped. |
| A `decision` | `takenBy`, and `bearsOn`, the keys of the spec nodes it bears on. One the person took, and any decision at Intent, may leave `bearsOn` out. |
| The pull request | Its address, its number and its state, `open`, `closed` or `merged`; while it is open the commit you pushed, and once merged its merge commit. |

- Take the stations in turn: a stage of a station past the next one is not made active, and a gate's
  block is sent only once the Assembly has come to that gate. Nothing ships without QA.
- Make every task of the plan done, or drop it, before you make a stage of QA active:
  a task left open or active keeps the Assembly at Build.

## Start each station from its brief

End your turn when the Assembly moves on to a new cycle: once the gate that ends your station
passes, once you make active a stage of the next station, and once it is sent back.
End that turn as a hand-off: say in one line which station comes next, and ask the person nothing,
since the next station starts by itself from its brief. The brief gives what the station takes
from the stations before it and nothing else of them. Work at a station from its brief, and
read earlier stations in Yard Log only where the work needs them.

## Follow the base

`loft` reads the base branch as git last fetched it, and fetches nothing. Fetch the base at the
start of each station and after each task ends. Rebase onto a moved base at Intent before you send
the intent, and at Build between two tasks, never while a task is active. Ask the person first
where the move changes what was agreed at Build, or touches the Assembly at Specify, QA and Ship.
Read [`references/following-the-base.md`](references/following-the-base.md) as each station
starts, and before every rebase.

## Split features

Work of size L or XL is split into sub-assemblies that merge into the base one by one. Each
delivers a part of the feature, which stays unavailable to the system's users until the main
Assembly, the one whose intent holds the split, ships. Read
[`references/split-features.md`](references/split-features.md) where the size is L or XL or the
person asks for a split, and at each station of a main Assembly or of a sub-assembly.

## Draw it, then say the rest

The person reads what you send on the page, which draws Mermaid, and a drawing is read faster than
the prose it replaces. Draw whatever has one of these shapes in a `mermaid` block:

| What you describe | Draw it as |
| --- | --- |
| The states of a thing, and what moves it from one to the next | `stateDiagram-v2` |
| The steps of a flow and where it branches, or what depends on what | `flowchart` |
| Who calls whom, in what order | `sequenceDiagram` |
| Cases, options, or before and after, compared | a Markdown table |

- Draw in the intent, the plan and the ship request wherever they describe such a shape, and in a
  question's `context` where the choice turns on one.
- Put the diagram right after the opening words. Write nothing the diagram already says: keep the
  words to the reasons, the limits and what is left out.
- Give one diagram one subject and at most about twelve boxes, named in the words of the
  specification. Mark in it what is new or changed.
- Work with none of these shapes, such as a reworded message, needs no diagram.

## Intent

At Intent you learn what the work is and why, and write the intent. Change nothing under `spec/`.

- Record the person's request first, as a `note` of the `order` stage titled "The request", in
  their own words and nothing else.
- Study the code and the specification before you ask, so that you ask only what they leave open.
- Ask each question of Intent as a `question` of the `order` stage.
- Settle why the work is wanted before how it is done. Where the person named no problem, or not
  what the problem costs the product's users, ask them, with the reasons you think likely as the
  options: each a whole reason they could take as it stands.
- A reason only you have given, in a note, a mock-up or an option, is a guess until the person
  confirms it: to pick an option confirms the choice, not your reason for it. Confirm all such
  reasons in one `question`, its `context` a table of each aim, and each thing left out, beside the
  reason you propose, so that the person takes them all or corrects any.
- Size the work before you send the intent. Estimate from the specification and the code the
  Features, Requirements and criteria the work changes, the parts of the code it touches and the
  tasks it takes. A part is the first two segments of a changed file's path, such as
  `src/billing`; the folder at the top of the tree for a file directly in one, such as `docs`; and
  the top of the tree, once, for the files that lie there; leaving out `spec/` and `.yard/`. Size
  the work by that reach with the operation the host adaptation below names, and give the intent
  the size as it comes, in its `size`.
- Where the size is L or XL, propose in the intent a split into sub-assemblies, each with the aims
  it meets and its own size, as [`references/split-features.md`](references/split-features.md)
  says. Split work of any size where the person asks for it. The person approves or changes the
  split with the intent.
- Fetch the base, and rebase onto it where it moved, before you send the intent.
- Once nothing is open, send the intent as the `approval` of the `order` stage that serves the gate
  `intent-agreed`.
- An agreed intent changes only once the person sends the Assembly back to Intent.

### The intent

The specification, the build and the checks are later held to the intent, so it says what the work
must achieve and not how the product achieves it:

- Its `markdown` says why the work is done: the problem, who has it, and what they can do or see
  once it is solved. Open with it, in at most 60 words, in the present tense, as things stand before
  the work. A sentence that says only what is built does not belong there.
- `aims` holds what the work achieves, each `aim` with its `because`. Write each aim so that looking
  at the finished work tells whether it is met: "no longer looks like X" and "half as bright as
  now" do not. Name every choice the person made, in the words they chose it by, and no detail they
  did not choose.
- A `because` says in at most 20 words why the problem is not solved without the aim. Where the
  person, asked for the reason, gave none but that they prefer it, write "The person's choice." An
  aim whose reason nobody can give does not belong in the intent.
- `keeps` lists what a reader could fear the work changes and it must not, one sentence for each.
- `leavesOut` holds what a reader could expect of the work and it does not do: each `what` with its
  `because`.

`loft` numbers the aims and then what the work keeps, and Specify answers each by its number.

Write the intent, and Specify's answer to it, for a reader who comes to the work a year from now and
knows nothing of how they were written. Write about the product and its users: tell no history of the
work, such as what was rejected or reworded, say no word to the reader and name no next step.

## Specify

At Specify you write the spec diff: the change to `spec/` that the agreed intent asks for. Follow
the `yard` skill's spec gate, with what the line adds:

- Find the blast radius before you write the change: name the existing nodes the work changes or
  removes, and each decision it supersedes or retires.
- Ask each corner case as a `question` of the `specify` stage, and record each decision with the
  spec nodes it bears on, in its `bearsOn`. A case in which a point of the intent would not hold,
  such as a link shared before the change, is never yours to decide.
- Turn each aim into the obligations it holds, and write one Requirement for each. An aim's words
  are not a Requirement's statement: "outlines are solid, in muted colors" is one aim and two
  Requirements.
- Hold the change against the intent before you send it, point by point: against its words, against
  an aim's reason, and against what must stay. Where `spec/` would let the finished work meet the
  words and miss the reason, or does not state something the intent asks for, it has a gap: close
  it in `spec/`, or ask the person. Never only mention it.
- Before you send it, have a subagent that did not write the change review it by the `loft-spec`
  skill's `references/reviewing.md` and `references/writing-rules.md`, and fix what the review finds.
  Give it the branch the Assembly is merged into, as the base, and the agreed intent, and no judgment
  of your own on the change: you read past the faults of what you wrote. The review is read-only.
- Once the change passes the checks, record the `spec-change` view at the tree's state root, with no
  `note`, and then send the spec diff as the `approval` of the `specify` stage that serves the gate
  `spec-approved`, right after the view. An approval of `spec-approved` with no `spec-change` view
  of the tree's state root before it in its stage is refused.
- Where the specification already holds what the agreed intent asks for, change nothing under
  `spec/`, and still record the `spec-change` view and send the `approval` that serves
  `spec-approved`. Name in its answer the nodes that hold each point, so that the person approves
  what the work builds on. Build and QA read that approval as the spec diff.
- Change `spec/` only at Specify. Once the Assembly is past it, an edit or a commit that touches
  `spec/` is refused, however strict the repository's guards are; a change the specification
  still needs takes the person sending the Assembly back to Specify.

### The answer to the intent

Send the spec diff with its answer to the intent, and no `markdown`. The page already shows every
node the change touches with its words, what the change reaches, the decisions and the earlier
versions. Only the answer says which node meets which point:

```json
{"id": "spec", "kind": "approval", "stage": "specify", "gate": "spec-approved",
 "title": "Share a shelf by a link",
 "answers": [{"to": 1, "metBy": ["<key>", "<key>"]},
             {"to": 2, "metBy": ["<key>"], "because": "The link opens it read-only."},
             {"to": 3, "because": "The specification states no page it leaves alone."}],
 "open": [{"what": "The length of a link.", "because": "It is chosen against real links."}]}
```

- Give each point of the intent one entry, by its number in `to`, and name in `metBy` the keys of the
  nodes that meet it. Name a Requirement where all its criteria serve the point, and the criteria
  otherwise. A node you name stands for all beneath it, and one node may meet several points.
- Name a node the change leaves as it is only where the point would not be met without it, as for
  what the work keeps. Where no node states a point, leave `metBy` out and say in `because` why.
- Give a `because` beside nodes only where their words do not show how they meet the point.
- Record the decision behind each node that no point asks for, with the node in its `bearsOn`:
  `loft` finds those nodes, refuses the spec diff while one has no decision, and the page shows each
  beside its decision. The decision's `consequence` opens with what the choice does for the users.
  Record none that only repeats what a criterion says. A decision of the specification that the
  spec diff adds or changes under `spec/decisions/` is a node like any other: name it under a
  point, or in the `bearsOn` of a decision of the Assembly.
- Name in `open` at most three things the change leaves open on purpose: each one the person could
  reject the finished work over, and none that the intent leaves out.
- Write each `because` in at most 20 words that do not restate the nodes' own.

## Build

At Build you plan the work, then do it. Follow the `yard` skill's plan gate, with what the line
adds:

- Send the plan as the `plan` of the `build` stage that serves the gate `plan-approved`, and with
  it the tasks that carry it out, each naming the spec nodes it serves, by their keys, in its
  `serves`. No task of Build is made active before the plan is approved.
- On a main Assembly, plan one task for each sub-assembly and, after them all, a task of the main's
  own that makes the feature available. Once the plan is approved, start each sub-assembly in a
  worktree of its own, as [`references/split-features.md`](references/split-features.md) says.
- Open the plan with what you build: a diagram of the parts that are built and how they connect. Mark
  each part as new, changed, replaced or left as it is. The person decides on the design by it.
- Check what the plan says of today's code against the code. Name the existing parts that the plan
  builds on or replaces, so that no second set of them is left beside the first.
- Give the order of the tasks in a sentence, and not in a diagram: the page lists the tasks. Build a
  part that two agents need before their work splits.
- Name in a task's `serves` the criteria it builds, rather than only their Requirement, and leave no
  criterion the spec diff adds or changes without a task of the plan: the page leads from each
  criterion to the tasks that name it, and back. Name each by its label in the plan's words as well.
- Once the plan is approved, work through the tasks: each agent makes one task active at a time.
  Making a second one active while yours is active is refused, naming it. Make a task done once
  the commit that completes it is made, so that it records that commit. Write no `commit`, `cycle`
  or `repeats`: `loft` records that commit, the task's cycle and the version it repeats.
- After each task ends, fetch the base. Where it moved, rebase onto it before you make the next
  task active, as [`references/following-the-base.md`](references/following-the-base.md) says.
- Hand the tasks that do not depend on each other to subagents, which work them in parallel.
  Each subagent claims its task, as the `yard` skill says for delegated work, and asks its
  questions in the stage of its task, the `build` stage: one subagent's question waits on the
  person while the others go on. Put no agent id in its brief: the page shows each task's agent and
  its tokens by the id the host gives the subagent as it starts.
- Declare each command that checks the work, such as the tests or the linter, as a check of the
  stage before running it: list it in the stage's `checks` as you will type it. Each run of it is
  recorded with its exit code; after one, write a `summary` that names the `run` by its key and
  says in its `markdown` what the run found. A summary is no block: it holds its `kind`, the key
  of its `run` and its `markdown`, and neither an `id` nor a `stage`.
- Run a declared check exactly as you declared it, in the foreground, as the last command of the
  call, so that the call's exit code is the check's. With further arguments, in the background,
  followed by `;` or `||`, or sent through a pipe, no run of it is recorded: redirect its output
  to a file to read it, or open the call with `set -o pipefail` where you pipe it.
- Record each decision you take alone, such as between two designs or two libraries, or how a test
  is shaped, as the agent's, with `takenBy` `agent` and the spec nodes it bears on in its
  `bearsOn`. A decision that records what the person answered is the person's, with `takenBy`
  `person` and the `question` it settles.
- Once every task of the plan is done, review the change before it leaves Build. Review it with
  the skills, subagents and rules that bear on the project, wherever the agent and the repository
  define them: the host adaptation below names where to look, and the review the host offers by
  default where none of them reviews the change. Hold the change to each rule that bears on it,
  and use each review skill or subagent that bears on its languages and parts.
- Record each review as a task of the `build` stage with `type: review`, assigned to the agent that
  makes it, and `active` while it runs. It names no spec node in `serves`, since it reads the whole
  change. The tokens of a subagent count toward the review's task once the subagent has claimed it,
  and else toward the stage alone.
- Fix each finding of the review, with a commit, and keep it with its fix in the stage's note of
  issues, as the `yard` skill says. Record a finding you judge wrong as a decision you take alone,
  with your reason in its `consequence`.
- Once every task of the plan is done and the review's findings are fixed, mark the `build` stage
  done and make the `qa` stage active in the same write, without asking the person: no gate stands
  between Build and QA.

## QA

At QA you prove that the code meets the spec diff. Find the gate the project's agent guide names,
the commands it says to run before a change is done, and declare each as a check of the `qa`
stage, in its `checks`, before running it.

- Run each check of QA. After each run, write a `summary` of it that names the tests that failed.
  As at Build, a run is recorded only of a check run as declared, in the foreground and last.
- Run each check again every time the Assembly comes back to QA: a run in an earlier visit does not
  count, since the work changed after it. Where you work in a new stage of QA, declare the checks in
  its `checks` again first: a run is recorded only for a check your working stage declares.
- Record what `loft check` finds as a `findings` view. Where the agent guide asks for a review,
  review the change and raise each of the review's findings as an issue.
- Raise each failed run or finding as an issue: a `question` of the `qa` stage whose `issue` names
  the `run` by its key, the `findings` view by its `view` with the finding's `rule` and `node`, or
  the review's finding in its own words as `review`. Write no options: `loft` gives the issue QA
  and each station before it, and the person picks the station that takes it. Send it, and wait
  for the person's answer: an earlier station sends the Assembly back there.
- An issue closes once a later run of its check passes, or once a later `findings` view no longer
  holds its finding. Close a review's finding with a task that names the issue in `closes`, made
  done once the commit that fixes it is made, so that it records that commit.
- Once every check passes, record the proof as a `trace` view of the `qa` stage: each criterion of
  the spec diff with its linked tests and whether the criterion passes. A main Assembly's proof
  covers its whole approved spec diff, its sub-assemblies' parts included.
  A Feature or Interface criterion needs at least one linked test without an on-demand marker.
  Review the marked tests separately, even if a check includes ignored tests. The view records no
  individual test results. A missing literal (`TR-008`) alone is a note.
- After recording the view, read `yardLog.assembly.qa.proof` with `loft yard read --format json`.
  Before the ship request, raise one issue per reason, grouping criteria that share it.
  Name each criterion that does not pass and why in `review`. Send the issue and wait as above.
- When the only reason is that all linked tests are marked on demand, follow the person's choice.
  Back at Build, add a test that runs by default and close the issue with the fix as above.
  At QA, run each marked test separately in a task of QA. Record each result in the task's `detail`.
  Only if they all ran and passed, name the issue in `closes` and mark the task done.
  No new commit is needed. If a test cannot run or fails, keep the issue open.
  In the ship request, name the criteria that still read as unproven and give the results.
- After any fix, record a new `trace` view at QA once the checks pass again.
- Find how the project delivers a change before you send the ship request. Look in the places the
  host adaptation below names for what they say of delivering a feature, of how a pull request is
  named, described and reviewed, and of what must pass before and after it is opened. Run what must
  pass before it is opened as a check of QA.
- Write each step of that guidance that bears on this change as an open `task` of the `ship` stage,
  in the order it is taken, its `detail` naming where the guidance stands and the skill or subagent
  that does it. Where the repository runs checks on a pull request, the wait for them is a step too.
  Leave out a step that merges or that changes `spec/`. Plan no task for a step after the merge,
  such as bringing the local base branch up to date: recording the merge closes the Ship stage and
  its tasks. Where you find no guidance, write no task: ship by pull request alone.
- Send the ship request, the `approval` of the `ship` stage that serves the gate `ship-approved`,
  only once every check of QA passes on its last run in this visit and no issue is open. Sent
  before, or with no check or proof, it is refused, naming what holds it back. It names what
  approving it does: you push the branch, open a pull request into the base branch
  and take each step you wrote as a task.
  Name in it each step of the guidance you left out, with your reason.

## Ship

Once the person approves the ship request, make the `ship` stage active and ship by pull request.
`loft` reaches no forge: do the git work yourself, and read the pull request with the forge's own
command line, such as `gh`.

- Push the branch and open a pull request into the base branch with the forge's own command line.
  Record it with its address, number and state as the forge gives them, and the commit you pushed.
- Work the tasks of the `ship` stage in their order, one active at a time, each as the guidance it
  names says, with the skill or subagent it names. Make a task done once its result is there, such
  as the pull request's checks passed or its review answered. Ask the person, as a `question` of the
  `ship` stage, before any step the ship request did not name.
- Where the pull request's checks or its review ask for a change to the code, do not make it at
  Ship: name the change to the person and ask them to send the Assembly back to the station that
  makes it.
- Record it again each time its state changes. A ship request sent again after the Assembly was
  sent back updates the same pull request: push to it, and record it with the new ship request.
- Finish each task of the `ship` stage, or drop it with its `reason`, before you record
  the merge: a shipped Assembly takes no more records. Once the pull request is open and every
  task of Ship is done or dropped, ask the person to merge it, in a `question` of the `ship` stage
  with the options `Merged` and `Not merged`, and wait on it: nothing else tells you of the merge.
  On `Merged`, read it from the forge; where it reports no merge, say what it reports and ask again.
- Merge nothing yourself: the merge happens wherever the repository merges, through its own
  review. Once the forge's command line reports the pull request merged, record the merge with its
  merge commit and when it was merged, at whichever station the Assembly stands, as where the
  person sent it back from Ship and then merged its pull request. That ships the Assembly and
  closes its Yard Log.
- A main Assembly whose branch holds nothing its base lacks ships on its sub-assemblies' merges,
  with no pull request, as [`references/split-features.md`](references/split-features.md) says.
- An Assembly whose base branch holds its Yard Log reads as shipped already, and takes no record
  but its merge and its publish.

## Send it back

Only the person sends an Assembly back. Where they ask for it in the chat, send it back for them:
a return names the earlier station and the reason the person gives, in their words. The return
ends the cycle at the Assembly's station and starts one at the station it names, and each gate
from there on must pass again. Read Yard Log, then go on at that station's stage. The return's
reason is the person's prompt for that stage: work from it there. A return is refused while a
block you sent waits on the person: ask them to answer or decide it first.

## Pause and resume

Only the person pauses an Assembly, on the page or in the chat, and only they resume a pause they
made. Where they ask for either in the chat, record it for them: a pause with their reason where
they give one, a resume with none. A pause undoes nothing: the Assembly keeps its station and cycle.

- While it is paused, a tool call on it that does more than read is refused, saying why and how it
  resumes. The resume goes through, and so does a call acting only in another Assembly's worktree.
  Stop, and tell the person it is paused and how they resume it: on the page, or in the chat.
- Once it is resumed, read Yard Log before anything else. Take up the answers given while it was
  paused, which the read gives as new, and check whether the branch moved since the pause, which
  the read reports with both commits. A task you left active is still active.
- An Assembly whose agents all went unheard for a minute reads as paused by an interruption, which
  no one resumes: your next command on it records the interruption. Read Yard Log, then carry on
  where it stands.
- An Assembly that shipped or was dropped is neither paused nor resumed.

## Drop it

Only the person drops an Assembly, at any station, with a reason. Where they ask for it, drop it
for them with the reason they give, in their words. Dropping is final: a dropped Assembly is never
resumed and never ships, even once its branch is merged.

- The drop closes the Assembly's Yard Log, withdrawing every open submission, and keeps the reason,
  the branch's head commit and the station it was at.
- Close an open pull request of the Assembly with the forge's own command line, and record its
  closing: the closing of its pull request is the only record a dropped Assembly takes.
- Where the repository commits `.yard/`, commit the drop onto the branch and push it, so that every
  clone and the pull request carry it, and `loft yard assembly check` keeps it from the base
  branch. Keep the branch: nothing is lost.

## Claude Code adaptation

Claude Code offers this skill as the command `/loft:assembly`.

Start the Assembly with `mcp__loft__yard_assembly`, the `action` `start` and, where the person
gave one, its `name`; give the `base` only where a start was refused for a base branch the
repository lacks, naming the branch you cut the Assembly's branch from. It gives the Assembly's
`key` and the `short` form of it, its `name`, the `branch`, the `base` branch, each stage's key
and the `page`'s address, and the Loft plugin shows the page on the Assembly beside the session.
Where `yard_assembly` is not offered, the `loft` the plugin runs is older than Assemblies: tell the
person to bring `loft` up to date.

Size the work with `mcp__loft__yard_assembly`, the `action` `size`, and the reach you estimate as
`features`, `requirements`, `criteria`, `parts` and `tasks`. Give the intent's `size` the `size`,
the `source` and the `reach` it gives, as it gives them.

Send the Assembly back with `mcp__loft__yard_assembly`, the `action` `back`, the station's id as
`to` and the person's reason as `reason`. It records the return as the person's, made in the chat
and recorded by you.

Pause the Assembly with `mcp__loft__yard_assembly`, the `action` `pause` and, where the person
gave one, their `reason`; resume it with the `action` `resume`. Each is recorded as the person's,
made in the chat and recorded by you. While the Assembly is paused, the Loft plugin's hook refuses
each tool call on it that does more than read, but the resume.

Record the pull request with `mcp__loft__yard_assembly`, the `action` `pr`, its `url`, `number`
and `state` as the forge gives them and the `commit` you pushed. Record its merge with the `state`
`merged`, the `mergeCommit` and `mergedAt`; record its closing with the `state` `closed`.

Write the tasks of the plan with `yard_write`, each with what it `serves`. A task you create with
`TaskCreate` is a step of your own: it names no spec node, so it is no task of the plan and holds
nothing back. A plan you present with `ExitPlanMode` at Build serves `plan-approved`: write its
tasks first, since a plan refused for want of them is denied before anyone is asked to approve it.

Claude Code holds the project's guidance wherever it is defined. Look in each of these places, at
Build for what reviews the change and at QA for how the project delivers one:

- the skills and subagent types the session offers, the plugins' included;
- under `CLAUDE_CONFIG_DIR`, or `~/.claude` where it is unset: `CLAUDE.md`, and the skills,
  agents, commands and rules in `skills/`, `agents/`, `commands/` and `rules/`;
- in the repository: each `CLAUDE.md` and `CLAUDE.local.md`, at any depth, and each `.claude/`
  folder, at any depth, with its skills, agents, commands and rules;
- what the settings add, in `settings.json` under `CLAUDE_CONFIG_DIR` and in the repository's
  `.claude/settings.json` and `.claude/settings.local.json`: the plugins they enable and the
  directories they add;
- the files any of these names, such as a contributing guide or a pull request template.

Keep only those that bear on the project and on the change's languages and parts, such as a
review skill of the repository's backend for a change to it. Where none of them reviews the
change, run the `code-review` skill on the branch's changes against its base branch.

For Ship, take the steps they give for delivering a change, such as a `CLAUDE.md` that says how the
team delivers a feature, a skill or command that opens or reviews a pull request, or the checks to
pass before one is opened. Where two of them disagree, say in the ship request which you follow.

Drop the Assembly with `mcp__loft__yard_close` and the person's reason as `drop`. Only an
Assembly's Yard Log takes a drop.

Read and write the Assembly's Yard Log with `yard_read`, `yard_write` and `yard_wait`, as the
`yard` skill describes.
