---
kind: breaking
---
`PortError` of `loft-ports` and `StoreError` of `loftspec-store` each have two more variants, for a `LOFT_CLOCK` that gives no time.

`SharedTime` names a directory that holds no time, and `ClockValue` a value that is neither `passing` nor an absolute path. `loft publish`, and a `loft yard` command that reads the time or waits, end with either, where they ignored such a value before.

Migration: give a `match` that lists every variant an arm for each of the two, or a wildcard arm.
