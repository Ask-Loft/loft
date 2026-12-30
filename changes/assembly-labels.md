---
kind: added
---
`loft publish` labels each shipped Assembly `A-<n>` in a labels file beside its Yard Log, binding the nodes of its approved spec diff.

Assemblies take their numbers after the highest label held, in the order they were merged, in
`.yard/<branch>/labels.yaml` of the format `yardlabels/1`. A dropped Assembly is never labeled, nor
one the branch's commits do not hold, nor one that only another branch brought before its own was
merged. The publish names each Assembly it labeled, so its labels file is committed with the
publish; `loft merge-driver` joins two copies that agree, and `loft yard read` and the page give the
label.
