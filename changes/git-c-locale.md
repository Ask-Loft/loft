---
kind: fixed
---
`loft` recognizes git's answers whatever the locale it runs in.

Every git call that `loft` makes now runs in the C locale, so that a refusal such as "not a git
repository" reads as git's own words, which another locale translates, and git's messages that
`loft` relays are in English.
