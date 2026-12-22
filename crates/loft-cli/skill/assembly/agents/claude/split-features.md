## Split features in Claude Code

Start each sub-assembly with `mcp__loft__yard_assembly`, the `action` `start`, its `parent` the
main's branch and the id of the main's task for it, as `<branch>:<task id>`, and its `tree` the
sub-assembly's worktree. Give it no `name`: it takes the split's.

Claude Code has no tool of its own that starts a session in another directory. Where the session
offers one, such as an app's tool that starts a thread in a worktree, start a session in each
sub-assembly's worktree with a prompt that names the sub-assembly. Otherwise give the person each
sub-assembly's worktree, to open Claude Code in it.

From the main, record a sub-assembly's merge with `mcp__loft__yard_assembly`, the `action` `pr`,
its `task` the id of the main's task for it, and the pull request's `url`, `number`, the `state`
`merged`, the `mergeCommit` and `mergedAt` as the forge gives them.

Ship a main whose branch holds nothing its base lacks with `mcp__loft__yard_assembly` and the
`action` `ship`, once the person approved its ship request.
