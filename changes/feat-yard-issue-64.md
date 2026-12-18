---
kind: fixed
---
`loft check` is much faster on a large specification: 16,000 Requirements in about 0.6 seconds in place of 2.8 (#64).

`LQ-008` compared each name with every other name of its kind, which took most of that time. It now compares only names that share one of their rarest words, and reports the same findings. How many names that leaves depends on their words and on the rule's `threshold`: a low one leaves more.
