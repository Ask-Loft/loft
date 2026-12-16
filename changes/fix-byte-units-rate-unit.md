---
kind: fixed
---
`V2-014` now reads a rate in a byte unit, such as `MB/s` or `MiB/s`, in a Quality Attribute's
`unit` as a use of that unit.

The `unit` field counted only a byte unit written alone, so `unit: "MB/s"` beside `unit: "MiB"`
gave no warning while `unit: "MB"` did. The field is now read for byte units as text is.
