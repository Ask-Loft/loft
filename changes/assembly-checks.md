---
kind: added
---
An Assembly records each run of a check its stage declares, with the exit code and duration measured by the hooks, and counts other shell commands by program.

The new `loft yard assembly run` records the start and the end of a shell command's runs, one of each
declared check it runs; Claude Code's and Codex's hooks call it in process. A command runs a check
where it ends with the check's own exit code: piped without `pipefail`, followed by `;` or `||`, given
further arguments or left in the background, the check passes nothing. A read gives each run as
passed, failed, running or interrupted, with the summary the agent writes. No command line is kept
beyond the check as declared. The consultation file is now `yardconsult/2`; a `yardconsult/1` file
reads as before.
