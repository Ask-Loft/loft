# Split features

A feature of a week or more merges late, into a base that moved under it. Split it into
sub-assemblies that merge into the base one by one, so that each part reaches the people who build
on it as soon as it ships. The Assembly whose intent holds the split is the main Assembly.

## Propose the split at Intent

- Where the work's size is L or XL, propose in the intent a split into sub-assemblies, in its
  `split`, in the order they merge. Give each its `name`, the numbers of the aims it meets in
  `aims`, its own `size`, sized as the work is, and its `hiddenBy`.
- Name in a sub-assembly's `waitsOn` the numbers of the sub-assemblies before it whose parts its own
  builds on, and none where it builds on none, so that sub-assemblies that do not build on each
  other run side by side.
- Split work of any size where the person asks for it.
- The person approves the split with the intent, or changes it: a changed split is the intent sent
  again.
- A sub-assembly is not split again: its intent holds no split.
- Give each aim to one sub-assembly at most. An aim that no sub-assembly meets stays with the main,
  which builds it and ships it last.
- Draw the split in the intent: the sub-assemblies in the order they merge, each with its aims.

### Split by what the feature does

- Each sub-assembly delivers a part of the feature that can be measured and that means something
  on its own. Give each sub-assembly aims whose criteria its own tests prove: the main's spec diff is
  refused while a sub-assembly's part holds no criterion that the spec diff adds or changes.
- Split the feature by what it does, so that each part does something of what the feature does,
  such as one of the reports it lists. Never split it by layers of the code, such as its storage,
  its service and its screen, which prove nothing apart.
- A part that has merged stays unavailable to the system's users until the main Assembly ships, so
  that nobody meets half a feature. State in each sub-assembly's `hiddenBy` how its part is kept
  from the system's users once it merges, as by a switch that is off or an entry point nothing
  reaches yet.
- Prove with a test that the sub-assembly's part is kept from the system's users, while its other
  tests reach the part as the users will once it is available, such as with the switch turned on.

## Specify the whole feature in the main

The main's spec diff holds the whole feature, and the person approves it there. Its answer to the
intent names the nodes that meet each aim, and so gives each sub-assembly its part: the nodes
named under the aims it meets. A node of the spec diff in no sub-assembly's part is the main's own.

## Plan the main's Build

- Plan one task for each sub-assembly. Name the sub-assembly by its number in the split in the
  task's `subAssembly`, and every node of its part in the task's `serves`. The plan is refused while
  a sub-assembly has no task, and so is a task that leaves out a node of its part.
- Plan a task of the main's own, after every sub-assembly's task, that makes the feature available
  to the system's users and removes what kept each part from them. A task with no `subAssembly` is
  the main's own work, and so is the main's own part.
- Once the plan is approved, start at once every sub-assembly that a read of the main gives as
  ready in `yardLog.assembly.starts`, side by side, and each other one when a notice or a read gives
  it as ready, once each sub-assembly it waits on has merged. Leave a sub-assembly that reads as
  blocked to the person, who drops it or has it started: one it waits on was dropped. Start each in
  a worktree of its own, for a session of its own:
  1. Cut its branch from the main's base branch, not from the main's branch, since it merges into
     that base, and make a worktree for the branch.
  2. Start the sub-assembly in that worktree, naming the main's branch and the task as its parent,
     as the host adaptation below says. It takes its name and its size from the split, and the
     main's base branch as its base.
  3. Hand the sub-assembly to a session of its own in its worktree, or, where the host cannot start
     one, tell the person the worktree to open it in.
- Start at once each sub-assembly whose part builds on no other's. One whose part builds on
  another's waits on that one's merge: fetch the base, and cut its branch from the base only once
  the base, as fetched, holds the merge of each one it waited on.
- A sub-assembly's merge starts no turn of yours, and its notice reaches your session only at its
  next prompt. So while a sub-assembly waits on another's merge and none is left that you can
  start, ask the person to start it: send a `question` of the main's `build` stage that names it
  and each sub-assembly it waits on, with the options `Start <name>`, by its name in the split, and
  `Hold`, and wait on it. The person answers once the merge is in.
  - Once the person answers `Start <name>`, fetch the base and start each sub-assembly a read of
    the main gives as ready, as above. Where none is, tell the person which merge the base lacks,
    and ask again.
  - Once the person answers `Hold`, start no sub-assembly and end the turn: the person asks for the
    next start in the chat.
- Start each sub-assembly's session with this prompt, filled in for it:

  ```text
  You run sub-assembly <number>, "<name>", of the main Assembly on the branch <main's branch>, for
  the main's task <task id>. Work in the worktree <worktree>, on the branch <branch>, where the
  sub-assembly is started. Follow the `assembly` skill from the sub-assembly's brief.
  ```
