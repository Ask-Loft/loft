---
kind: security
---
The reader refuses a file nested more than 64 deep, which used to overflow its stack and end
`loft` with no error.

The error names the line and column of the mapping or sequence that is too deep.
