---
kind: fixed
---
`loft check` no longer slows with the square of the number of Requirements (#64).

`LQ-008` compared each name with every other name of its kind. It now compares only names that share one of their rarest words, and reports the same findings: a generated document of 16,000 Requirements is checked in 0.6 seconds in place of 2.7.
