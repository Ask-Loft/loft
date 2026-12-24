---
kind: fixed
---
A child agent that T3 Code starts for `delegate_task` now counts for the agent that launched it, whatever hosts the two run in.

While the child has no stage of its own, its tokens, its turns and its tasks go to its launcher's stage, read-only or not, and nobody has to tell it of Yard. The page lists it under its launcher, as a subagent that names it, and says `launcher not known` where Yard kept no launch. Sessions that ran before stay as they were. `loft yard read --format json` names each delegate's launcher and is now `loft-yard-read/6`.
