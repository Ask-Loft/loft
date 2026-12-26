---
kind: fixed
---
An open Yard page no longer misses a change made in the half second after its page server starts.

The page server took its first look at the files only then, and counted what had changed since it started as unchanged. It now looks as soon as it starts, and greets a page, upon which the page reads what it shows, once it has.
