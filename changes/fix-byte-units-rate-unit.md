---
kind: fixed
---
`V2-014` now reads a rate in a byte unit, such as `MB/s`, `MiB/s` or `MBps`, as a use of that unit.

The `unit` field of a Quality Attribute counted only a byte unit written alone, so `unit: "MB/s"`
beside `unit: "MiB"` gave no warning while `unit: "MB"` did, and `50 MBps` was missed anywhere.
The field is now read as text is: a unit in a code span states nothing, and `MB (10^6 bytes)`
defines `MB`.
