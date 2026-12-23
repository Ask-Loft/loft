---
kind: added
---
The Yard page counts the tokens of Grok Build's turns, in the Agents Window and in the Terminal UI.

Each turn of the main agent counts once as it ends, toward its stage, its task and, in the Terminal UI, each
model. `loft` takes the counts from the client's `stop` hook or from the usage file in Grok's home, and opens no
transcript. A number of requests the client doesn't give is shown as not reported. `loft yard read --format
json` follows `loft-yard-read/6`, which marks such a sum with `requestsPartial`.
