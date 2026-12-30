---
kind: fixed
---
A gate that ends an Assembly's station now moves its stages, so the page no longer shows a passed station's stage as active.

Once intent agreed or spec approved passes and the Assembly moves on, the station's active stages
are marked done and the next station's last stage is made active for the agent that sent the gate's
block, as is a sub-assembly's part accepted in its main. No agent's mode changes, and a gate that
opens a station changes no stage.
