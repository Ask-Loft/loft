# Follow the base

A long piece of work keeps close to its base, so that no large, breaking merge gathers at its end.
`loft` reads the base as git last fetched it, from the remote-tracking branch the local base branch
tracks, and fetches nothing itself.

## Fetch the base

Fetch the base at the start of each station and after each task ends, in a call of its own, such
as `git fetch origin <base>`, and never pull: a fetch in the same call as the rebase, or a pull's
own, moves the base after the guards read it. A read of Yard Log then gives where the branch
stands, in the Assembly's `behind`: the commits the base holds that the branch lacks, the files and
spec nodes they change, and whether the move `touches` the Assembly. A move touches it where it
changes a file the branch changes, or a spec node that the spec diff adds, changes or removes or
that its answer to the intent names. A sub-assembly's merge reaches its main and the other
sub-assemblies sooner, in `baseMoved`, before any of them fetches it.

## Rebase where the station allows it

| Station | Where the base moved |
| --- | --- |
| Intent | Rebase onto it before you send the intent. |
| Build | Rebase onto it between two tasks, once the active one is done. Where the move changes what the intent or the approved spec diff agreed, ask the person with a base-move question first, and rebase only where they choose a rebase. |
| Specify, QA and Ship | Where the move touches the Assembly, ask the person with a base-move question, and rebase only where they choose a rebase. Where it touches nothing, go on without a rebase. |

- Never rebase while a task is active: finish the task first. The guards refuse a rebase or a merge
  of the base while a task is active. Until the person chose a rebase, they also refuse one at Build
  whose move changes what was agreed, naming the spec nodes it changes, and any at Specify, QA and
  Ship, since a rebase there would undo an approval or QA's proof.
- The guards read a rebase or a merge of the base before it runs, and refuse one they cannot read
  or measure at Build, and at Specify, QA and Ship, even after the person chose a rebase: a pull; a
  rebase or a merge after a fetch in the same call; one that names its revision by a word the shell
  expands, such as `"$BASE"` or `$(…)`; one that brings commits the base as git last fetched it
  lacks, from a local base branch ahead of it or a `FETCH_HEAD` fetched by address; and one git
  cannot measure. Rebase or merge onto the base as fetched, by its name, such as `origin/<base>`,
  in the call after the fetch.
- A move changes what was agreed where it changes a spec node that the approved spec diff adds,
  changes or removes, or that its answer to the intent names, or one beneath it. For a main whose
  sub-assembly has not passed its gate spec approved, a change to any spec node counts, but for one
  that stands as the main's approved spec diff has it.
- While a rebase stops on a conflict, the guards let you edit and stage a file under `spec/` that
  git holds as unmerged, and continue the rebase, at any station.
- Where the move itself breaks a check, such as a file both sides grew past a limit, fix it before
  you continue: the guards let you edit and stage, even in `spec`, the files outside `spec/` the
  stopped rebase or merge changes and new files beside them, so that its commit passes the checks.
- In a main Assembly's worktree, the sessions of its sub-assemblies write the main's Yard Log.
  Where the repository commits `.yard/`, commit those changes before you rebase, so that they do
  not stop the rebase.
- Run each check again after a rebase: a run made before it no longer counts toward the ship
  request.

## Ask with a base-move question

- A base-move question is a `question` of your stage whose `baseMove` names a commit of the base,
  with no options: `loft` gives them. They are to go on, to rebase, and to rebase and go back to
  each earlier station the Assembly may go back to; a sub-assembly is offered none before Build.
- Write the question without its `context` and without sending it, read the options `loft` gave it,
  and only then write its `context`, about those options, and send it. They differ by station and
  by whether the branch holds the commit: only a move the branch lacks is offered a rebase.
- At Specify, QA and Ship, while a move that touches the Assembly waits on such a question, no gate
  passes and no block that serves one is sent. Name the base's tip in its `baseMove`.
- Ask the person with a base-move question where a rebase brings a change to what the intent or the
  spec diff agreed: a spec node that the approved spec diff adds, changes or removes, or that its
  answer to the intent names. Name the new merge base in its `baseMove`: until the person answers,
  no task is made active and no block that serves a gate is sent.
- Go on as the person answers: make the rebase they chose, and a station they chose sends the
  Assembly back there, with the move as the return's reason.
- What another sub-assembly's merge brings in, standing as the main's approved spec diff has it, is
  the feature's own work and touches nothing.

## Base-move questions in Claude Code

Write a base-move question with `yard_write`, its batch sent with `send: true`, and wait for the
person's answer with `yard_wait`. Ask none with `AskUserQuestion`: it gives the question options of
your own, and a base-move question with options you wrote is refused.
