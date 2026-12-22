---
kind: added
---
An Assembly ships the way the project says it delivers a change: the agent finds that guidance at QA and writes its steps as tasks of Ship.

The `assembly` skill looks in the repository's and the agent's own instructions, skills, rules and
subagents, such as a `CLAUDE.md` that says how the team opens and reviews a pull request. The ship
request names each step, and each one left out with its reason. The brief at Ship lists the steps
still to take. Where no guidance is found, the Assembly ships by pull request alone.
