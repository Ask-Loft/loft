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
