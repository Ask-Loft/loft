---
kind: fixed
---
A paused Assembly's agent can still read, and act in another Assembly's worktree.

The guard `assembly-paused` lets through the tools that read or search files and the shell commands
made only of commands that read, such as `git log`, `git status`, `ls` and `cat`. A command that
holds any other command, writes through a redirection or cannot be read in full is still refused. A
call that acts only in another Assembly's worktree, such as `git -C` naming it, is judged there.
