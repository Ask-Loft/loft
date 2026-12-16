---
kind: added
---
An Assembly records each run of a check its stage declares, with the exit code and duration measured by the hooks, and counts other shell commands by program.

The new `loft yard assembly run` records the runs a shell command makes. A command runs a check where
it ends with the check's own exit code: piped without `pipefail`, followed by `;` or `||`, given
further arguments or left in the background, the check passes nothing. A read gives each run as
passed, failed, running or interrupted. No command line is kept beyond the check as declared. The
consultation file is now `yardconsult/2`; a `yardconsult/1` file reads as before.
