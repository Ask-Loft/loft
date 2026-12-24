---
kind: added
---
A long feature can be split into sub-assemblies that merge into the base one by one, each part kept from the system's users until the whole ships.

`loft yard assembly size` sizes the work at Intent, and the intent holds its `size` and, where the
work splits, its `split`. `loft yard assembly start --parent` starts a sub-assembly from its main's task;
`assembly pr --task` records its merge in the main, and `assembly ship` ships a main with nothing
left to merge. Every Assembly follows its base as git last fetched it, asking base-move questions
where a move touches it. The page shows a split feature.