- Leave the main's task for a sub-assembly open: its work lies in the sub-assembly's own Yard Log,
  and its merge makes the task done.

## Follow the sub-assemblies from the main

- Check each sub-assembly's pull request with the forge's own command line at each station's start
  and between tasks. A read of the main gives each task's sub-assembly with its branch.
- Where a pull request merged and its sub-assembly did not record the merge, as where its session
  ended, record the merge in the main, naming the main's task for it, as the host adaptation below
  says. The task is then done, with the merge commit.
- Where the person sends the main back to Intent or Specify, its sub-assemblies at work pause until
  the main's spec diff is approved again. Each whose part changed then goes back to Specify to take
  its new part.
- A gap a sub-assembly raised waits on the person in the main's Build, and each station's brief
  gives it while it is open. Where the person sends the main back over a gap, work at Specify from
  the return's reason, which names the gap and the nodes it stands on.

## Work a sub-assembly

- A sub-assembly's intent is the main's, with the aims the split gives it, and the person agreed it
  with the main's. It starts at Specify, and asks the person nothing there unless its part cannot be
  held as it stands.
- At Specify, write its part onto the tree with `loft yard assembly part`, which brings each node
  of it as the main's approved spec diff has it, present or removed, and leaves every other node as
  the base holds it. The brief names each node of the part by its key, and the commit of the main's
  branch it is taken from. Change no other node.
- Once the checks pass, record the `spec-change` view at the tree's state root, and send no
  approval: a view that holds the part and nothing else passes the gate by the person's approval of
  the main's spec diff, and moves the stages on to Build as a passed gate does. A view that does not
  names each node that differs: correct the tree and record the view again, or, where the part
  itself must change, ask the person in a question of the stage whether to send the main back.
  Once you have asked, your turn may end with no approval of the sub-assembly's own.
- A part that needs a change, as Build may find, goes through the main's Specify: tell the person
  what the part needs, for them to send the main back. A sub-assembly goes back no further than
  Build.
- Raise each gap that Build finds in the part, such as a limit the code needs that no criterion
  states, in the main's Yard Log, written in the main's worktree: a `question` in a stage of the
  main's Build whose `gap` names the sub-assembly by its number in the split, in `subAssembly`,
  and the keys of the nodes of its part the gap stands on, in `nodes`. Write no options: `loft`
  gives the gap its two. Send it, and go on building without waiting on it: the person decides it
  in the main, by sending the main back to Specify or by setting the gap aside.
- Raise the gap in the main even where the sub-assembly also records a decision of its own on it,
  since only the main's Specify changes the part.
- From Build on, it runs as any Assembly does, and ships by pull request into its base, the main's
  base branch. Its merge, once recorded, makes the main's task done and tells the main and the other
  sub-assemblies at work that their base moved.

## Finish the main

- The main's Build ends once each sub-assembly has merged or been dropped. The part of a dropped
  sub-assembly falls to the main's own part.
- Then fetch the base and rebase onto it, so that the branch holds every part that merged, and make
  the feature available with the main's own task.
- At QA, prove the main's whole intent: its proof covers the whole approved spec diff, the
  sub-assemblies' parts included. Prove the feature as the system's users meet it, once the main's
  own task has made it available.
- Ship what is left. Where the main's branch holds a commit its base lacks, as its own task or a
  committed `.yard/` gives it, ship by pull request, as any Assembly ships. Where it holds nothing
  its base lacks, say in the ship request that approving it ships the main on its sub-assemblies'
  merges with no pull request, and once the person approves it, ship it as the host adaptation
  below says.

## Split features in Claude Code

Start each sub-assembly with `mcp__loft__yard_assembly`, the `action` `start`, its `parent` the
main's branch and the id of the main's task for it, as `<branch>:<task id>`, and its `tree` the
sub-assembly's worktree. Give it no `name`: it takes the split's.

Claude Code has no tool of its own that starts a session in another directory. Where the session
offers one, such as a tool of T3 Code that starts a thread in a worktree, start a session in each
sub-assembly's worktree with its prompt. Otherwise give the person each sub-assembly's worktree,
to open Claude Code in it. Give them its prompt as well, to start the session with.

From the main, record a sub-assembly's merge with `mcp__loft__yard_assembly`, the `action` `pr`,
its `task` the id of the main's task for it, and the pull request's `url`, `number`, the `state`
`merged`, the `mergeCommit` and `mergedAt` as the forge gives them.

Ship a main whose branch holds nothing its base lacks with `mcp__loft__yard_assembly` and the
`action` `ship`, once the person approved its ship request.
