---
kind: added
---
The Yard page counts the tokens of GitHub Copilot sessions whose client keeps them on this machine.

Each model request of the main agent counts once toward its stage and model, with fresh input, cache reads,
cache writes and output. `loft` takes the counts from the database Copilot CLI keeps in its home, reads no
prompt or answer there and changes nothing. The tested Visual Studio Code runtime keeps no counts, so its
sessions still show none.
